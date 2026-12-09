//! `push-inbox-<account>.json`: the wraps a push alerted on, read once by the
//! account's DM service at its start, so the conversation a tap opens already
//! holds the message the notification showed. Ciphertext, as every relay holds it.

use std::path::{Path, PathBuf};

use crate::nostr::event::Event;
use crate::nostr::nip59;

/// The relays replay all of it anyway; this only covers the seconds before they do.
const CAP: usize = 32;
const MAX_FILE_BYTES: u64 = 4 * 1024 * 1024;

fn path_in(dir: &Path, account: &str) -> PathBuf {
    dir.join(format!("push-inbox-{account}.json"))
}

fn read(path: &Path) -> Vec<Event> {
    if std::fs::metadata(path).map_or(true, |meta| meta.len() > MAX_FILE_BYTES) {
        return Vec::new();
    }
    std::fs::read_to_string(path)
        .ok()
        .and_then(|raw| serde_json::from_str::<Vec<Event>>(&raw).ok())
        .unwrap_or_default()
}

pub(crate) fn keep_in(dir: &Path, account: &str, wrap: &Event) {
    let path = path_in(dir, account);
    let mut held = read(&path);
    if held.iter().any(|event| event.id == wrap.id) {
        return;
    }
    held.push(wrap.clone());
    let excess = held.len().saturating_sub(CAP);
    held.drain(..excess);
    let written = serde_json::to_string(&held)
        .map_err(|error| error.to_string())
        .and_then(|raw| crate::identity::write_private(&path, &raw));
    if let Err(error) = written {
        tracing::warn!(%error, "push: could not keep the wrap for the app");
    }
}

/// Removes the file: whatever lands after this, the relays replay.
pub(crate) fn take_in(dir: &Path, account: &str) -> Vec<Event> {
    let path = path_in(dir, account);
    let held = read(&path);
    let _ = std::fs::remove_file(&path);
    held.into_iter()
        .take(CAP)
        .filter(|event| {
            event.kind == nip59::KIND_GIFT_WRAP
                && event.tags.iter().any(|tag| {
                    tag.first().is_some_and(|t| t == "p")
                        && tag.get(1).is_some_and(|p| p == account)
                })
                && event.verify()
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn wrap(account: &str, content: &str) -> Event {
        let key = secp256k1::SecretKey::from_slice(&[7; 32]).unwrap();
        crate::nostr::event::sign_with(
            &key,
            1,
            nip59::KIND_GIFT_WRAP,
            vec![vec!["p".into(), account.into()]],
            content.into(),
        )
    }

    #[test]
    fn a_kept_wrap_is_taken_once() {
        let dir = tempfile::tempdir().unwrap();
        let account = "a".repeat(64);
        let first = wrap(&account, "one");
        keep_in(dir.path(), &account, &first);
        keep_in(dir.path(), &account, &first);
        assert_eq!(take_in(dir.path(), &account), vec![first]);
        assert!(take_in(dir.path(), &account).is_empty());
    }

    #[test]
    fn only_the_newest_are_kept() {
        let dir = tempfile::tempdir().unwrap();
        let account = "b".repeat(64);
        let wraps: Vec<Event> = (0..CAP + 3)
            .map(|n| wrap(&account, &n.to_string()))
            .collect();
        for event in &wraps {
            keep_in(dir.path(), &account, event);
        }
        assert_eq!(take_in(dir.path(), &account), wraps[3..].to_vec());
    }

    #[test]
    fn a_wrap_for_someone_else_is_not_taken() {
        let dir = tempfile::tempdir().unwrap();
        let account = "c".repeat(64);
        keep_in(dir.path(), &account, &wrap(&"d".repeat(64), "x"));
        assert!(take_in(dir.path(), &account).is_empty());
    }
}
