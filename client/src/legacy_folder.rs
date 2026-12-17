//! The config folder under the app's earlier names. It holds the keys, so it
//! moves to `gromi` rather than leaving a new account behind it.

use std::path::{Path, PathBuf};

pub const FOLDER: &str = "gromi";
/// Newest first: when both exist, the newer one is what was in use.
pub const LEGACY_FOLDERS: [&str; 2] = ["discordia", "dioxusfun"];
pub use crate::protocol::legacy::MOVED_NOTE;
use crate::protocol::legacy::Moved;

#[derive(Debug, PartialEq, Eq)]
pub enum Outcome {
    /// `gromi` exists; any older folder is left alone.
    Current,
    /// Nothing under any name: a first run.
    Fresh,
    Renamed {
        from: PathBuf,
    },
    Copied {
        from: PathBuf,
    },
    /// The copy did not check out. Nothing was switched, and the old folder
    /// stays in use until a later launch manages it.
    Failed {
        from: PathBuf,
        error: String,
    },
}

impl Outcome {
    pub fn describe(&self, to: &Path) -> Option<String> {
        match self {
            Outcome::Current | Outcome::Fresh => None,
            Outcome::Renamed { from } => Some(format!(
                "moved the config folder {} to {}",
                from.display(),
                to.display()
            )),
            Outcome::Copied { from } => Some(format!(
                "copied the config folder {} to {}; the old one stays, with {MOVED_NOTE}",
                from.display(),
                to.display()
            )),
            Outcome::Failed { from, error } => Some(format!(
                "could not move the config folder {} to {}, so it stays in use: {error}",
                from.display(),
                to.display()
            )),
        }
    }
}

/// The folder in use under `base`: `gromi`, unless only an old one exists,
/// which is the case after a move that failed.
pub fn resolve(base: &Path) -> PathBuf {
    let new = base.join(FOLDER);
    if new.exists() {
        return new;
    }
    LEGACY_FOLDERS
        .iter()
        .map(|name| base.join(name))
        .find(|old| old.is_dir() && !old.join(MOVED_NOTE).exists())
        .unwrap_or(new)
}

pub fn migrate(base: &Path) -> Outcome {
    migrate_with(base, |from, to| std::fs::rename(from, to))
}

fn migrate_with(base: &Path, rename: impl Fn(&Path, &Path) -> std::io::Result<()>) -> Outcome {
    let new = base.join(FOLDER);
    if new.exists() {
        return Outcome::Current;
    }
    let Some(old) = LEGACY_FOLDERS
        .iter()
        .map(|name| base.join(name))
        .find(|old| old.is_dir())
    else {
        return Outcome::Fresh;
    };
    match crate::protocol::legacy::move_folder_with(&old, &new, rename) {
        Moved::Renamed => {
            repoint_identities(&old, &new);
            Outcome::Renamed { from: old }
        }
        Moved::Copied => {
            repoint_identities(&old, &new);
            Outcome::Copied { from: old }
        }
        Moved::Failed(error) => Outcome::Failed { from: old, error },
    }
}

/// A custom identities folder inside the old config folder moved with it.
fn repoint_identities(old: &Path, new: &Path) {
    let pointer = new.join(crate::identity::IDENTITIES_DIR_POINTER);
    let Ok(raw) = std::fs::read_to_string(&pointer) else {
        return;
    };
    let Ok(rest) = Path::new(raw.trim()).strip_prefix(old) else {
        return;
    };
    let moved = new.join(rest);
    if let Err(error) = crate::identity::write_private(&pointer, &moved.display().to_string()) {
        tracing::warn!(%error, "could not repoint the identities folder to {}", moved.display());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn base() -> tempfile::TempDir {
        tempfile::tempdir().unwrap()
    }

    fn seed(dir: &Path) {
        std::fs::create_dir_all(dir.join("identities")).unwrap();
        std::fs::write(dir.join("identity.json"), "{\"active\":\"abc\"}").unwrap();
        std::fs::write(dir.join("identities/abc.json"), "ncryptsec1xyz").unwrap();
        std::fs::write(dir.join("vault.backend"), "file").unwrap();
    }

    fn assert_seeded(dir: &Path) {
        assert_eq!(
            std::fs::read_to_string(dir.join("identities/abc.json")).unwrap(),
            "ncryptsec1xyz"
        );
        assert_eq!(
            std::fs::read_to_string(dir.join("vault.backend")).unwrap(),
            "file"
        );
    }

    #[test]
    fn only_an_old_folder_is_renamed_to_gromi() {
        let base = base();
        seed(&base.path().join("discordia"));
        let outcome = migrate(base.path());
        assert_eq!(
            outcome,
            Outcome::Renamed {
                from: base.path().join("discordia")
            }
        );
        assert_seeded(&base.path().join("gromi"));
        assert!(!base.path().join("discordia").exists());
        assert_eq!(resolve(base.path()), base.path().join("gromi"));
    }

    #[test]
    fn the_oldest_name_still_moves() {
        let base = base();
        seed(&base.path().join("dioxusfun"));
        migrate(base.path());
        assert_seeded(&base.path().join("gromi"));
    }

    #[test]
    fn discordia_wins_over_an_older_dioxusfun() {
        let base = base();
        seed(&base.path().join("discordia"));
        std::fs::create_dir_all(base.path().join("dioxusfun")).unwrap();
        migrate(base.path());
        assert_seeded(&base.path().join("gromi"));
        assert!(base.path().join("dioxusfun").exists());
    }

    #[test]
    fn a_failed_rename_copies_verifies_and_leaves_a_note() {
        let base = base();
        let old = base.path().join("discordia");
        seed(&old);
        let outcome = migrate_with(base.path(), |_, _| Err(std::io::Error::other("locked")));
        assert_eq!(outcome, Outcome::Copied { from: old.clone() });
        assert_seeded(&base.path().join("gromi"));
        assert_seeded(&old);
        assert!(old.join(MOVED_NOTE).exists());
        assert!(!base.path().join("gromi").join(MOVED_NOTE).exists());
        assert_eq!(resolve(base.path()), base.path().join("gromi"));
        let staging = std::fs::read_dir(base.path())
            .unwrap()
            .filter_map(Result::ok)
            .any(|e| e.file_name().to_string_lossy().contains(".partial-"));
        assert!(!staging);
    }

    #[test]
    fn an_existing_gromi_is_used_and_the_old_folder_left_alone() {
        let base = base();
        seed(&base.path().join("discordia"));
        std::fs::create_dir_all(base.path().join("gromi")).unwrap();
        assert_eq!(migrate(base.path()), Outcome::Current);
        assert_seeded(&base.path().join("discordia"));
        assert!(!base.path().join("discordia").join(MOVED_NOTE).exists());
        assert_eq!(resolve(base.path()), base.path().join("gromi"));
    }

    #[test]
    fn neither_folder_does_nothing() {
        let base = base();
        assert_eq!(migrate(base.path()), Outcome::Fresh);
        assert!(!base.path().join("gromi").exists());
        assert_eq!(resolve(base.path()), base.path().join("gromi"));
    }

    #[test]
    fn a_second_run_changes_nothing() {
        let base = base();
        seed(&base.path().join("discordia"));
        migrate_with(base.path(), |_, _| Err(std::io::Error::other("locked")));
        let before =
            std::fs::read_to_string(base.path().join("discordia").join(MOVED_NOTE)).unwrap();
        assert_eq!(migrate(base.path()), Outcome::Current);
        assert_eq!(migrate(base.path()), Outcome::Current);
        assert_seeded(&base.path().join("gromi"));
        assert_seeded(&base.path().join("discordia"));
        assert_eq!(
            std::fs::read_to_string(base.path().join("discordia").join(MOVED_NOTE)).unwrap(),
            before
        );
    }

    #[cfg(unix)]
    #[test]
    fn a_copy_that_fails_switches_nothing() {
        use std::os::unix::fs::PermissionsExt;
        let base = base();
        let old = base.path().join("discordia");
        seed(&old);
        let locked = old.join("identities/abc.json");
        std::fs::set_permissions(&locked, std::fs::Permissions::from_mode(0o000)).unwrap();
        if std::fs::read(&locked).is_ok() {
            return; // root reads it anyway
        }
        let outcome = migrate_with(base.path(), |_, _| Err(std::io::Error::other("locked")));
        std::fs::set_permissions(&locked, std::fs::Permissions::from_mode(0o600)).unwrap();
        assert!(matches!(outcome, Outcome::Failed { .. }), "{outcome:?}");
        assert!(!base.path().join("gromi").exists());
        assert!(!old.join(MOVED_NOTE).exists());
        assert_eq!(resolve(base.path()), old);
        assert_seeded(&old);
    }

    #[test]
    fn a_failed_move_keeps_the_old_folder_in_use() {
        let base = base();
        let old = base.path().join("discordia");
        seed(&old);
        assert_eq!(resolve(base.path()), old);
    }

    #[test]
    fn a_custom_identities_folder_inside_the_old_one_is_repointed() {
        let base = base();
        let old = base.path().join("discordia");
        seed(&old);
        std::fs::create_dir_all(old.join("elsewhere")).unwrap();
        std::fs::write(
            old.join(crate::identity::IDENTITIES_DIR_POINTER),
            old.join("elsewhere").display().to_string(),
        )
        .unwrap();
        migrate(base.path());
        let new = base.path().join("gromi");
        assert_eq!(
            std::fs::read_to_string(new.join(crate::identity::IDENTITIES_DIR_POINTER)).unwrap(),
            new.join("elsewhere").display().to_string()
        );
    }
}
