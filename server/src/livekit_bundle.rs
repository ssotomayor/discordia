use std::fs;
use std::io;
use std::net::IpAddr;
use std::path::{Path, PathBuf};
use std::time::Duration;

use rand::RngCore;
use sha2::{Digest, Sha256};
use tokio::process::{Child, Command};

mod listener;
mod ownership;
pub use ownership::HostLease;

const LIVEKIT_BIN: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/livekit-server.gz"));
const LIVEKIT_SHA256: &[u8; 32] =
    include_bytes!(concat!(env!("OUT_DIR"), "/livekit-server.sha256"));
const LIVEKIT_SIZE: &str = include_str!(concat!(env!("OUT_DIR"), "/livekit-server.size"));

const LIVEKIT_DIGEST: &str = include_str!(concat!(env!("OUT_DIR"), "/livekit-server.sha"));

const LEGACY_BIN_STEM: &str = "livekit-server";
#[cfg(target_os = "windows")]
const LIVEKIT_BIN_STEM: &str = "Gromi-RTC";
#[cfg(not(target_os = "windows"))]
const LIVEKIT_BIN_STEM: &str = LEGACY_BIN_STEM;

#[cfg(target_os = "windows")]
const LIVEKIT_BIN_EXT: &str = ".exe";
#[cfg(not(target_os = "windows"))]
const LIVEKIT_BIN_EXT: &str = "";

pub const DEFAULT_LIVEKIT_PORT: u16 = 7880;

pub const LIVEKIT_PORT_ENV: &str = "GROMI_LIVEKIT_PORT";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LivekitPorts {
    pub ws: u16,
    pub tcp: u16,
    pub udp: u16,
}

impl LivekitPorts {
    fn from_base(base: u16) -> LivekitPorts {
        LivekitPorts {
            ws: base,
            tcp: base + 1,
            udp: base + 2,
        }
    }
}

pub fn ports_from(raw: Option<&str>) -> LivekitPorts {
    let base = raw
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .and_then(|v| v.parse::<u16>().ok())
        .filter(|b| *b > 0 && *b <= u16::MAX - 2)
        .unwrap_or(DEFAULT_LIVEKIT_PORT);
    LivekitPorts::from_base(base)
}

pub fn ports() -> LivekitPorts {
    static PORTS: std::sync::OnceLock<LivekitPorts> = std::sync::OnceLock::new();
    *PORTS.get_or_init(|| {
        ports_from(
            gromi_protocol::legacy::var(LIVEKIT_PORT_ENV)
                .ok()
                .as_deref(),
        )
    })
}

pub const DEFAULT_LIVEKIT_TCP_PORT: u16 = 7881;
pub const DEFAULT_LIVEKIT_UDP_PORT: u16 = 7882;

pub const KEYS_FILE: &str = "livekit-keys";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Credentials {
    pub key: String,
    pub secret: String,
}

impl Credentials {
    pub fn generate() -> Credentials {
        let mut bytes = [0u8; 36];
        rand::rngs::OsRng.fill_bytes(&mut bytes);
        Credentials {
            key: format!("dxf{}", hex::encode(&bytes[..4])),
            secret: hex::encode(&bytes[4..]),
        }
    }

    fn parse(contents: &str) -> Option<Credentials> {
        let mut lines = contents.lines().map(str::trim);
        let key = lines.next().filter(|l| !l.is_empty())?;
        let secret = lines.next().filter(|l| !l.is_empty())?;
        Some(Credentials {
            key: key.into(),
            secret: secret.into(),
        })
    }
}

pub fn credentials(data_dir: &Path) -> io::Result<Credentials> {
    let path = data_dir.join(KEYS_FILE);
    if let Ok(contents) = fs::read_to_string(&path)
        && let Some(creds) = Credentials::parse(&contents)
    {
        return Ok(creds);
    }
    let creds = Credentials::generate();
    fs::create_dir_all(data_dir)?;
    let tmp = data_dir.join(format!("{KEYS_FILE}.tmp"));
    let _ = fs::remove_file(&tmp);
    write_private(&tmp, format!("{}\n{}\n", creds.key, creds.secret))?;
    fs::rename(&tmp, &path)?;
    Ok(creds)
}

// A pair that lives one run still lets voice work; a fixed literal would let anyone in.
pub fn credentials_or_ephemeral(data_dir: &Path) -> Credentials {
    credentials(data_dir).unwrap_or_else(|e| {
        tracing::error!(
            error = %e,
            path = %data_dir.join(KEYS_FILE).display(),
            "cannot persist livekit credentials; voice keys will change on restart"
        );
        Credentials::generate()
    })
}

#[cfg(unix)]
pub(crate) fn write_private(path: &Path, contents: String) -> io::Result<()> {
    use std::io::Write;
    use std::os::unix::fs::OpenOptionsExt;
    fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(path)?
        .write_all(contents.as_bytes())
}

#[cfg(not(unix))]
pub(crate) fn write_private(path: &Path, contents: String) -> io::Result<()> {
    fs::write(path, contents)
}

#[cfg(unix)]
fn private_dir(dir: &Path) -> io::Result<()> {
    use std::os::unix::fs::{DirBuilderExt, PermissionsExt};
    if let Some(parent) = dir.parent() {
        fs::create_dir_all(parent)?;
    }
    if let Err(e) = fs::DirBuilder::new().mode(0o700).create(dir)
        && !dir.is_dir()
    {
        return Err(e);
    }
    fs::set_permissions(dir, fs::Permissions::from_mode(0o700))
}

#[cfg(not(unix))]
fn private_dir(dir: &Path) -> io::Result<()> {
    fs::create_dir_all(dir)
}

fn write_executable(
    path: &Path,
    compressed: &[u8],
    size: u64,
    digest: &[u8; 32],
) -> io::Result<()> {
    use std::io::Read;
    let mut opts = fs::OpenOptions::new();
    opts.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        opts.mode(0o755);
    }
    let mut file = opts.open(path)?;
    let decoder = flate2::read::GzDecoder::new(compressed);
    let written = io::copy(&mut decoder.take(size.saturating_add(1)), &mut file)?;
    drop(file);
    if written != size || file_digest(path)? != *digest {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "bundled livekit integrity check failed",
        ));
    }
    Ok(())
}

fn file_digest(path: &Path) -> io::Result<[u8; 32]> {
    let mut hasher = Sha256::new();
    io::copy(&mut fs::File::open(path)?, &mut hasher)?;
    Ok(hasher.finalize().into())
}

// Whatever sits under the name gets executed, so the name alone is not proof of what it is.
fn ensure_binary(
    dir: &Path,
    name: &str,
    compressed: &[u8],
    expected: &[u8; 32],
    size: u64,
) -> io::Result<PathBuf> {
    let path = dir.join(name);
    if fs::metadata(&path).is_ok_and(|m| m.len() == size)
        && file_digest(&path).ok().as_ref() == Some(expected)
    {
        return Ok(path);
    }
    let tmp = dir.join(format!("{name}.tmp"));
    let _ = fs::remove_file(&tmp);
    if let Err(error) = write_executable(&tmp, compressed, size, expected) {
        let _ = fs::remove_file(&tmp);
        return Err(error);
    }
    fs::rename(&tmp, &path)?;
    Ok(path)
}

// Each bundle upgrade lands under a new digest; the previous 50 MB would otherwise stay forever.
fn sweep_stale(dir: &Path, keep: &str) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let name = entry.file_name();
        let Some(name) = name.to_str() else { continue };
        #[cfg(windows)]
        if name != keep && bundle_directory_name(name) && entry.path().is_dir() {
            let _ = fs::remove_file(entry.path().join("Gromi-RTC.exe"));
            let _ = fs::remove_dir(entry.path());
        }
        if bundled_image_name(name) && name != keep && !name.ends_with(".pid") {
            let _ = fs::remove_file(entry.path());
        }
    }
}

pub struct LivekitSubprocess {
    child: Child,
    pid_file: PathBuf,
    _ownership: ownership::MediaOwnership,
}

pub struct WatchedSfu {
    access: crate::livekit::LocalSfu,
    task: tokio::task::JoinHandle<()>,
}

impl LivekitSubprocess {
    pub fn watch(mut self, access: crate::livekit::LocalSfu) -> WatchedSfu {
        let lease = access.clone();
        let task = tokio::spawn(async move {
            let status = self.child.wait().await;
            lease.set(false);
            tracing::warn!(
                ?status,
                "bundled LiveKit stopped; local media access revoked"
            );
        });
        WatchedSfu { access, task }
    }
}

impl Drop for WatchedSfu {
    fn drop(&mut self) {
        self.access.set(false);
        self.task.abort();
    }
}

pub(crate) fn loopback_available(port: u16) -> bool {
    !listener::shadowed_on_loopback(port)
}

impl Drop for LivekitSubprocess {
    fn drop(&mut self) {
        // Kill before forgetting the pid. `kill_on_drop` would do it a moment
        // later, but the record removed first is the one `reclaim_orphan`
        // needs if the kill never lands.
        let _ = self.child.start_kill();
        let _ = fs::remove_file(&self.pid_file);
    }
}

#[cfg(test)]
fn pid_file_name() -> String {
    pid_file_name_for(ports().ws)
}

fn pid_file_name_for(port: u16) -> String {
    // The record must survive the Windows helper rename so an older orphan can be reclaimed.
    format!("{LEGACY_BIN_STEM}-{port}.pid")
}

fn bundled_image_name(name: &str) -> bool {
    [
        LIVEKIT_BIN_STEM,
        LEGACY_BIN_STEM,
        "Discordia-media",
        "Discordia-RTC",
    ]
    .iter()
    .any(|stem| {
        name.strip_prefix(stem)
            .is_some_and(|rest| rest.starts_with('-'))
    })
}

fn parse_pid_record(contents: &str) -> Option<(u32, &str)> {
    let mut lines = contents.lines();
    let pid = lines.next()?.trim().parse::<u32>().ok()?;
    let image = lines.next()?.trim();
    #[cfg(windows)]
    if Path::new(image).is_absolute()
        && Path::new(image)
            .file_name()
            .is_some_and(|name| name == "Gromi-RTC.exe")
    {
        return Some((pid, image));
    }
    bundled_image_name(image).then_some((pid, image))
}

#[cfg(windows)]
fn bundle_directory_name(name: &str) -> bool {
    name.strip_prefix("rtc-").is_some_and(|digest| {
        digest.len() == 16 && digest.bytes().all(|byte| byte.is_ascii_hexdigit())
    })
}

fn bundled_binary_path(dir: &Path) -> PathBuf {
    #[cfg(windows)]
    {
        dir.join(format!("rtc-{}", LIVEKIT_DIGEST.trim()))
            .join("Gromi-RTC.exe")
    }
    #[cfg(not(windows))]
    dir.join(format!(
        "{LIVEKIT_BIN_STEM}-{}-{}{LIVEKIT_BIN_EXT}",
        LIVEKIT_DIGEST.trim(),
        directory_scope(dir)
    ))
}

fn image_belongs_to(dir: &Path, image: &str) -> bool {
    #[cfg(windows)]
    if Path::new(image).is_absolute() {
        let Some(parent) = Path::new(image).parent() else {
            return false;
        };
        return parent
            .file_name()
            .and_then(|name| name.to_str())
            .is_some_and(bundle_directory_name)
            && parent.parent().is_some_and(|root| same_path(root, dir));
    }
    image.ends_with(&format!("-{}{LIVEKIT_BIN_EXT}", directory_scope(dir)))
}

#[cfg(windows)]
fn same_path(left: &Path, right: &Path) -> bool {
    match (left.canonicalize(), right.canonicalize()) {
        (Ok(left), Ok(right)) => left
            .as_os_str()
            .to_string_lossy()
            .eq_ignore_ascii_case(&right.as_os_str().to_string_lossy()),
        _ => false,
    }
}

fn directory_scope(dir: &Path) -> String {
    hex::encode(Sha256::digest(dir.to_string_lossy().as_bytes()))[..16].to_string()
}

fn reclaim_orphan(dir: &Path, port: u16) -> Result<(), String> {
    let path = dir.join(pid_file_name_for(port));
    let Ok(contents) = fs::read_to_string(&path) else {
        return Ok(());
    };
    if let Some((pid, image)) = parse_pid_record(&contents)
        && process_matches(pid, image)
    {
        if !image_belongs_to(dir, image) {
            return Err("An older media process is still running; its ownership cannot be verified. Stop that host before restarting it.".into());
        }
        tracing::warn!(
            pid,
            image,
            "killing a livekit-server left by a previous run"
        );
        kill_pid(pid);
    }
    let _ = fs::remove_file(&path);
    Ok(())
}

#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;
#[cfg(windows)]
const DETACHED_PROCESS: u32 = 0x0000_0008;

fn media_command(path: &Path) -> Command {
    let mut command = Command::new(path);
    command
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped())
        .kill_on_drop(true);
    #[cfg(windows)]
    // CREATE_NO_WINDOW still creates a headless conhost; our stdio pipes need no console.
    command.creation_flags(DETACHED_PROCESS);
    command
}

#[cfg(windows)]
fn process_matches(pid: u32, image: &str) -> bool {
    use std::os::windows::ffi::OsStringExt;
    use windows::Win32::{
        Foundation::CloseHandle,
        System::Threading::{
            OpenProcess, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION,
            QueryFullProcessImageNameW,
        },
    };
    use windows::core::PWSTR;
    // SAFETY: only limited image-path access is requested for this PID.
    let Ok(handle) = (unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) }) else {
        return false;
    };
    let mut buffer = vec![0_u16; 32768];
    let mut length = buffer.len() as u32;
    // SAFETY: the handle is live and the writable buffer has the supplied UTF-16 capacity.
    let result = unsafe {
        QueryFullProcessImageNameW(
            handle,
            PROCESS_NAME_WIN32,
            PWSTR(buffer.as_mut_ptr()),
            &mut length,
        )
    };
    // SAFETY: the query has completed and this handle is no longer used.
    if let Err(error) = unsafe { CloseHandle(handle) } {
        tracing::warn!(%error, "could not close media process query handle");
    }
    if result.is_err() {
        return false;
    }
    let actual = PathBuf::from(std::ffi::OsString::from_wide(&buffer[..length as usize]));
    if Path::new(image).is_absolute() {
        same_path(&actual, Path::new(image))
    } else {
        actual
            .file_name()
            .is_some_and(|name| name.to_string_lossy().eq_ignore_ascii_case(image))
    }
}

#[cfg(not(windows))]
fn process_matches(pid: u32, image: &str) -> bool {
    let out = std::process::Command::new("ps")
        .args(["-p", &pid.to_string(), "-o", "args="])
        .output();
    matches!(out, Ok(o) if String::from_utf8_lossy(&o.stdout).contains(image))
}

#[cfg(windows)]
fn kill_pid(pid: u32) {
    use std::os::windows::process::CommandExt;
    let _ = std::process::Command::new("taskkill")
        .args(["/F", "/PID", &pid.to_string()])
        .creation_flags(CREATE_NO_WINDOW)
        .output();
}

#[cfg(not(windows))]
fn kill_pid(pid: u32) {
    let _ = std::process::Command::new("kill")
        .args(["-9", &pid.to_string()])
        .output();
}

/// How the SFU learns the address it advertises to friends.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub enum Advertise {
    /// Interface addresses only: LAN friends, or a loopback-only host.
    #[default]
    Local,
    /// A router mapped the media ports to this public address.
    Mapped(IpAddr),
    /// No mapping: discover the public address through this STUN server and
    /// advertise it unverified, so a friend's TURN permission covers the
    /// address the SFU's packets leave the NAT from.
    Stun(String),
}

impl Advertise {
    pub fn mapped(ip: Option<IpAddr>) -> Self {
        ip.map(Advertise::Mapped).unwrap_or_default()
    }
}

pub async fn spawn_livekit(
    advertise: Advertise,
    creds: &Credentials,
    data_dir: &Path,
) -> Result<LivekitSubprocess, String> {
    spawn_livekit_with_ports(advertise, creds, data_dir, ports()).await
}

pub async fn spawn_livekit_with_ports(
    advertise: Advertise,
    creds: &Credentials,
    data_dir: &Path,
    p: LivekitPorts,
) -> Result<LivekitSubprocess, String> {
    if LIVEKIT_BIN.is_empty() {
        return Err("livekit-server binary not bundled in this build".into());
    }
    let bundle_size = LIVEKIT_SIZE
        .trim()
        .parse::<u64>()
        .map_err(|e| format!("invalid bundled livekit size: {e}"))?;

    let dir = data_dir.join("livekit");
    let ownership = ownership::MediaOwnership::claim(&dir, p)?;
    let binary = bundled_binary_path(&dir);
    let config_path = dir.join(format!("livekit-{}.yaml", p.ws));
    let config = config_yaml_for(&advertise, p, creds);

    let path = {
        let (dir, binary, config_path) = (dir.clone(), binary.clone(), config_path.clone());
        tokio::task::spawn_blocking(move || -> Result<PathBuf, String> {
            private_dir(&dir).map_err(|e| format!("livekit dir {}: {e}", dir.display()))?;
            reclaim_orphan(&dir, p.ws)?;
            let relative = binary.strip_prefix(&dir).map_err(|e| e.to_string())?;
            let keep = relative
                .components()
                .next()
                .ok_or("missing bundle path")?
                .as_os_str()
                .to_string_lossy();
            sweep_stale(&dir, &keep);
            let parent = binary.parent().ok_or("missing bundle directory")?;
            private_dir(parent).map_err(|e| format!("bundle directory: {e}"))?;
            let name = binary
                .file_name()
                .and_then(|name| name.to_str())
                .ok_or("invalid bundle name")?;
            let path = ensure_binary(parent, name, LIVEKIT_BIN, LIVEKIT_SHA256, bundle_size)
                .map_err(|e| format!("write livekit binary: {e}"))?;
            let _ = fs::remove_file(&config_path);
            write_private(&config_path, config)
                .map_err(|e| format!("write livekit config: {e}"))?;
            path.canonicalize().map_err(|e| format!("bundle path: {e}"))
        })
        .await
        .map_err(|e| format!("livekit extraction task: {e}"))??
    };

    let mut command = media_command(&path);
    command.arg("--config").arg(&config_path);
    let mut child = command.spawn().map_err(|e| format!("spawn livekit: {e}"))?;

    forward_output(&mut child);

    if let Some(pid) = child.id() {
        #[cfg(windows)]
        let image = path.to_string_lossy();
        #[cfg(not(windows))]
        let image = path.file_name().unwrap_or_default().to_string_lossy();
        let _ = fs::write(
            dir.join(pid_file_name_for(p.ws)),
            format!("{pid}\n{image}\n"),
        );
    }

    wait_for_ready(&mut child, p.ws, creds, Duration::from_secs(10))
        .await
        .map_err(|e| format!("livekit not ready: {e}"))?;

    Ok(LivekitSubprocess {
        child,
        pid_file: dir.join(pid_file_name_for(p.ws)),
        _ownership: ownership,
    })
}

fn forward_output(child: &mut Child) {
    fn forward<R>(reader: R)
    where
        R: tokio::io::AsyncRead + Unpin + Send + 'static,
    {
        use tokio::io::AsyncBufReadExt;
        tokio::spawn(async move {
            let mut lines = tokio::io::BufReader::new(reader).lines();
            while let Ok(Some(line)) = lines.next_line().await {
                tracing::info!("livekit: {line}");
            }
        });
    }

    if let Some(out) = child.stdout.take() {
        forward(out);
    }
    if let Some(err) = child.stderr.take() {
        forward(err);
    }
}

#[cfg(test)]
fn config_yaml(advertise: &Advertise, creds: &Credentials) -> String {
    config_yaml_for(advertise, ports(), creds)
}

fn config_yaml_for(advertise: &Advertise, p: LivekitPorts, creds: &Credentials) -> String {
    let addressing = match advertise {
        Advertise::Local => "  use_external_ip: false\n".to_string(),
        Advertise::Mapped(ip) => {
            format!("  use_external_ip: false\n  node_ip: {ip}\n  advertise_internal_ip: true\n")
        }
        // Validation sends a packet to itself through the public address, which
        // needs the hairpin a mapping-less NAT does not have.
        Advertise::Stun(server) => format!(
            "  use_external_ip: true\n  advertise_internal_ip: true\n  skip_external_ip_validation: true\n  stun_servers:\n    - {}\n",
            yaml_quote(server)
        ),
    };
    let (ws, tcp, udp) = (p.ws, p.tcp, p.udp);
    let (key, secret) = (yaml_quote(&creds.key), yaml_quote(&creds.secret));
    format!(
        "port: {ws}\n\
         bind_addresses:\n  - \"\"\n\
         rtc:\n  tcp_port: {tcp}\n  udp_port: {udp}\n{addressing}\
         keys:\n  {key}: {secret}\n\
         logging:\n  level: info\n",
    )
}

// Operator-supplied keys reach this YAML too, and a bare digit run would parse as a number.
fn yaml_quote(s: &str) -> String {
    format!("\"{}\"", s.replace('\\', "\\\\").replace('"', "\\\""))
}

async fn wait_for_ready(
    child: &mut Child,
    port: u16,
    creds: &Credentials,
    timeout: Duration,
) -> Result<(), String> {
    let deadline = tokio::time::Instant::now() + timeout;
    let client = livekit_api::services::room::RoomClient::with_api_key(
        &format!("http://127.0.0.1:{port}"),
        &creds.key,
        &creds.secret,
    );
    loop {
        if let Some(status) = child
            .try_wait()
            .map_err(|e| format!("livekit status: {e}"))?
        {
            return Err(format!(
                "livekit-server exited on startup ({status}); check the media ports \
                 and the server's startup log"
            ));
        }
        let holder = child
            .id()
            .map_or(listener::Holder::Other, |pid| listener::holder(port, pid));
        if tokio::time::Instant::now() >= deadline {
            return Err(match holder {
                listener::Holder::Other => format!(
                    "another process holds media port {port}; this host's credentials were not sent to it"
                ),
                _ => format!(
                    "port {port} did not accept this host's credentials after {timeout:?}; \
                     another instance may be using the media port"
                ),
            });
        }
        // Credentials go only to a port the child is shown to hold: an old SFU
        // still shutting down, or anyone else's listener, waits out the deadline.
        if holder == listener::Holder::Child && authenticated_ready(&client, deadline).await {
            if child
                .try_wait()
                .map_err(|e| format!("livekit status: {e}"))?
                .is_none()
            {
                return Ok(());
            }
            return Err("livekit-server exited during its readiness check".into());
        }
        tokio::time::sleep_until(
            deadline.min(tokio::time::Instant::now() + Duration::from_millis(150)),
        )
        .await;
    }
}

async fn authenticated_ready(
    client: &livekit_api::services::room::RoomClient,
    deadline: tokio::time::Instant,
) -> bool {
    let attempt_deadline = deadline.min(tokio::time::Instant::now() + Duration::from_millis(500));
    matches!(
        tokio::time::timeout_at(attempt_deadline, client.list_rooms(Vec::new())).await,
        Ok(Ok(_))
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    // The wildcard, as livekit binds: with SO_REUSEADDR (std sets it) macOS hands a
    // 127.0.0.1:0 bind a port another SFU already holds on every address.
    fn unused_ports() -> LivekitPorts {
        let ws = std::net::TcpListener::bind("0.0.0.0:0").unwrap();
        let tcp = std::net::TcpListener::bind("0.0.0.0:0").unwrap();
        let udp = std::net::UdpSocket::bind("0.0.0.0:0").unwrap();
        LivekitPorts {
            ws: ws.local_addr().unwrap().port(),
            tcp: tcp.local_addr().unwrap().port(),
            udp: udp.local_addr().unwrap().port(),
        }
    }

    #[tokio::test]
    #[ignore = "requires the bundled SFU and local sockets"]
    async fn two_owned_sfus_keep_distinct_credentials_and_survive_the_other_hosts_shutdown() {
        let root = scratch("concurrent-sfus");
        let first_dir = root.join("first");
        let second_dir = root.join("second");
        let _first_lease = HostLease::claim(&first_dir).unwrap();
        let _second_lease = HostLease::claim(&second_dir).unwrap();
        let first_creds = credentials(&first_dir).unwrap();
        let second_creds = credentials(&second_dir).unwrap();
        assert_ne!(first_creds, second_creds);
        let first_ports = unused_ports();
        let first =
            spawn_livekit_with_ports(Advertise::Local, &first_creds, &first_dir, first_ports)
                .await
                .unwrap();
        let second_ports = unused_ports();
        let mut second =
            spawn_livekit_with_ports(Advertise::Local, &second_creds, &second_dir, second_ports)
                .await
                .unwrap();
        assert!(
            spawn_livekit_with_ports(Advertise::Local, &first_creds, &first_dir, first_ports)
                .await
                .is_err()
        );
        assert!(
            wait_for_ready(
                &mut second.child,
                second_ports.ws,
                &first_creds,
                Duration::from_millis(300)
            )
            .await
            .is_err()
        );
        drop(first);
        assert!(
            wait_for_ready(
                &mut second.child,
                second_ports.ws,
                &second_creds,
                Duration::from_secs(2)
            )
            .await
            .is_ok()
        );

        let third_dir = root.join("third");
        let third_ports = unused_ports();
        let third_media = third_dir.join("livekit");
        private_dir(&third_media).unwrap();
        let second_path = bundled_binary_path(&second_dir.join("livekit"));
        let second_image = if cfg!(windows) {
            second_path
                .canonicalize()
                .unwrap()
                .to_string_lossy()
                .into_owned()
        } else {
            second_path
                .file_name()
                .unwrap()
                .to_string_lossy()
                .into_owned()
        };
        fs::write(
            third_media.join(pid_file_name_for(third_ports.ws)),
            format!("{}\n{second_image}\n", second.child.id().unwrap()),
        )
        .unwrap();
        let third_creds = credentials(&third_dir).unwrap();
        let refused =
            spawn_livekit_with_ports(Advertise::Local, &third_creds, &third_dir, third_ports)
                .await
                .err()
                .unwrap();
        assert!(
            refused.contains("ownership cannot be verified"),
            "{refused}"
        );
        assert!(
            wait_for_ready(
                &mut second.child,
                second_ports.ws,
                &second_creds,
                Duration::from_secs(2)
            )
            .await
            .is_ok()
        );
    }

    #[tokio::test]
    async fn an_open_media_port_is_not_authenticated_readiness() {
        use tokio::io::{AsyncReadExt, AsyncWriteExt};
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let url = format!("http://{}", listener.local_addr().unwrap());
        let server = tokio::spawn(async move {
            let (mut socket, _) = listener.accept().await.unwrap();
            let mut request = [0; 4096];
            assert!(socket.read(&mut request).await.unwrap() > 0);
            socket
                .write_all(
                    b"HTTP/1.1 401 Unauthorized\r\nContent-Length: 0\r\nConnection: close\r\n\r\n",
                )
                .await
                .unwrap();
        });
        let creds = Credentials::generate();
        let client =
            livekit_api::services::room::RoomClient::with_api_key(&url, &creds.key, &creds.secret);
        assert!(
            !authenticated_ready(
                &client,
                tokio::time::Instant::now() + Duration::from_secs(1)
            )
            .await
        );
        server.await.unwrap();
    }

    #[tokio::test]
    async fn a_silent_media_port_cannot_stall_the_startup_deadline() {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let url = format!("http://{}", listener.local_addr().unwrap());
        let creds = Credentials::generate();
        let client =
            livekit_api::services::room::RoomClient::with_api_key(&url, &creds.key, &creds.secret);
        let check = authenticated_ready(
            &client,
            tokio::time::Instant::now() + Duration::from_millis(50),
        );
        assert!(
            !tokio::time::timeout(Duration::from_secs(1), check)
                .await
                .unwrap()
        );
    }

    #[tokio::test]
    #[ignore = "starts the real bundled SFU on isolated ports; requires process access"]
    async fn real_sfu_readiness_requires_the_configured_credentials() {
        let dir = scratch("authenticated-sfu");
        private_dir(&dir).unwrap();
        let path = ensure_binary(
            &dir,
            &format!("livekit-server-test{LIVEKIT_BIN_EXT}"),
            LIVEKIT_BIN,
            LIVEKIT_SHA256,
            LIVEKIT_SIZE.trim().parse().unwrap(),
        )
        .unwrap();
        let ws = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let tcp = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let udp = std::net::UdpSocket::bind("127.0.0.1:0").unwrap();
        let p = LivekitPorts {
            ws: ws.local_addr().unwrap().port(),
            tcp: tcp.local_addr().unwrap().port(),
            udp: udp.local_addr().unwrap().port(),
        };
        let creds = Credentials::generate();
        let config = dir.join("test.yaml");
        write_private(&config, config_yaml_for(&Advertise::Local, p, &creds)).unwrap();
        drop((ws, tcp, udp));
        let mut command = media_command(&path);
        command
            .arg("--config")
            .arg(config)
            .kill_on_drop(true)
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null());
        let mut child = command.spawn().unwrap();
        let ready = wait_for_ready(&mut child, p.ws, &creds, Duration::from_secs(10)).await;
        assert!(ready.is_ok(), "{ready:?}");
        // Go wildcard listeners bind IPv4 only on Darwin without dual-stack socket support.
        if !cfg!(target_os = "macos") && std::net::TcpListener::bind("[::1]:0").is_ok() {
            tokio::net::TcpStream::connect((std::net::Ipv6Addr::LOCALHOST, p.ws))
                .await
                .expect("the ready SFU must accept IPv6 signaling as well as IPv4");
        }
        let wrong = wait_for_ready(
            &mut child,
            p.ws,
            &Credentials::generate(),
            Duration::from_millis(300),
        )
        .await;
        let blocked_ws = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let blocked_tcp = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let blocked_ports = LivekitPorts {
            ws: blocked_ws.local_addr().unwrap().port(),
            tcp: blocked_tcp.local_addr().unwrap().port(),
            udp: p.udp,
        };
        let blocked_config = dir.join("blocked.yaml");
        write_private(
            &blocked_config,
            config_yaml_for(&Advertise::Local, blocked_ports, &creds),
        )
        .unwrap();
        drop((blocked_ws, blocked_tcp));
        let mut blocked_command = media_command(&path);
        blocked_command
            .arg("--config")
            .arg(blocked_config)
            .kill_on_drop(true)
            .stdout(std::process::Stdio::piped())
            .stderr(std::process::Stdio::piped());
        let mut blocked_child = blocked_command.spawn().unwrap();
        let blocked = wait_for_ready(
            &mut blocked_child,
            blocked_ports.ws,
            &creds,
            Duration::from_secs(5),
        )
        .await;
        if blocked_child.try_wait().unwrap().is_none() {
            blocked_child.kill().await.unwrap();
        }
        let mut blocked_log = String::new();
        if let Some(mut stderr) = blocked_child.stderr.take() {
            use tokio::io::AsyncReadExt;
            stderr.read_to_string(&mut blocked_log).await.unwrap();
        }
        if let Some(mut stdout) = blocked_child.stdout.take() {
            use tokio::io::AsyncReadExt;
            stdout.read_to_string(&mut blocked_log).await.unwrap();
        }
        child.kill().await.unwrap();
        remove_scratch(&dir);
        assert!(
            wrong.is_err(),
            "another profile's credentials must not pass readiness"
        );
        assert!(
            blocked.is_err(),
            "a UDP bind failure must never pass readiness"
        );
        assert!(
            blocked_log.contains("bind"),
            "expected an actual UDP bind failure"
        );
    }

    #[cfg(windows)]
    #[tokio::test]
    #[ignore = "starts the bundled SFU and queries Windows child processes through CIM"]
    async fn windows_sfu_needs_no_console_for_startup_logs_or_shutdown() {
        use tokio::io::AsyncReadExt;

        let dir = scratch("console-free-sfu");
        private_dir(&dir).unwrap();
        let path = ensure_binary(
            &dir,
            "Gromi-media-test.exe",
            LIVEKIT_BIN,
            LIVEKIT_SHA256,
            LIVEKIT_SIZE.trim().parse().unwrap(),
        )
        .unwrap();
        let p = unused_ports();
        let creds = Credentials::generate();
        let config = dir.join("test.yaml");
        write_private(&config, config_yaml_for(&Advertise::Local, p, &creds)).unwrap();
        let mut child = media_command(&path)
            .arg("--config")
            .arg(config)
            .spawn()
            .unwrap();
        let pid = child.id().unwrap();
        let mut stdout = child.stdout.take().unwrap();
        let mut stderr = child.stderr.take().unwrap();
        let output = tokio::spawn(async move {
            let mut bytes = Vec::new();
            stdout.read_to_end(&mut bytes).await.unwrap();
            bytes
        });
        let errors = tokio::spawn(async move {
            let mut bytes = Vec::new();
            stderr.read_to_end(&mut bytes).await.unwrap();
            bytes
        });
        let ready = wait_for_ready(&mut child, p.ws, &creds, Duration::from_secs(10)).await;
        let consoles = tokio::task::spawn_blocking(move || {
            use std::os::windows::process::CommandExt;
            std::process::Command::new("powershell.exe")
                .args([
                    "-NoProfile",
                    "-NonInteractive",
                    "-Command",
                    &format!(
                        "$ErrorActionPreference='Stop'; @(Get-CimInstance Win32_Process \
                         -Filter 'ParentProcessId = {pid}' | \
                         Where-Object Name -eq 'conhost.exe').Count"
                    ),
                ])
                .creation_flags(CREATE_NO_WINDOW)
                .output()
                .unwrap()
        })
        .await
        .unwrap();
        child.kill().await.unwrap();
        let logs = tokio::time::timeout(Duration::from_secs(5), async {
            let mut logs = output.await.unwrap();
            logs.extend(errors.await.unwrap());
            String::from_utf8_lossy(&logs).into_owned()
        })
        .await
        .unwrap();
        assert!(child.try_wait().unwrap().is_some());
        remove_scratch(&dir);
        assert!(ready.is_ok(), "{ready:?}; {logs}");
        assert!(consoles.status.success(), "{consoles:?}");
        assert_eq!(String::from_utf8_lossy(&consoles.stdout).trim(), "0");
        assert!(logs.contains("starting LiveKit server"), "{logs}");
    }

    fn compress(bytes: &[u8]) -> Vec<u8> {
        use std::io::Write;
        let mut encoder = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::default());
        encoder.write_all(bytes).unwrap();
        encoder.finish().unwrap()
    }

    #[test]
    fn corrupt_compressed_payloads_never_replace_or_leave_a_partial_executable() {
        let dir = scratch("corrupt-bundle");
        private_dir(&dir).unwrap();
        let payload = b"original executable";
        let compressed = compress(payload);
        let digest: [u8; 32] = Sha256::digest(payload).into();
        let name = "livekit-server-test";
        let old = b"previous binary";
        let size = payload.len() as u64;
        let mut damaged = compressed.clone();
        let last = damaged.len() - 1;
        damaged[last] ^= 1;
        for (bytes, hash, expected_size) in [
            (&damaged[..], digest, size),
            (&compressed[..compressed.len() / 2], digest, size),
            (&compressed[..], [0; 32], size),
            (&compressed[..], digest, size - 1),
            (&compressed[..], digest, size + 1),
        ] {
            fs::write(dir.join(name), old).unwrap();
            assert!(ensure_binary(&dir, name, bytes, &hash, expected_size).is_err());
            assert_eq!(fs::read(dir.join(name)).unwrap(), old);
            assert!(!dir.join(format!("{name}.tmp")).exists());
        }
        let path = ensure_binary(&dir, name, &compressed, &digest, size).unwrap();
        // A valid cached binary needs no decompression on subsequent launches.
        assert_eq!(
            ensure_binary(&dir, name, b"invalid gzip", &digest, size).unwrap(),
            path
        );
        assert_eq!(fs::read(path).unwrap(), payload);
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn embedded_bundle_extracts_verified_original_bytes() {
        if LIVEKIT_BIN.is_empty() {
            return;
        }
        let dir = scratch("real-bundle");
        private_dir(&dir).unwrap();
        let size = LIVEKIT_SIZE.trim().parse().unwrap();
        let path = ensure_binary(
            &dir,
            "livekit-server-test",
            LIVEKIT_BIN,
            LIVEKIT_SHA256,
            size,
        )
        .unwrap();
        assert_eq!(fs::metadata(&path).unwrap().len(), size);
        assert_eq!(file_digest(&path).unwrap(), *LIVEKIT_SHA256);
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    #[ignore = "executes the real bundled server; requires a full bundle and process access"]
    fn extracted_bundle_executes_the_real_server() {
        assert!(!LIVEKIT_BIN.is_empty());
        let dir = scratch("run-bundle");
        private_dir(&dir).unwrap();
        let name = format!("{LIVEKIT_BIN_STEM}-test{LIVEKIT_BIN_EXT}");
        let path = ensure_binary(
            &dir,
            &name,
            LIVEKIT_BIN,
            LIVEKIT_SHA256,
            LIVEKIT_SIZE.trim().parse().unwrap(),
        )
        .unwrap();
        let result = std::process::Command::new(path)
            .arg("--version")
            .output()
            .unwrap();
        remove_scratch(&dir);
        assert!(result.status.success(), "{result:?}");
        assert!(
            String::from_utf8_lossy(&result.stdout).contains("livekit"),
            "{result:?}"
        );
    }

    /// Windows keeps a just-exited executable open for a moment (Defender scans a fresh
    /// image), so cleanup retries, then leaves the folder rather than failing the test.
    fn remove_scratch(dir: &Path) {
        for _ in 0..50 {
            match fs::remove_dir_all(dir) {
                Ok(()) => return,
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => return,
                Err(_) => std::thread::sleep(Duration::from_millis(100)),
            }
        }
        eprintln!("could not remove {}", dir.display());
    }

    fn scratch(tag: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("gromi-{tag}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        dir
    }

    #[test]
    fn the_port_override_moves_the_block_or_is_ignored() {
        let d = LivekitPorts {
            ws: DEFAULT_LIVEKIT_PORT,
            tcp: DEFAULT_LIVEKIT_TCP_PORT,
            udp: DEFAULT_LIVEKIT_UDP_PORT,
        };
        assert_eq!(ports_from(None), d, "unset is the default");
        assert_eq!(ports_from(Some("  ")), d, "blank is the default");
        assert_eq!(ports_from(Some("hello")), d, "unparseable is the default");
        assert_eq!(ports_from(Some("0")), d, "zero is not a port");
        assert_eq!(ports_from(Some("65534")), d, "too close to the top");

        let moved = ports_from(Some("7890"));
        assert_eq!(moved.ws, 7890);
        assert_eq!(moved.tcp, 7891, "the block stays adjacent");
        assert_eq!(moved.udp, 7892);
        let creds = Credentials::generate();
        assert!(
            config_yaml_for(&Advertise::Local, moved, &creds).contains("port: 7890"),
            "the config the SFU reads has to agree with what we advertise"
        );
        assert!(config_yaml_for(&Advertise::Local, moved, &creds).contains("udp_port: 7892"));
    }

    #[test]
    fn a_host_without_a_port_map_advertises_the_address_stun_reports_unverified() {
        let creds = Credentials {
            key: "k".into(),
            secret: "s".into(),
        };
        let yaml = config_yaml_for(
            &Advertise::Stun("relay.example:7702".into()),
            ports(),
            &creds,
        );
        assert!(yaml.contains("use_external_ip: true"));
        assert!(yaml.contains("skip_external_ip_validation: true"));
        assert!(yaml.contains("stun_servers:\n    - \"relay.example:7702\""));
        assert!(!yaml.contains("node_ip"));

        let mapped = config_yaml_for(
            &Advertise::Mapped("203.0.113.9".parse().unwrap()),
            ports(),
            &creds,
        );
        assert!(mapped.contains("use_external_ip: false"));
        assert!(mapped.contains("node_ip: 203.0.113.9"));
    }

    #[test]
    fn media_rides_a_single_udp_port() {
        let yaml = config_yaml(&Advertise::Local, &Credentials::generate());
        assert!(
            yaml.contains(&format!("udp_port: {DEFAULT_LIVEKIT_UDP_PORT}")),
            "{yaml}"
        );
        assert!(!yaml.contains("port_range"), "{yaml}");
    }

    #[test]
    fn node_ip_appears_only_when_advertising() {
        let creds = Credentials::generate();
        assert!(!config_yaml(&Advertise::Local, &creds).contains("node_ip"));

        let yaml = config_yaml(&Advertise::Mapped("203.0.113.5".parse().unwrap()), &creds);
        assert!(yaml.contains("node_ip: 203.0.113.5"), "{yaml}");
        assert!(yaml.contains("use_external_ip: false"), "{yaml}");
    }

    #[test]
    fn the_sfu_is_keyed_with_what_we_generated_and_nothing_public() {
        let creds = Credentials::generate();
        let yaml = config_yaml(&Advertise::Local, &creds);
        assert!(
            yaml.contains(&format!(
                "keys:\n  \"{}\": \"{}\"\n",
                creds.key, creds.secret
            )),
            "{yaml}"
        );
        assert!(!yaml.contains("devkey"), "{yaml}");
        assert!(!yaml.contains("secret-must-be-at-least"), "{yaml}");

        let odd = Credentials {
            key: "k\"ey".into(),
            secret: "s\\ecret".into(),
        };
        assert!(
            config_yaml(&Advertise::Local, &odd).contains("\"k\\\"ey\": \"s\\\\ecret\""),
            "quotes and backslashes survive the trip through YAML"
        );
    }

    #[test]
    fn credentials_persist_per_dir_and_differ_across_dirs() {
        let base = scratch("keys");
        let (a, b) = (base.join("a"), base.join("b"));

        let first = credentials(&a).expect("first");
        assert!(
            first.key.starts_with("dxf") && first.key.len() == 11,
            "{}",
            first.key
        );
        assert_eq!(
            first.secret.len(),
            64,
            "LiveKit refuses secrets under 32 chars"
        );
        assert!(first.secret.chars().all(|c| c.is_ascii_hexdigit()));

        assert_eq!(
            credentials(&a).expect("second"),
            first,
            "a restart keeps the keys"
        );
        assert_ne!(credentials(&b).expect("other dir"), first);
        assert!(!a.join(format!("{KEYS_FILE}.tmp")).exists());

        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mode = fs::metadata(a.join(KEYS_FILE))
                .expect("meta")
                .permissions()
                .mode();
            assert_eq!(mode & 0o777, 0o600, "mode {mode:o}");
        }

        fs::write(a.join(KEYS_FILE), "only-a-key\n").expect("truncate");
        let regenerated = credentials(&a).expect("regenerate");
        assert_ne!(regenerated, first, "a half-written file is not trusted");
        assert_eq!(credentials(&a).expect("stable again"), regenerated);

        fs::write(a.join(KEYS_FILE), "\n\n").expect("blank");
        assert_ne!(credentials(&a).expect("blank lines"), regenerated);

        let _ = fs::remove_dir_all(&base);
    }

    #[test]
    fn a_planted_binary_under_the_right_name_is_replaced() {
        let dir = scratch("bintest").join("livekit");
        private_dir(&dir).expect("private dir");
        let name = "livekit-server-cafebabe";
        let payload = b"#!/bin/sh\nexit 0\n";
        let compressed = compress(payload);
        let digest: [u8; 32] = Sha256::digest(payload).into();

        fs::write(dir.join(name), b"not the bundle").expect("plant");
        let path =
            ensure_binary(&dir, name, &compressed, &digest, payload.len() as u64).expect("replace");
        assert_eq!(path, dir.join(name));
        assert_eq!(fs::read(&path).expect("read back"), payload);
        assert!(!dir.join(format!("{name}.tmp")).exists());

        #[cfg(unix)]
        {
            use std::os::unix::fs::{MetadataExt, PermissionsExt};
            let meta = fs::metadata(&path).expect("meta");
            assert_ne!(meta.permissions().mode() & 0o111, 0, "must be executable");
            let inode = meta.ino();
            ensure_binary(&dir, name, &compressed, &digest, payload.len() as u64).expect("reuse");
            assert_eq!(
                fs::metadata(&path).expect("meta").ino(),
                inode,
                "matching bytes are reused, not rewritten"
            );
            let dir_mode = fs::metadata(&dir).expect("dir meta").permissions().mode();
            assert_eq!(dir_mode & 0o777, 0o700, "dir mode {dir_mode:o}");
        }

        let _ = fs::remove_file(&path);
        let fresh =
            ensure_binary(&dir, name, &compressed, &digest, payload.len() as u64).expect("fresh");
        assert_eq!(fs::read(fresh).expect("read back"), payload);

        let _ = fs::remove_dir_all(dir.parent().expect("parent"));
    }

    #[cfg(unix)]
    #[test]
    fn an_existing_wide_open_dir_is_tightened() {
        use std::os::unix::fs::PermissionsExt;
        let dir = scratch("dirtest").join("livekit");
        fs::create_dir_all(&dir).expect("create");
        fs::set_permissions(&dir, fs::Permissions::from_mode(0o755)).expect("loosen");

        private_dir(&dir).expect("tighten");
        let mode = fs::metadata(&dir).expect("meta").permissions().mode();
        assert_eq!(mode & 0o777, 0o700, "mode {mode:o}");

        let _ = fs::remove_dir_all(dir.parent().expect("parent"));
    }

    #[test]
    fn a_pid_record_names_only_our_own_image() {
        let current_image = format!("{LIVEKIT_BIN_STEM}-deadbeef{LIVEKIT_BIN_EXT}");
        assert_eq!(
            parse_pid_record(&format!("42\n{current_image}\n")),
            Some((42, current_image.as_str()))
        );
        assert_eq!(
            parse_pid_record("42\nlivekit-server-deadbeef\n"),
            Some((42, "livekit-server-deadbeef"))
        );
        assert_eq!(
            parse_pid_record(" 7 \n  livekit-server-deadbeef.exe  \n"),
            Some((7, "livekit-server-deadbeef.exe"))
        );
        assert_eq!(parse_pid_record("42\nsshd\n"), None, "a foreign image");
        assert_eq!(
            parse_pid_record("42\nlivekit-server\n"),
            None,
            "an unversioned name could be an operator's own SFU"
        );
        assert_eq!(parse_pid_record("42\nlivekit-serverd\n"), None);
        assert_eq!(parse_pid_record("not-a-pid\nlivekit-server-x\n"), None);
        assert_eq!(parse_pid_record("42\n"), None);
    }

    #[test]
    fn renaming_the_helper_preserves_records_and_sweeps_both_names() {
        let dir = scratch("helper-rename");
        private_dir(&dir).unwrap();
        let keep = format!("{LIVEKIT_BIN_STEM}-current{LIVEKIT_BIN_EXT}");
        let old = format!("{LEGACY_BIN_STEM}-old{LIVEKIT_BIN_EXT}");
        let stale = format!("{LIVEKIT_BIN_STEM}-stale{LIVEKIT_BIN_EXT}");
        let record = pid_file_name();
        for name in [&keep, &old, &stale, &record, "unrelated.exe"] {
            fs::write(dir.join(name), b"fixture").unwrap();
        }
        sweep_stale(&dir, &keep);
        assert!(dir.join(keep).exists());
        assert!(!dir.join(old).exists());
        assert!(!dir.join(stale).exists());
        assert!(dir.join(record).exists());
        assert!(dir.join("unrelated.exe").exists());
        assert_eq!(
            pid_file_name(),
            format!("livekit-server-{}.pid", ports().ws)
        );
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn a_pid_matches_only_its_own_image() {
        let me = std::process::id();
        let exe = std::env::current_exe().expect("current exe");
        let image = exe
            .file_name()
            .expect("exe file name")
            .to_string_lossy()
            .into_owned();

        assert!(
            process_matches(me, &image),
            "this test binary ({image}, pid {me}) should match itself"
        );
        assert!(
            !process_matches(me, "livekit-server-0000000000000000"),
            "a live pid running something else must not match"
        );
        #[cfg(windows)]
        {
            assert!(process_matches(me, &exe.to_string_lossy()));
            assert!(!process_matches(
                me,
                &exe.with_file_name("foreign.exe").to_string_lossy()
            ));
        }
    }

    #[cfg(windows)]
    #[test]
    fn rtc_name_stays_short_and_paths_preserve_ownership() {
        let root = scratch("rtc-name");
        let first = root.join("first");
        let second = root.join("second");
        let path = bundled_binary_path(&first);
        private_dir(path.parent().unwrap()).unwrap();
        private_dir(&second).unwrap();
        fs::write(&path, b"test").unwrap();
        let image = path.canonicalize().unwrap().to_string_lossy().into_owned();
        assert_eq!(path.file_name().unwrap(), "Gromi-RTC.exe");
        assert_eq!(
            parse_pid_record(&format!("42\n{image}\n")),
            Some((42, image.as_str()))
        );
        assert!(image_belongs_to(&first, &image));
        assert!(!image_belongs_to(&second, &image));
        assert!(parse_pid_record("42\nGromi-media-deadbeef.exe\n").is_some());
        let old = first.join("rtc-0123456789abcdef");
        private_dir(&old).unwrap();
        fs::write(old.join("Gromi-RTC.exe"), b"old").unwrap();
        let unrelated = first.join("rtc-not-a-bundle");
        private_dir(&unrelated).unwrap();
        fs::write(unrelated.join("Gromi-RTC.exe"), b"unrelated").unwrap();
        sweep_stale(
            &first,
            path.parent()
                .unwrap()
                .file_name()
                .unwrap()
                .to_str()
                .unwrap(),
        );
        assert!(path.exists());
        assert!(!old.exists());
        assert!(unrelated.exists());
        fs::remove_dir_all(root).unwrap();
    }

    #[cfg(windows)]
    #[tokio::test]
    #[ignore = "starts the real bundled SFU and reclaims its verified process"]
    async fn rtc_orphan_is_reclaimed_by_its_full_path() {
        let dir = scratch("rtc-orphan");
        let ports = unused_ports();
        let creds = Credentials::generate();
        let sfu = spawn_livekit_with_ports(Advertise::Local, &creds, &dir, ports)
            .await
            .unwrap();
        assert_eq!(
            bundled_binary_path(&dir.join("livekit"))
                .file_name()
                .unwrap(),
            "Gromi-RTC.exe"
        );
        let access = crate::livekit::LocalSfu::new(true);
        let mut sfu = sfu.watch(access.clone());
        reclaim_orphan(&dir.join("livekit"), ports.ws).unwrap();
        tokio::time::timeout(Duration::from_secs(5), &mut sfu.task)
            .await
            .unwrap()
            .unwrap();
        assert!(!access.ours());
        drop(sfu);
        remove_scratch(&dir);
    }

    #[test]
    fn a_stale_record_is_dropped_rather_than_acted_on() {
        let dir = scratch("pidtest");
        fs::create_dir_all(&dir).expect("temp dir");
        let path = dir.join(pid_file_name());

        fs::write(
            &path,
            format!("{}\nlivekit-server-deadbeef\n", std::process::id()),
        )
        .expect("write pid file");
        reclaim_orphan(&dir, ports().ws).unwrap();
        assert!(!path.exists(), "a consumed record must not survive");

        fs::write(&path, "not-a-pid\n").expect("write pid file");
        reclaim_orphan(&dir, ports().ws).unwrap();
        assert!(!path.exists());

        let _ = fs::remove_dir_all(&dir);
    }
}
