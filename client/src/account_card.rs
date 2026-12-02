//! What the account card on Home does with what was typed, for every front end.

use crate::identity::{Identity, IdentitySource};
use crate::settings::ClientSettings;

const NOT_HTTPS: &str = "The address must start with https://.";

/// `None` for a key imported without one; `Identity::load` already dropped a
/// sealed phrase that derives another key (trap 23).
pub(crate) fn recovery_phrase(identity: &Identity) -> Option<String> {
    match &identity.source {
        IdentitySource::Phrase(p) => Some(p.clone()),
        IdentitySource::Nsec(_) => None,
    }
}

/// Saves the new name in the synced profile; the canonical spelling is what the key's file takes.
pub(crate) fn save_rename(
    owner: &str,
    name: &str,
) -> Result<(String, crate::profile::LocalProfile), String> {
    let name = crate::protocol::canonical_username(name);
    let local = crate::profile::save_name(owner, &name, chrono::Utc::now().timestamp_millis())?;
    Ok((name, local))
}

/// `None` is "Off — inside the message".
pub(crate) fn select_emoji_server(settings: &mut ClientSettings, url: Option<String>) {
    settings.emoji_blob_server = url;
}

pub(crate) fn add_emoji_server(settings: &mut ClientSettings, typed: &str) -> Result<(), String> {
    let url = crate::nostr::blossom::normalize_server(typed).ok_or(NOT_HTTPS)?;
    settings.add_blob_server(url);
    Ok(())
}

/// `None` turns encrypted DM pictures off.
pub(crate) fn select_dm_file_server(settings: &mut ClientSettings, url: Option<String>) {
    settings.dm_blob_server = url.filter(|u| !u.is_empty());
}

pub(crate) fn add_dm_file_server(settings: &mut ClientSettings, typed: &str) -> Result<(), String> {
    let url = crate::nostr::dm_image::public_url(typed)?;
    let url = url.as_str().trim_end_matches('/').to_owned();
    if !settings.blob_servers.contains(&url) {
        settings.blob_servers.push(url.clone());
        settings.blob_servers.truncate(8);
    }
    settings.dm_blob_server = Some(url);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_emoji_server_must_be_https_and_adding_selects_it() {
        let mut s = ClientSettings::default();
        assert_eq!(
            add_emoji_server(&mut s, "http://x.example"),
            Err(NOT_HTTPS.into())
        );
        add_emoji_server(&mut s, "https://blobs.example/").unwrap();
        assert_eq!(
            s.emoji_blob_server.as_deref(),
            Some("https://blobs.example")
        );
        assert!(
            s.blob_servers
                .contains(&"https://blobs.example".to_string())
        );
        select_emoji_server(&mut s, None);
        assert_eq!(s.emoji_blob_server, None);
    }

    #[test]
    fn a_dm_file_server_is_checked_and_kept_once() {
        let mut s = ClientSettings::default();
        assert!(add_dm_file_server(&mut s, "not a url").is_err());
        add_dm_file_server(&mut s, "https://files.example/").unwrap();
        add_dm_file_server(&mut s, "https://files.example").unwrap();
        let kept = s
            .blob_servers
            .iter()
            .filter(|u| *u == "https://files.example")
            .count();
        assert_eq!(kept, 1);
        assert_eq!(s.dm_blob_server.as_deref(), Some("https://files.example"));
        select_dm_file_server(&mut s, Some(String::new()));
        assert_eq!(s.dm_blob_server, None);
    }
}
