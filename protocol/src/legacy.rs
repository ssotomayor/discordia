//! What the app wrote under its old name, Discordia. Local things move to the
//! new name once; synced things (relays, backups, links) are written new and
//! read under both names, because copies made before the rename never change.

use std::ffi::OsString;
use std::path::Path;

pub const ENV_PREFIX: &str = "GROMI_";
pub const LEGACY_ENV_PREFIX: &str = "DISCORDIA_";

fn legacy_name(name: &str) -> Option<String> {
    name.strip_prefix(ENV_PREFIX)
        .map(|rest| format!("{LEGACY_ENV_PREFIX}{rest}"))
}

/// `GROMI_X`, else `DISCORDIA_X`. Takes the new name.
pub fn var_os(name: &str) -> Option<OsString> {
    std::env::var_os(name).or_else(|| legacy_name(name).and_then(std::env::var_os))
}

/// `GROMI_X`, else `DISCORDIA_X`, as UTF-8. Takes the new name.
pub fn var(name: &str) -> Result<String, std::env::VarError> {
    match std::env::var(name) {
        Err(std::env::VarError::NotPresent) => match legacy_name(name) {
            Some(old) => std::env::var(old),
            None => Err(std::env::VarError::NotPresent),
        },
        found => found,
    }
}

/// The `GROMI_*` names a `DISCORDIA_*` variable should fill in: those not
/// already set. Pure, so it can be tested without touching the process.
pub fn adoptions(
    vars: impl IntoIterator<Item = (OsString, OsString)>,
    is_set: impl Fn(&str) -> bool,
) -> Vec<(String, OsString)> {
    let mut out = Vec::new();
    for (key, value) in vars {
        let Some(key) = key.to_str() else { continue };
        let Some(rest) = key.strip_prefix(LEGACY_ENV_PREFIX) else {
            continue;
        };
        let new = format!("{ENV_PREFIX}{rest}");
        if !rest.is_empty() && !is_set(&new) {
            out.push((new, value));
        }
    }
    out
}

/// Copies every `DISCORDIA_*` variable to its `GROMI_*` name when that is
/// unset, for readers that cannot take a fallback (clap's `env =`). Returns
/// the names it filled in.
///
/// # Safety
/// Writes the process environment: call it first in `main`, before any thread
/// starts, as for [`std::env::set_var`].
pub unsafe fn adopt_legacy_env() -> Vec<String> {
    // An empty value is unset here: compose passes `GROMI_X: ${GROMI_X:-}` through.
    let found = adoptions(std::env::vars_os(), |name| {
        std::env::var_os(name).is_some_and(|v| !v.is_empty())
    });
    let mut names = Vec::with_capacity(found.len());
    for (name, value) in found {
        // SAFETY: the caller promises no other thread is running yet.
        unsafe { std::env::set_var(&name, value) };
        names.push(name);
    }
    names
}

/// Left in a folder that was copied rather than renamed.
pub const MOVED_NOTE: &str = "MOVED-TO-GROMI.txt";

#[derive(Debug, PartialEq, Eq)]
pub enum Moved {
    Renamed,
    /// The old folder stays, with `MOVED_NOTE` in it.
    Copied,
    /// Nothing was switched: `new` does not exist and `old` is untouched.
    Failed(String),
}

/// Renames `old` to `new`, or, when that fails (another volume, files held
/// open on Windows), copies it and switches only once every file checks out.
pub fn move_folder(old: &Path, new: &Path) -> Moved {
    move_folder_with(old, new, |from, to| std::fs::rename(from, to))
}

pub fn move_folder_with(
    old: &Path,
    new: &Path,
    rename: impl Fn(&Path, &Path) -> std::io::Result<()>,
) -> Moved {
    if rename(old, new).is_ok() {
        return Moved::Renamed;
    }
    match copy_verified(old, new) {
        Ok(()) => {
            let note = format!(
                "This folder was copied to {} when Gromi first started.\n\
                 Gromi no longer reads it. It is kept as a backup and safe to delete once Gromi works.\n",
                new.display()
            );
            // The copy is already in place; a missing note costs only the hint.
            let _ = std::fs::write(old.join(MOVED_NOTE), note);
            Moved::Copied
        }
        Err(error) => Moved::Failed(error),
    }
}

/// Copies into a sibling first and renames it into place only once every file
/// is there at its size, so a half copy is never mistaken for the real folder.
pub fn copy_verified(from: &Path, to: &Path) -> Result<(), String> {
    let name = to
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    let staging = to.with_file_name(format!("{name}.partial-{}", uuid::Uuid::new_v4().simple()));
    let result = copy_tree(from, &staging)
        .and_then(|()| verify_tree(from, &staging))
        .and_then(|()| {
            std::fs::rename(&staging, to).map_err(|e| format!("rename into place: {e}"))
        });
    if result.is_err() {
        let _ = std::fs::remove_dir_all(&staging);
    }
    result
}

fn copy_tree(from: &Path, to: &Path) -> Result<(), String> {
    std::fs::create_dir_all(to).map_err(|e| format!("create {}: {e}", to.display()))?;
    let entries = std::fs::read_dir(from).map_err(|e| format!("read {}: {e}", from.display()))?;
    for entry in entries {
        let entry = entry.map_err(|e| format!("read {}: {e}", from.display()))?;
        let (source, target) = (entry.path(), to.join(entry.file_name()));
        if source.is_dir() {
            copy_tree(&source, &target)?;
        } else {
            std::fs::copy(&source, &target)
                .map_err(|e| format!("copy {}: {e}", source.display()))?;
        }
    }
    Ok(())
}

fn verify_tree(from: &Path, to: &Path) -> Result<(), String> {
    let entries = std::fs::read_dir(from).map_err(|e| format!("read {}: {e}", from.display()))?;
    for entry in entries {
        let entry = entry.map_err(|e| format!("read {}: {e}", from.display()))?;
        let (source, target) = (entry.path(), to.join(entry.file_name()));
        if source.is_dir() {
            verify_tree(&source, &target)?;
            continue;
        }
        let want = std::fs::metadata(&source)
            .map_err(|e| format!("{}: {e}", source.display()))?
            .len();
        match std::fs::metadata(&target) {
            Ok(meta) if meta.len() == want => {}
            Ok(meta) => {
                return Err(format!(
                    "{} copied as {} bytes, not {want}",
                    target.display(),
                    meta.len()
                ));
            }
            Err(e) => return Err(format!("{} missing after the copy: {e}", target.display())),
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn os(s: &str) -> OsString {
        s.into()
    }

    #[test]
    fn an_old_variable_fills_only_an_unset_new_one() {
        let vars = vec![
            (os("DISCORDIA_CONFIG_DIR"), os("/old")),
            (os("DISCORDIA_VAULT"), os("file")),
            (os("DISCORDIA_"), os("nothing")),
            (os("PATH"), os("/bin")),
        ];
        let found = adoptions(vars, |name| name == "GROMI_VAULT");
        assert_eq!(found, vec![("GROMI_CONFIG_DIR".to_string(), os("/old"))]);
    }

    #[test]
    fn adopting_twice_changes_nothing_the_second_time() {
        let vars = vec![(os("DISCORDIA_ADDR"), os("0.0.0.0:1"))];
        let first = adoptions(vars.clone(), |_| false);
        let set: Vec<String> = first.iter().map(|(name, _)| name.clone()).collect();
        assert!(adoptions(vars, |name| set.iter().any(|s| s == name)).is_empty());
    }

    #[test]
    fn the_new_name_wins_and_the_old_one_is_the_fallback() {
        // Unique names: the environment is shared by every test in this binary.
        unsafe {
            std::env::set_var("DISCORDIA_LEGACY_TEST_A", "old");
            std::env::set_var("DISCORDIA_LEGACY_TEST_B", "old");
            std::env::set_var("GROMI_LEGACY_TEST_B", "new");
        }
        assert_eq!(var("GROMI_LEGACY_TEST_A").as_deref(), Ok("old"));
        assert_eq!(var("GROMI_LEGACY_TEST_B").as_deref(), Ok("new"));
        assert_eq!(var_os("GROMI_LEGACY_TEST_A"), Some(os("old")));
        assert!(var("GROMI_LEGACY_TEST_NONE").is_err());
        assert!(var("NOT_OURS").is_err());
    }
}
