use std::collections::HashSet;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, SystemTime};

use base64::Engine as _;
use sha2::{Digest, Sha256};

const SENTINEL: &str = "media:";

pub fn image_metadata(url: &str, original_name: Option<&str>) -> crate::protocol::ImageMetadata {
    let name = original_name.and_then(|name| {
        let basename = name.rsplit(['/', '\\']).next().unwrap_or("");
        let name = crate::protocol::sanitize_line(basename, 240)
            .chars()
            .filter(|c| !matches!(c, ':' | '*' | '?' | '"' | '<' | '>' | '|'))
            .collect::<String>();
        let name = name.trim();
        (!name.is_empty() && !matches!(name, "." | "..")).then(|| name.to_string())
    });
    let dimensions = url
        .split_once(";base64,")
        .and_then(|(_, payload)| {
            base64::engine::general_purpose::STANDARD
                .decode(payload)
                .ok()
        })
        .and_then(|bytes| discordia_image_policy::shown_size(&bytes));
    crate::protocol::ImageMetadata {
        name,
        width: dimensions.map(|d| d.0),
        height: dimensions.map(|d| d.1),
        preview: None,
        upload_pending: false,
        sticker: false,
    }
}

pub fn fits_within(data_url: &str, side: u32) -> bool {
    data_url
        .split_once(";base64,")
        .and_then(|(_, payload)| {
            base64::engine::general_purpose::STANDARD
                .decode(payload)
                .ok()
        })
        .and_then(|bytes| discordia_image_policy::bounds::check(&bytes).ok())
        .is_some_and(|b| b.width <= side && b.height <= side)
}

pub fn validate_chat_preview(data_url: &str) -> Result<(), StoreError> {
    let (bytes, ext) = decode(
        data_url,
        Kind::Image,
        discordia_image_policy::MAX_OUTPUT_BYTES,
    )?;
    if !matches!(ext, "jpg" | "png") {
        return Err(StoreError::Unsupported);
    }
    discordia_image_policy::validate_preview(&bytes).map_err(|_| StoreError::Unsupported)
}

pub const DEFAULT_MAX_BYTES: u64 = crate::protocol::DEFAULT_MEDIA_MAX_BYTES;

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct SweepReport {
    pub kept: usize,
    pub too_young: usize,
    pub deleted: usize,
    pub freed_bytes: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StoreError {
    Unsupported,
    ImageTooLarge,
    ImageBounds,
    UnsupportedSound,
    UnsupportedFile,
    Full,
    Io,
}

impl std::fmt::Display for StoreError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            StoreError::Unsupported => "unsupported image format (PNG, JPEG, GIF, WebP or AVIF)",
            StoreError::ImageTooLarge => "image too large (max 2 MiB / 2,097,152 bytes)",
            StoreError::ImageBounds => {
                "image too large to display (max 16384 px a side, 2000 frames)"
            }
            StoreError::UnsupportedSound => "unsupported sound format (MP3, OGG or WAV)",
            StoreError::UnsupportedFile => "invalid file data",
            StoreError::Full => "this server's media storage is full",
            StoreError::Io => "the server could not store the media",
        })
    }
}

/// `used` is what a quota can be checked against without a directory walk on
/// every upload; it is summed once at open and moved by writes and sweeps.
#[derive(Clone)]
pub struct MediaStore {
    dir: PathBuf,
    used: Arc<AtomicU64>,
    max_bytes: Arc<AtomicU64>,
    preview_used: Arc<AtomicU64>,
    writes: Arc<std::sync::Mutex<()>>,
    preview_locks: Arc<[std::sync::Mutex<()>; 16]>,
}

impl MediaStore {
    pub fn open(dir: PathBuf, max_bytes: u64) -> std::io::Result<MediaStore> {
        std::fs::create_dir_all(&dir)?;
        // The sweep deletes in here, so it must be the directory it says it is.
        if std::fs::symlink_metadata(&dir)?.file_type().is_symlink() {
            return Err(std::io::Error::other(format!(
                "{} is a symlink; the media directory must be a real one",
                dir.display()
            )));
        }
        let used = std::fs::read_dir(&dir)?
            .flatten()
            .filter(is_blob)
            .filter_map(|e| e.metadata().ok())
            .map(|m| m.len())
            .sum();
        let preview_used = std::fs::read_dir(&dir)?
            .flatten()
            .filter(|e| {
                e.file_type().is_ok_and(|t| t.is_file())
                    && preview_owner(&e.file_name().to_string_lossy()).is_some()
            })
            .filter_map(|e| e.metadata().ok())
            .map(|m| m.len())
            .sum();
        Ok(MediaStore {
            dir,
            used: Arc::new(AtomicU64::new(used)),
            max_bytes: Arc::new(AtomicU64::new(max_bytes)),
            preview_used: Arc::new(AtomicU64::new(preview_used)),
            writes: Arc::new(std::sync::Mutex::new(())),
            preview_locks: Arc::new(std::array::from_fn(|_| std::sync::Mutex::new(()))),
        })
    }

    pub fn max_bytes(&self) -> u64 {
        self.max_bytes.load(Ordering::Relaxed)
    }

    /// Lowering it under what is held refuses new uploads; nothing is deleted.
    pub fn set_max_bytes(&self, max_bytes: u64) {
        self.max_bytes.store(max_bytes, Ordering::Relaxed);
    }

    pub fn used_bytes(&self) -> u64 {
        self.used.load(Ordering::Relaxed)
    }

    pub fn store_data_url(&self, data_url: &str) -> Result<String, StoreError> {
        self.store_kind(data_url, Kind::Image)
    }

    pub fn store_chat_image(&self, data_url: &str, max_bytes: usize) -> Result<String, StoreError> {
        self.store_kind_with_image_limit(
            data_url,
            Kind::Image,
            max_bytes.min(crate::protocol::MAX_GUILD_UPLOAD_BYTES),
        )
    }

    pub fn store_chat_image_pair(
        &self,
        original: &str,
        preview: &str,
        max_original_bytes: usize,
    ) -> Result<(String, String), StoreError> {
        let (original_bytes, original_ext) = decode(
            original,
            Kind::Image,
            max_original_bytes.min(crate::protocol::MAX_GUILD_UPLOAD_BYTES),
        )?;
        let (preview_bytes, preview_ext) = decode(
            preview,
            Kind::Image,
            discordia_image_policy::MAX_OUTPUT_BYTES,
        )?;
        if !matches!(preview_ext, "jpg" | "png") {
            return Err(StoreError::Unsupported);
        }
        discordia_image_policy::validate_preview(&preview_bytes)
            .map_err(|_| StoreError::Unsupported)?;

        let original_name = format!(
            "{}.{}",
            hex::encode(Sha256::digest(&original_bytes)),
            original_ext
        );
        let preview_name = format!(
            "{}.{}",
            hex::encode(Sha256::digest(&preview_bytes)),
            preview_ext
        );
        let _write = self.writes.lock().map_err(|_| StoreError::Io)?;
        let mut pending: Vec<(PathBuf, &[u8])> = Vec::new();
        for (name, bytes) in [
            (original_name.as_str(), original_bytes.as_slice()),
            (preview_name.as_str(), preview_bytes.as_slice()),
        ] {
            let path = self.dir.join(name);
            if !path.exists() && !pending.iter().any(|(other, _)| other == &path) {
                pending.push((path, bytes));
            }
        }
        let incoming = pending.iter().fold(0u64, |total, (_, bytes)| {
            total.saturating_add(bytes.len() as u64)
        });
        self.evict_previews(incoming, 0);
        if self.used_bytes().saturating_add(incoming) > self.max_bytes() {
            return Err(StoreError::Full);
        }

        let temporary = pending
            .iter()
            .map(|(path, _)| {
                path.file_name().map(|name| {
                    self.dir.join(format!(
                        ".{}.{}.tmp",
                        name.to_string_lossy(),
                        uuid::Uuid::new_v4()
                    ))
                })
            })
            .collect::<Option<Vec<_>>>()
            .ok_or(StoreError::Io)?;
        for ((_, bytes), temp_path) in pending.iter().zip(&temporary) {
            if std::fs::write(temp_path, bytes).is_err() {
                for temp_path in &temporary {
                    let _ = std::fs::remove_file(temp_path);
                }
                return Err(StoreError::Io);
            }
        }
        let mut created: Vec<PathBuf> = Vec::new();
        for ((path, _), temp_path) in pending.iter().zip(&temporary) {
            if std::fs::rename(temp_path, path).is_err() {
                for path in &created {
                    let _ = std::fs::remove_file(path);
                }
                for temp_path in &temporary {
                    let _ = std::fs::remove_file(temp_path);
                }
                return Err(StoreError::Io);
            }
            created.push(path.clone());
        }
        self.used.fetch_add(incoming, Ordering::Relaxed);
        Ok((
            format!("{SENTINEL}{original_name}"),
            format!("{SENTINEL}{preview_name}"),
        ))
    }

    pub fn store_sound_data_url(&self, data_url: &str) -> Result<String, StoreError> {
        self.store_kind(data_url, Kind::Sound)
    }

    pub fn store_file_data_url(&self, data_url: &str) -> Result<String, StoreError> {
        self.store_kind(data_url, Kind::File)
    }

    pub fn store_bundle_data_url(&self, data_url: &str) -> Result<String, StoreError> {
        self.store_kind(data_url, Kind::Bundle)
    }

    /// The name a bundle would be stored under, without storing it: what is
    /// not the bundle a manifest names never reaches the disk or the quota.
    pub fn bundle_name(data_url: &str) -> Result<String, StoreError> {
        let (bytes, ext) = decode(data_url, Kind::Bundle, 0)?;
        Ok(format!("{}.{ext}", hex::encode(Sha256::digest(&bytes))))
    }

    fn store_kind(&self, data_url: &str, kind: Kind) -> Result<String, StoreError> {
        self.store_kind_with_image_limit(data_url, kind, crate::protocol::MAX_IMAGE_BYTES)
    }

    fn store_kind_with_image_limit(
        &self,
        data_url: &str,
        kind: Kind,
        max_image_bytes: usize,
    ) -> Result<String, StoreError> {
        let (bytes, ext) = decode(data_url, kind, max_image_bytes)?;
        let hash = hex::encode(Sha256::digest(&bytes));
        let name = format!("{hash}.{ext}");
        let _write = self.writes.lock().map_err(|_| StoreError::Io)?;
        let path = self.dir.join(&name);
        if path.exists() {
            return Ok(format!("{SENTINEL}{name}"));
        }
        let len = bytes.len() as u64;
        self.evict_previews(len, 0);
        if self.used_bytes().saturating_add(len) > self.max_bytes() {
            return Err(StoreError::Full);
        }
        static TMP: AtomicU64 = AtomicU64::new(0);
        let tmp = self.dir.join(format!(
            ".{name}.{}.tmp",
            TMP.fetch_add(1, Ordering::Relaxed)
        ));
        #[cfg(windows)]
        if matches!(kind, Kind::File) {
            let mut zone = tmp.as_os_str().to_owned();
            zone.push(":Zone.Identifier");
            if std::fs::write(zone, b"[ZoneTransfer]\r\nZoneId=3\r\n").is_err() {
                let _ = std::fs::remove_file(&tmp);
                return Err(StoreError::Io);
            }
        }
        if std::fs::write(&tmp, &bytes).is_err() {
            let _ = std::fs::remove_file(&tmp);
            return Err(StoreError::Io);
        }
        if std::fs::rename(&tmp, &path).is_err() {
            let _ = std::fs::remove_file(&tmp);
            return Err(StoreError::Io);
        }
        self.used.fetch_add(len, Ordering::Relaxed);
        Ok(format!("{SENTINEL}{name}"))
    }

    pub fn inline(&self, stored: &str) -> Option<String> {
        let Some(name) = stored.strip_prefix(SENTINEL) else {
            return Some(stored.to_string());
        };
        let name = sanitize(name)?;
        let bytes = std::fs::read(self.dir.join(&name)).ok()?;
        let mime = mime_for_name(&name);
        let b64 = base64::engine::general_purpose::STANDARD.encode(bytes);
        Some(format!("data:{mime};base64,{b64}"))
    }

    /// What `inline` would return, sized from the file's metadata alone, so a
    /// response budget is checked before a blob is read and encoded.
    pub fn inlined_len(&self, stored: &str) -> Option<usize> {
        let size = self.stored_size(stored)? as usize;
        let name = stored.strip_prefix(SENTINEL)?;
        Some("data:;base64,".len() + mime_for_name(name).len() + size.div_ceil(3) * 4)
    }

    pub fn sweep(&self, referenced: &HashSet<String>, grace: Duration) -> SweepReport {
        self.sweep_kind(referenced, grace, false)
    }

    pub fn sweep_files(&self, referenced: &HashSet<String>) -> SweepReport {
        self.sweep_kind(referenced, Duration::ZERO, true)
    }

    fn sweep_kind(
        &self,
        referenced: &HashSet<String>,
        grace: Duration,
        files_only: bool,
    ) -> SweepReport {
        let mut report = SweepReport::default();
        let Ok(_write) = self.writes.lock() else {
            return report;
        };
        let Ok(entries) = std::fs::read_dir(&self.dir) else {
            return report;
        };
        let now = SystemTime::now();
        for entry in entries.flatten() {
            if !is_blob(&entry) {
                continue;
            }
            let name = entry.file_name().to_string_lossy().into_owned();
            if files_only && !name.ends_with(".bin") {
                continue;
            }
            let owner = preview_owner(&name);
            if referenced.contains(&name)
                || owner.as_ref().is_some_and(|(version, source)| {
                    *version == discordia_image_policy::VERSION && referenced.contains(*source)
                })
            {
                report.kept += 1;
                continue;
            }
            let Ok(meta) = entry.metadata() else { continue };
            let young = meta
                .modified()
                .ok()
                .and_then(|m| now.duration_since(m).ok())
                .is_none_or(|age| age < grace);
            if young {
                report.too_young += 1;
                continue;
            }
            let size = meta.len();
            if std::fs::remove_file(entry.path()).is_ok() {
                report.deleted += 1;
                report.freed_bytes += size;
                if owner.is_some() {
                    self.preview_used.fetch_sub(size, Ordering::Relaxed);
                }
            }
        }
        let mut used = self.used.load(Ordering::Relaxed);
        loop {
            match self.used.compare_exchange_weak(
                used,
                used.saturating_sub(report.freed_bytes),
                Ordering::Relaxed,
                Ordering::Relaxed,
            ) {
                Ok(_) => break,
                Err(current) => used = current,
            }
        }
        report
    }

    pub fn stored_size(&self, stored: &str) -> Option<u64> {
        let name = sanitize(stored.strip_prefix(SENTINEL)?)?;
        std::fs::metadata(self.dir.join(name)).ok().map(|m| m.len())
    }

    pub fn existing(&self, stored: &str) -> Option<String> {
        let name = sanitize(stored.strip_prefix(SENTINEL)?)?;
        self.dir
            .join(&name)
            .is_file()
            .then(|| format!("{SENTINEL}{name}"))
    }
}

/// Emoji rows hold the bare name and everything else the `media:` form.
pub fn is_address(stored: &str) -> bool {
    sanitize(stored.strip_prefix(SENTINEL).unwrap_or(stored)).is_some()
}

/// Exactly the names the store writes. Any other spelling of one — capitals
/// above all — opens the same file on a case-insensitive volume while slipping
/// past every check that compares names.
fn sanitize(name: &str) -> Option<String> {
    let (hash, ext) = name.split_once('.')?;
    let lower_hex = |c: char| c.is_ascii_digit() || ('a'..='f').contains(&c);
    (hash.len() == 64 && hash.chars().all(lower_hex) && STORED_EXTENSIONS.contains(&ext))
        .then(|| name.to_string())
}

const STORED_EXTENSIONS: [&str; 10] = [
    "png", "jpg", "gif", "webp", "avif", "mp3", "ogg", "wav", "bin", "dxa",
];

/// A blob the store wrote: a regular file under a sentinel name. The sweep
/// deletes only these, so nothing it finds in the directory leads it elsewhere.
fn is_blob(entry: &std::fs::DirEntry) -> bool {
    entry.file_type().is_ok_and(|t| t.is_file())
        && (sanitize(&entry.file_name().to_string_lossy()).is_some()
            || preview_owner(&entry.file_name().to_string_lossy()).is_some())
}

fn preview_owner(name: &str) -> Option<(u8, &str)> {
    let (version, source) = name
        .strip_prefix("preview-")?
        .strip_suffix(".thumb")?
        .split_once('-')?;
    let parsed = version.parse::<u8>().ok()?;
    if parsed.to_string() != version {
        return None;
    }
    let version = parsed;
    let source_name = sanitize(source)?;
    matches!(
        source_name.rsplit_once('.')?.1,
        "png" | "jpg" | "gif" | "webp" | "avif"
    )
    .then_some((version, source))
}

impl MediaStore {
    fn evict_previews(&self, incoming: u64, preview_incoming: u64) {
        let limit = (self.max_bytes() / 8).min(128 * 1024 * 1024);
        if self.used_bytes().saturating_add(incoming) <= self.max_bytes()
            && (preview_incoming == 0
                || self
                    .preview_used
                    .load(Ordering::Relaxed)
                    .saturating_add(preview_incoming)
                    <= limit)
        {
            return;
        }
        let Ok(entries) = std::fs::read_dir(&self.dir) else {
            return;
        };
        let mut files: Vec<_> = entries
            .flatten()
            .filter(|e| {
                e.file_type().is_ok_and(|t| t.is_file())
                    && preview_owner(&e.file_name().to_string_lossy()).is_some()
            })
            .filter_map(|e| {
                e.metadata()
                    .ok()
                    .map(|m| (m.modified().ok(), e.path(), m.len()))
            })
            .collect();
        files.sort_by_key(|f| f.0);
        for (_, path, size) in files {
            if self.used_bytes().saturating_add(incoming) <= self.max_bytes()
                && (preview_incoming == 0
                    || self
                        .preview_used
                        .load(Ordering::Relaxed)
                        .saturating_add(preview_incoming)
                        <= limit)
            {
                break;
            }
            if std::fs::remove_file(path).is_ok() {
                self.used.fetch_sub(size, Ordering::Relaxed);
                self.preview_used.fetch_sub(size, Ordering::Relaxed);
            }
        }
    }

    pub fn preview(&self, stored: &str, budget: usize) -> Option<(String, bool)> {
        use std::io::Read;
        let name = sanitize(stored.strip_prefix(SENTINEL)?)?;
        if !matches!(
            name.rsplit_once('.')?.1,
            "png" | "jpg" | "gif" | "webp" | "avif"
        ) {
            return None;
        }
        let size = self.stored_size(stored)?;
        if size > discordia_image_policy::MAX_INPUT_BYTES as u64 {
            return None;
        }
        let stripe = usize::from(u8::from_str_radix(&name[..2], 16).ok()?) % 16;
        let _same = self.preview_locks[stripe].lock().ok()?;
        let cached = self.dir.join(format!(
            "preview-{}-{name}.thumb",
            discordia_image_policy::VERSION
        ));
        if let Ok(meta) = std::fs::symlink_metadata(&cached)
            && meta.file_type().is_file()
            && meta.len() <= discordia_image_policy::MAX_OUTPUT_BYTES as u64
        {
            if (meta.len() as usize).div_ceil(3) * 4 + "data:image/jpeg;base64,".len() > budget {
                return None;
            }
            if let Ok(bytes) = std::fs::read(&cached)
                && let Ok(format) = image::guess_format(&bytes)
            {
                let result = format!(
                    "data:{};base64,{}",
                    format.to_mime_type(),
                    base64::engine::general_purpose::STANDARD.encode(bytes)
                );
                return (result.len() <= budget).then_some((result, false));
            }
        }
        let mut bytes = Vec::new();
        std::fs::File::open(self.dir.join(&name))
            .ok()?
            .take(discordia_image_policy::MAX_INPUT_BYTES as u64 + 1)
            .read_to_end(&mut bytes)
            .ok()?;
        let prepared = match discordia_image_policy::create(&bytes) {
            Ok(Some(preview)) => preview,
            _ => {
                let mime = mime_for_name(&name);
                if "data:;base64,".len() + mime.len() + bytes.len().div_ceil(3) * 4 > budget {
                    return None;
                }
                return Some((
                    format!(
                        "data:{mime};base64,{}",
                        base64::engine::general_purpose::STANDARD.encode(bytes)
                    ),
                    true,
                ));
            }
        };
        let result = format!(
            "data:{};base64,{}",
            prepared.mime,
            base64::engine::general_purpose::STANDARD.encode(&prepared.bytes)
        );
        if result.len() > budget {
            return None;
        }
        let len = prepared.bytes.len() as u64;
        if let Ok(_write) = self.writes.lock() {
            let limit = (self.max_bytes() / 8).min(128 * 1024 * 1024);
            if len <= limit {
                self.evict_previews(len, len);
                if self.used_bytes().saturating_add(len) <= self.max_bytes()
                    && self
                        .preview_used
                        .load(Ordering::Relaxed)
                        .saturating_add(len)
                        <= limit
                    && !cached.exists()
                {
                    let temporary = self
                        .dir
                        .join(format!(".preview-{}.tmp", uuid::Uuid::new_v4()));
                    if std::fs::write(&temporary, &prepared.bytes).is_ok()
                        && std::fs::rename(&temporary, &cached).is_ok()
                    {
                        self.used.fetch_add(len, Ordering::Relaxed);
                        self.preview_used.fetch_add(len, Ordering::Relaxed);
                    } else if let Err(error) = std::fs::remove_file(&temporary)
                        && error.kind() != std::io::ErrorKind::NotFound
                    {
                        tracing::debug!(%error,"preview temporary cleanup failed");
                    }
                }
            }
        }
        Some((result, false))
    }
}

fn decode(
    data_url: &str,
    kind: Kind,
    max_image_bytes: usize,
) -> Result<(Vec<u8>, &'static str), StoreError> {
    let unsupported = match kind {
        Kind::Image => StoreError::Unsupported,
        Kind::Sound => StoreError::UnsupportedSound,
        Kind::File | Kind::Bundle => StoreError::UnsupportedFile,
    };
    let rest = data_url.strip_prefix("data:").ok_or(unsupported)?;
    let (mime, payload) = rest.split_once(";base64,").ok_or(unsupported)?;
    let ext = ext_for_mime(mime, kind).ok_or(unsupported)?;
    let bytes = base64::engine::general_purpose::STANDARD
        .decode(payload)
        .map_err(|_| unsupported)?;
    if matches!(kind, Kind::Image) && bytes.len() > max_image_bytes {
        return Err(StoreError::ImageTooLarge);
    }
    if matches!(kind, Kind::Bundle) && bytes.len() > crate::protocol::MAX_BUNDLE_BYTES {
        return Err(StoreError::UnsupportedFile);
    }
    if !looks_like(ext, &bytes) {
        return Err(unsupported);
    }
    if matches!(kind, Kind::Image) && discordia_image_policy::bounds::check(&bytes).is_err() {
        return Err(StoreError::ImageBounds);
    }
    Ok((bytes, ext))
}

pub fn is_image_address(raw: &str) -> bool {
    raw.strip_prefix(SENTINEL)
        .and_then(sanitize)
        .is_some_and(|name| {
            name.rsplit_once('.')
                .is_some_and(|(_, ext)| matches!(ext, "png" | "jpg" | "gif" | "webp" | "avif"))
        })
}

/// Kept apart so a message picture or an avatar can never be stored as audio.
#[derive(Clone, Copy)]
enum Kind {
    Image,
    Sound,
    File,
    Bundle,
}

fn ext_for_mime(mime: &str, kind: Kind) -> Option<&'static str> {
    match (kind, mime) {
        (Kind::File, "application/octet-stream") => Some("bin"),
        (Kind::Bundle, crate::protocol::BUNDLE_MIME) => Some("dxa"),
        (Kind::Image, "image/png") => Some("png"),
        (Kind::Image, "image/jpeg" | "image/jpg") => Some("jpg"),
        (Kind::Image, "image/gif") => Some("gif"),
        (Kind::Image, "image/webp") => Some("webp"),
        (Kind::Image, "image/avif") => Some("avif"),
        (Kind::Sound, "audio/mpeg" | "audio/mp3") => Some("mp3"),
        (Kind::Sound, "audio/ogg" | "application/ogg") => Some("ogg"),
        (Kind::Sound, "audio/wav" | "audio/x-wav" | "audio/wave" | "audio/vnd.wave") => Some("wav"),
        _ => None,
    }
}

/// The claimed type is checked against the bytes, so what is stored under
/// `.png` decodes as one and nothing else can be parked here under that name.
fn looks_like(ext: &str, bytes: &[u8]) -> bool {
    match ext {
        "bin" => !bytes.is_empty(),
        "dxa" => crate::protocol::looks_like_bundle(bytes),
        "png" => bytes.starts_with(b"\x89PNG\r\n\x1a\n"),
        "jpg" => bytes.starts_with(&[0xFF, 0xD8, 0xFF]),
        "gif" => bytes.starts_with(b"GIF87a") || bytes.starts_with(b"GIF89a"),
        "webp" => bytes.len() >= 12 && &bytes[..4] == b"RIFF" && &bytes[8..12] == b"WEBP",
        "avif" => {
            bytes.len() >= 12
                && &bytes[4..8] == b"ftyp"
                && matches!(&bytes[8..12], b"avif" | b"avis")
        }
        "mp3" => {
            bytes.starts_with(b"ID3")
                || (bytes.len() >= 2 && bytes[0] == 0xFF && bytes[1] & 0xE0 == 0xE0)
        }
        "ogg" => bytes.starts_with(b"OggS"),
        "wav" => bytes.len() >= 12 && &bytes[..4] == b"RIFF" && &bytes[8..12] == b"WAVE",
        _ => false,
    }
}

fn mime_for_name(name: &str) -> &'static str {
    match name.rsplit_once('.').map(|(_, e)| e) {
        Some("png") => "image/png",
        Some("jpg") => "image/jpeg",
        Some("gif") => "image/gif",
        Some("webp") => "image/webp",
        Some("avif") => "image/avif",
        Some("mp3") => "audio/mpeg",
        Some("ogg") => "audio/ogg",
        Some("wav") => "audio/wav",
        Some("dxa") => crate::protocol::BUNDLE_MIME,
        _ => "application/octet-stream",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn chat_image_limit_does_not_expand_profile_uploads() {
        let (media, _dir) = store();
        let mut bytes = vec![0; crate::protocol::MAX_GUILD_UPLOAD_BYTES];
        bytes[..10].copy_from_slice(b"GIF89a\x01\x00\x01\x00");
        let url = format!(
            "data:image/gif;base64,{}",
            base64::engine::general_purpose::STANDARD.encode(&bytes)
        );
        assert_eq!(media.store_data_url(&url), Err(StoreError::ImageTooLarge));
        assert!(
            media
                .store_chat_image(&url, crate::protocol::MAX_GUILD_UPLOAD_BYTES)
                .is_ok()
        );
        assert_eq!(
            media.store_chat_image(&url, 2_000_000),
            Err(StoreError::ImageTooLarge)
        );
    }

    #[test]
    fn image_limit_counts_decoded_bytes_and_includes_exactly_two_mib() {
        let (media, _dir) = store();
        let mut bytes = vec![0; crate::protocol::MAX_IMAGE_BYTES];
        bytes[..10].copy_from_slice(b"GIF89a\x01\x00\x01\x00");
        let url = |bytes: &[u8]| {
            format!(
                "data:image/gif;base64,{}",
                base64::engine::general_purpose::STANDARD.encode(bytes)
            )
        };
        let input = url(&bytes);
        let address = media.store_data_url(&input).unwrap();
        assert_eq!(media.inline(&address).as_deref(), Some(input.as_str()));
        bytes.push(0);
        assert_eq!(
            media.store_data_url(&url(&bytes)),
            Err(StoreError::ImageTooLarge)
        );
    }

    #[test]
    fn opaque_files_cannot_be_images_and_expiry_sweeps_only_files() {
        let (media, dir) = store();
        let file = media
            .store_file_data_url("data:application/octet-stream;base64,TVo=")
            .unwrap();
        assert!(!is_image_address(&file));
        assert!(file.ends_with(".bin"));
        #[cfg(windows)]
        {
            let path = dir.path().join(file.strip_prefix("media:").unwrap());
            let mut zone = path.as_os_str().to_owned();
            zone.push(":Zone.Identifier");
            assert_eq!(
                std::fs::read_to_string(zone).unwrap(),
                "[ZoneTransfer]\r\nZoneId=3\r\n"
            );
        }
        let _ = dir;
        let image = media.store_data_url(PNG).unwrap();
        assert!(is_image_address(&image));
        let report = media.sweep_files(&HashSet::new());
        assert_eq!(report.deleted, 1);
        assert!(media.inline(&file).is_none());
        assert!(media.inline(&image).is_some());
    }

    /// The sweep deletes in its directory, so that must be a real one, and it
    /// deletes only what the store wrote there.
    #[cfg(unix)]
    #[test]
    fn the_sweep_touches_only_blobs_in_a_real_directory() {
        let root = tempdir::Dir::new();
        let precious = root.path().join("operator");
        std::fs::create_dir_all(&precious).unwrap();
        std::fs::write(precious.join("notes.txt"), b"keep").unwrap();
        let linked = root.path().join("media");
        std::os::unix::fs::symlink(&precious, &linked).unwrap();
        assert!(
            MediaStore::open(linked, DEFAULT_MAX_BYTES).is_err(),
            "a symlinked media directory was opened"
        );

        let (media, dir) = store();
        let image = media.store_data_url(PNG).unwrap();
        std::fs::write(dir.path().join("notes.txt"), b"keep").unwrap();
        std::os::unix::fs::symlink(
            precious.join("notes.txt"),
            dir.path().join(format!("{}.png", "a".repeat(64))),
        )
        .unwrap();
        let report = media.sweep(&HashSet::new(), Duration::ZERO);
        assert_eq!(report.deleted, 1, "only the stored blob");
        assert!(media.inline(&image).is_none());
        assert!(dir.path().join("notes.txt").exists());
        assert!(precious.join("notes.txt").exists());
    }

    #[test]
    fn a_name_is_an_address_only_as_the_store_writes_it() {
        let hash = "ab".repeat(32);
        assert!(is_address(&format!("media:{hash}.png")));
        for odd in [
            format!("media:{}.png", hash.to_uppercase()),
            format!("media:{hash}.PNG"),
            format!("media:{hash}.exe"),
            format!("media:{hash}.png.bin"),
        ] {
            assert!(!is_address(&odd), "{odd}");
        }
        let (media, _dir) = store();
        let image = media.store_data_url(PNG).unwrap();
        assert_eq!(
            media.inlined_len(&image),
            media.inline(&image).map(|s| s.len())
        );
    }

    fn store() -> (MediaStore, tempdir::Dir) {
        let dir = tempdir::Dir::new();
        (
            MediaStore::open(dir.path(), DEFAULT_MAX_BYTES).expect("open"),
            dir,
        )
    }

    mod tempdir {
        use std::path::PathBuf;
        use std::sync::atomic::{AtomicU32, Ordering};
        pub struct Dir(PathBuf);
        impl Dir {
            pub fn new() -> Dir {
                static N: AtomicU32 = AtomicU32::new(0);
                let p = std::env::temp_dir().join(format!(
                    "dxf-media-{}-{}",
                    std::process::id(),
                    N.fetch_add(1, Ordering::Relaxed)
                ));
                std::fs::create_dir_all(&p).expect("mkdir");
                Dir(p)
            }
            pub fn path(&self) -> PathBuf {
                self.0.clone()
            }
        }
        impl Drop for Dir {
            fn drop(&mut self) {
                let _ = std::fs::remove_dir_all(&self.0);
            }
        }
    }

    const PNG: &str = "data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mNkYPhfDwAChwGA60e6kgAAAABJRU5ErkJggg==";

    fn png_bytes() -> u64 {
        let payload = PNG.split_once(";base64,").unwrap().1;
        base64::engine::general_purpose::STANDARD
            .decode(payload)
            .unwrap()
            .len() as u64
    }

    #[test]
    fn an_unreferenced_blob_is_reclaimed_and_a_referenced_one_is_not() {
        let (media, dir) = store();
        let sentinel = media.store_data_url(PNG).expect("stored");
        let name = sentinel.strip_prefix(SENTINEL).unwrap().to_string();
        assert!(dir.path().join(&name).exists(), "blob was written");

        let referenced: HashSet<String> = [name.clone()].into_iter().collect();
        let report = media.sweep(&referenced, Duration::ZERO);
        assert_eq!(report.kept, 1);
        assert_eq!(report.deleted, 0);
        assert!(dir.path().join(&name).exists());

        let report = media.sweep(&HashSet::new(), Duration::ZERO);
        assert_eq!(report.deleted, 1);
        assert!(report.freed_bytes > 0, "freed bytes must be counted");
        assert!(!dir.path().join(&name).exists());
    }

    #[test]
    fn a_young_orphan_survives_the_grace_period() {
        let (media, dir) = store();
        let sentinel = media.store_data_url(PNG).expect("stored");
        let name = sentinel.strip_prefix(SENTINEL).unwrap().to_string();

        let report = media.sweep(&HashSet::new(), Duration::from_secs(3600));
        assert_eq!(report.deleted, 0, "a blob written seconds ago must survive");
        assert_eq!(report.too_young, 1);
        assert!(dir.path().join(&name).exists());
    }

    #[test]
    fn only_a_content_address_gets_past_sanitize() {
        let ok = format!("{}.png", "a".repeat(64));
        assert_eq!(sanitize(&ok).as_deref(), Some(ok.as_str()));

        for bad in [
            "../../etc/passwd",
            "..%2f..%2fetc%2fpasswd",
            "....//....//etc/passwd",
            &format!("../{}.png", "a".repeat(64)),
            &format!("{}/../../secret.png", "a".repeat(64)),
            "/etc/passwd",
            r"C:\Windows\win.ini",
            r"\\server\share\file.png",
            &format!("{}.png", "g".repeat(64)),
            &format!("{}.png", "a".repeat(63)),
            &format!("{}.png", "a".repeat(65)),
            &format!("{}.", "a".repeat(64)),
            &format!("{}.p n g", "a".repeat(64)),
            &format!("{}.toolong", "a".repeat(64)),
            &"a".repeat(64),
            "",
        ] {
            assert_eq!(sanitize(bad), None, "sanitize accepted {bad:?}");
        }
    }

    #[test]
    fn existing_answers_only_for_a_blob_on_disk() {
        let (media, dir) = store();
        std::fs::write(dir.path().join("secret.txt"), b"not a picture").expect("write");
        let stored = media.store_data_url(PNG).expect("stored");

        assert_eq!(media.existing(&stored).as_deref(), Some(stored.as_str()));
        assert!(media.existing("media:secret.txt").is_none());
        assert!(media.existing("media:../secret.txt").is_none());
        assert!(
            media
                .existing(&format!("media:{}.png", "b".repeat(64)))
                .is_none(),
            "a well-formed address nobody uploaded is not one"
        );
    }

    #[test]
    fn a_temp_file_is_never_swept() {
        let (media, dir) = store();
        let tmp = dir.path().join(".deadbeef.png.tmp");
        std::fs::write(&tmp, b"half a picture").expect("write");

        let report = media.sweep(&HashSet::new(), Duration::ZERO);
        assert_eq!(report.deleted, 0);
        assert!(tmp.exists(), "the temp file must be left for its owner");
    }

    #[test]
    fn the_bytes_have_to_be_what_the_label_says() {
        let (media, _dir) = store();
        let png_payload = PNG.split_once(";base64,").unwrap().1;

        for wrong in ["image/jpeg", "image/gif", "image/webp", "image/avif"] {
            assert_eq!(
                media.store_data_url(&format!("data:{wrong};base64,{png_payload}")),
                Err(StoreError::Unsupported),
                "PNG bytes were accepted as {wrong}"
            );
        }
        let html = base64::engine::general_purpose::STANDARD.encode(b"<html>hi</html>");
        assert_eq!(
            media.store_data_url(&format!("data:image/png;base64,{html}")),
            Err(StoreError::Unsupported)
        );
        assert_eq!(
            media.store_data_url("data:image/svg+xml;base64,PHN2Zz4="),
            Err(StoreError::Unsupported)
        );
        assert_eq!(
            media.store_data_url("data:image/png;base64,!!!not base64"),
            Err(StoreError::Unsupported)
        );
        assert!(media.store_data_url(PNG).is_ok());
    }

    #[test]
    fn sounds_and_pictures_never_cross() {
        let (media, _dir) = store();
        let b64 = |b: &[u8]| base64::engine::general_purpose::STANDARD.encode(b);
        let mut wav = b"RIFF\x24\0\0\0WAVEfmt ".to_vec();
        wav.extend_from_slice(&[0; 16]);
        let wav = format!("data:audio/wav;base64,{}", b64(&wav));
        let mp3 = format!("data:audio/mpeg;base64,{}", b64(b"ID3\x04\0\0\0\0\0\0rest"));
        let ogg = format!("data:audio/ogg;base64,{}", b64(b"OggS\0\x02rest"));

        for sound in [&wav, &mp3, &ogg] {
            let stored = media
                .store_sound_data_url(sound)
                .expect("a sound is stored");
            assert!(media.inline(&stored).unwrap().starts_with("data:audio/"));
            assert_eq!(media.store_data_url(sound), Err(StoreError::Unsupported));
        }
        assert_eq!(
            media.store_sound_data_url(PNG),
            Err(StoreError::UnsupportedSound)
        );
        assert_eq!(
            media.store_sound_data_url(&format!("data:audio/mpeg;base64,{}", b64(b"<html>"))),
            Err(StoreError::UnsupportedSound),
            "the bytes are checked for sounds too"
        );
    }

    #[test]
    fn the_quota_is_enforced_and_follows_writes_and_sweeps() {
        let dir = tempdir::Dir::new();
        let media = MediaStore::open(dir.path(), png_bytes() + 10).expect("open");
        assert_eq!(media.used_bytes(), 0);

        let stored = media.store_data_url(PNG).expect("first fits");
        assert_eq!(media.used_bytes(), png_bytes());
        assert_eq!(
            media.store_data_url(PNG).as_deref(),
            Ok(stored.as_str()),
            "the same bytes again cost nothing"
        );

        const OTHER: &str = "data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mP8z8BQDwAEhQGAhKmMIQAAAABJRU5ErkJggg==";
        assert_eq!(media.store_data_url(OTHER), Err(StoreError::Full));

        let report = media.sweep(&HashSet::new(), Duration::ZERO);
        assert_eq!(report.deleted, 1);
        assert_eq!(media.used_bytes(), 0, "a sweep gives the space back");
        assert!(media.store_data_url(OTHER).is_ok());

        let reopened = MediaStore::open(dir.path(), DEFAULT_MAX_BYTES).expect("reopen");
        assert_eq!(
            reopened.used_bytes(),
            png_bytes(),
            "usage is recounted at open"
        );
    }
}
