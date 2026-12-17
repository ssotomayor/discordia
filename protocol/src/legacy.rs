//! What the app wrote under its old name, Discordia. Local things move to the
//! new name once; synced things (relays, backups, links) are written new and
//! read under both names, because copies made before the rename never change.

use std::ffi::OsString;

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
