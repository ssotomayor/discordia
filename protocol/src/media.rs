//! A stored blob's name, as rows and frames carry it (trap 3). The server checks
//! names with this before it opens a file; the client before it asks for one.

pub const SENTINEL: &str = "media:";

pub const STORED_EXTENSIONS: [&str; 10] = [
    "png", "jpg", "gif", "webp", "avif", "mp3", "ogg", "wav", "bin", "dxa",
];

/// Exactly the names the store writes. Any other spelling of one — capitals
/// above all — opens the same file on a case-insensitive volume while slipping
/// past every check that compares names.
pub fn sanitize(name: &str) -> Option<String> {
    let (hash, ext) = name.split_once('.')?;
    let lower_hex = |c: char| c.is_ascii_digit() || ('a'..='f').contains(&c);
    (hash.len() == 64 && hash.chars().all(lower_hex) && STORED_EXTENSIONS.contains(&ext))
        .then(|| name.to_string())
}

/// Emoji rows hold the bare name and everything else the `media:` form.
pub fn is_address(stored: &str) -> bool {
    sanitize(stored.strip_prefix(SENTINEL).unwrap_or(stored)).is_some()
}

pub fn is_image_address(raw: &str) -> bool {
    raw.strip_prefix(SENTINEL)
        .and_then(sanitize)
        .is_some_and(|name| {
            name.rsplit_once('.')
                .is_some_and(|(_, ext)| matches!(ext, "png" | "jpg" | "gif" | "webp" | "avif"))
        })
}
