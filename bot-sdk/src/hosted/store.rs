use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::protocol::Id;

/// What an app remembers between runs: the hosts it serves, the ones that
/// refused it lately, and the notices it already acted on.
#[derive(Debug, Default, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub(super) struct Saved {
    #[serde(default)]
    pub servers: Vec<SavedServer>,
    /// Origin → unix second the refusal ends.
    #[serde(default)]
    pub refusals: Vec<(String, i64)>,
    #[serde(default)]
    pub seen: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub(super) struct SavedServer {
    pub address: String,
    pub sender: String,
    pub guild_id: Id,
    pub added_at: i64,
    #[serde(default)]
    pub last_connected: Option<i64>,
}

pub(super) fn load(path: &Path) -> Result<Saved, String> {
    match std::fs::read(path) {
        Ok(bytes) => serde_json::from_slice(&bytes)
            .map_err(|e| format!("{} is not an app state file: {e}", path.display())),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Saved::default()),
        Err(e) => Err(format!("{}: {e}", path.display())),
    }
}

/// Written beside and renamed over, so a crash leaves the old file or the new.
pub(super) fn save(path: &Path, saved: &Saved) -> Result<(), String> {
    if let Some(dir) = path.parent().filter(|d| !d.as_os_str().is_empty()) {
        std::fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    }
    let tmp = path.with_extension("tmp");
    let json = serde_json::to_vec_pretty(saved).map_err(|e| e.to_string())?;
    std::fs::write(&tmp, json).map_err(|e| format!("{}: {e}", tmp.display()))?;
    std::fs::rename(&tmp, path).map_err(|e| format!("{}: {e}", path.display()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_missing_file_is_a_fresh_start_and_a_saved_one_reads_back() {
        let dir =
            std::env::temp_dir().join(format!("discordia-hosted-store-{}", std::process::id()));
        let path = dir.join("nested").join("state.json");
        assert_eq!(load(&path).unwrap(), Saved::default());
        let saved = Saved {
            servers: vec![SavedServer {
                address: "wss://chat.example.org".into(),
                sender: "a".repeat(64),
                guild_id: Id::nil(),
                added_at: 5,
                last_connected: Some(6),
            }],
            refusals: vec![("x:443".into(), 9)],
            seen: vec!["id".into()],
        };
        save(&path, &saved).unwrap();
        assert_eq!(load(&path).unwrap(), saved);
        std::fs::write(&path, b"not json").unwrap();
        assert!(load(&path).is_err());
        let _ = std::fs::remove_dir_all(dir);
    }
}
