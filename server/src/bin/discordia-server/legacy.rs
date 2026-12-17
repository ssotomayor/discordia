//! A server installed as Discordia: its config and default data folder move to
//! the Gromi names on first start. A move that fails leaves the old ones in use.

use std::path::{Path, PathBuf};

use discordia_server::protocol::legacy::{Moved, move_folder};

pub const LEGACY_SYSTEM_CONFIG: &str = "/etc/discordia/discordia.toml";
pub const LEGACY_DATA_DIR: &str = "./discordia-data";

/// The config file to read when none was named: `new`, copied first from
/// `old` if only that exists. When the copy fails, `old` is read in place.
pub fn system_config(new: &Path, old: &Path) -> Option<PathBuf> {
    if new.exists() {
        return Some(new.to_path_buf());
    }
    if !old.exists() {
        return None;
    }
    match copy_file(old, new) {
        Ok(()) => {
            tracing::info!(from = %old.display(), to = %new.display(), "copied the Discordia config");
            Some(new.to_path_buf())
        }
        Err(error) => {
            tracing::warn!(%error, from = %old.display(), "could not copy the Discordia config; reading it in place");
            Some(old.to_path_buf())
        }
    }
}

fn copy_file(old: &Path, new: &Path) -> Result<(), String> {
    if let Some(parent) = new.parent() {
        std::fs::create_dir_all(parent).map_err(|e| format!("{}: {e}", parent.display()))?;
    }
    let staging = new.with_extension("toml.partial");
    std::fs::copy(old, &staging).map_err(|e| format!("{}: {e}", staging.display()))?;
    let same = std::fs::read(old).ok() == std::fs::read(&staging).ok();
    if !same {
        let _ = std::fs::remove_file(&staging);
        return Err("the copy read back different bytes".into());
    }
    std::fs::rename(&staging, new).map_err(|e| format!("{}: {e}", new.display()))
}

/// The default data folder, `new`, moved from `old` when only that exists.
pub fn default_data_dir(new: &Path, old: &Path) -> PathBuf {
    if new.exists() || !old.is_dir() {
        return new.to_path_buf();
    }
    match move_folder(old, new) {
        Moved::Renamed | Moved::Copied => {
            tracing::info!(from = %old.display(), to = %new.display(), "moved the Discordia data folder");
            new.to_path_buf()
        }
        Moved::Failed(error) => {
            tracing::warn!(%error, from = %old.display(), "could not move the Discordia data folder; using it in place");
            old.to_path_buf()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_discordia_config_is_copied_once_and_left_in_place() {
        let dir = tempfile::tempdir().unwrap();
        let (old, new) = (
            dir.path().join("discordia/discordia.toml"),
            dir.path().join("gromi/gromi.toml"),
        );
        std::fs::create_dir_all(old.parent().unwrap()).unwrap();
        std::fs::write(&old, "[server]\nquic_port = 9001\n").unwrap();
        assert_eq!(system_config(&new, &old), Some(new.clone()));
        assert_eq!(std::fs::read(&new).unwrap(), std::fs::read(&old).unwrap());
        std::fs::write(&new, "[server]\nquic_port = 9002\n").unwrap();
        assert_eq!(
            system_config(&new, &old),
            Some(new.clone()),
            "a second start keeps gromi's"
        );
        assert_eq!(
            std::fs::read_to_string(&new).unwrap(),
            "[server]\nquic_port = 9002\n"
        );
        assert!(old.exists());
    }

    #[test]
    fn no_config_under_either_name_is_none() {
        let dir = tempfile::tempdir().unwrap();
        assert_eq!(
            system_config(&dir.path().join("a.toml"), &dir.path().join("b.toml")),
            None
        );
    }

    #[test]
    fn the_default_data_folder_moves_and_a_second_start_changes_nothing() {
        let dir = tempfile::tempdir().unwrap();
        let (old, new) = (
            dir.path().join("discordia-data"),
            dir.path().join("gromi-data"),
        );
        std::fs::create_dir_all(&old).unwrap();
        std::fs::write(old.join("quic-secret"), "secret").unwrap();
        assert_eq!(default_data_dir(&new, &old), new);
        assert_eq!(
            std::fs::read_to_string(new.join("quic-secret")).unwrap(),
            "secret"
        );
        assert_eq!(default_data_dir(&new, &old), new);
        assert_eq!(
            std::fs::read_to_string(new.join("quic-secret")).unwrap(),
            "secret"
        );
    }

    #[test]
    fn an_existing_gromi_data_folder_is_used_and_the_old_one_left_alone() {
        let dir = tempfile::tempdir().unwrap();
        let (old, new) = (
            dir.path().join("discordia-data"),
            dir.path().join("gromi-data"),
        );
        std::fs::create_dir_all(&old).unwrap();
        std::fs::create_dir_all(&new).unwrap();
        assert_eq!(default_data_dir(&new, &old), new);
        assert!(old.exists());
    }
}
