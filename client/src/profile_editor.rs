//! `ProfileEditor`'s fields, what it fills them with, and its Save.

use crate::nostr::service::{NostrCmd, NostrTx};
use crate::protocol::ClientMessage;
use crate::state::{AppState, GatewayTx};
use crate::store::{Store, prelude::*};

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Draft {
    pub name: String,
    pub avatar: Option<String>,
    pub banner: Option<String>,
    pub bio: String,
    pub status: String,
    pub custom_status: String,
    pub show_crown: bool,
    pub show_operator: bool,
}

impl Default for Draft {
    fn default() -> Self {
        Self {
            name: String::new(),
            avatar: None,
            banner: None,
            bio: String::new(),
            status: "online".into(),
            custom_status: String::new(),
            show_crown: true,
            show_operator: true,
        }
    }
}

/// My profile's fields as saved, without the name; `None` when neither copy exists.
pub(crate) fn saved_fields(
    s: &AppState,
    local: impl FnOnce() -> Option<crate::profile::LocalProfile>,
) -> Option<Draft> {
    let me = s.self_user.as_ref().map(|u| u.pubkey.clone());
    if let Some(pk) = me
        && let Some(p) = s.profile_of(&pk)
    {
        return Some(Draft {
            name: String::new(),
            avatar: p.avatar.clone(),
            banner: p.banner.clone(),
            bio: p.bio.clone().unwrap_or_default(),
            status: p.status.clone().unwrap_or_else(|| "online".into()),
            custom_status: p.custom_status.clone().unwrap_or_default(),
            show_crown: !p.hide_guild_owner,
            show_operator: !p.hide_operator,
        });
    }
    local().map(|local| Draft {
        name: String::new(),
        avatar: local.avatar,
        banner: local.banner,
        bio: local.bio.unwrap_or_default(),
        status: local.status.unwrap_or_else(|| "online".into()),
        custom_status: local.custom_status.unwrap_or_default(),
        show_crown: !local.hide_guild_owner,
        show_operator: !local.hide_operator,
    })
}

/// Where the toggles show: the crown to a guild owner, the operator mark to the operator.
pub(crate) fn visibility(s: &AppState) -> (bool, bool) {
    let me = s.self_user.as_ref().map(|u| u.pubkey.as_str());
    let owns = me.is_some_and(|pk| s.guilds.iter().any(|g| g.owner_pubkey == pk));
    (owns, s.is_operator)
}

pub(crate) const IMAGE_HELP: &str = "PNG, JPEG, GIF or WebP. Originals: avatars up to 8 MB, banners up to 10 MB. Up to 2 MiB once cropped.";

/// The status choices the editor offers, with their labels.
pub(crate) const STATUSES: [(&str, &str); 3] = [
    ("online", "Online"),
    ("away", "Away"),
    ("dnd", "Do not disturb"),
];

/// Saves `status` and keeps every other field as saved.
pub(crate) fn save_status(
    state: Store<AppState>,
    nostr: &NostrTx,
    gateway: &GatewayTx,
    owner: &str,
    status: &str,
) -> Result<bool, String> {
    let mut draft = saved_fields(&state.read(), || crate::profile::load(owner)).unwrap_or_default();
    draft.status = status.to_string();
    let mut original = String::new();
    save(
        state,
        nostr,
        gateway,
        owner,
        &draft,
        &mut original,
        None::<fn(String) -> Result<(), String>>,
    )
}

fn trimmed(text: &str, at_most: usize) -> Option<String> {
    let t = text.trim();
    if t.is_empty() {
        None
    } else {
        Some(t.chars().take(at_most).collect::<String>())
    }
}

/// Save: the rename first when there is one to make (an empty name saves nothing), then
/// this device's copy, Nostr and the server. `false` when nothing was saved.
pub(crate) fn save(
    mut state: Store<AppState>,
    nostr: &NostrTx,
    gateway: &GatewayTx,
    owner: &str,
    draft: &Draft,
    original_name: &mut String,
    rename: Option<impl FnOnce(String) -> Result<(), String>>,
) -> Result<bool, String> {
    if let Some(rename) = rename {
        if draft.name.trim().is_empty() {
            return Ok(false);
        }
        let name = crate::protocol::canonical_username(&draft.name);
        if name != *original_name {
            rename(name.clone())?;
            *original_name = name;
        }
    }
    let bio_opt = trimmed(&draft.bio, 280);
    let custom_opt = trimmed(&draft.custom_status, 80);
    let status_opt = Some(draft.status.clone());
    // The local copy is what gets re-sent to the *next* server, and a
    // `media:` address only means something to the server that issued it.
    let portable = |img: Option<String>| {
        img.map(|i| state.read().media_src(&i).map(str::to_string).unwrap_or(i))
    };
    let local = crate::profile::LocalProfile {
        avatar: portable(draft.avatar.clone()),
        banner: portable(draft.banner.clone()),
        bio: bio_opt.clone(),
        status: status_opt.clone(),
        custom_status: custom_opt.clone(),
        hide_guild_owner: !draft.show_crown,
        hide_operator: !draft.show_operator,
        name: crate::profile::load(owner).and_then(|p| p.name),
        updated_at: chrono::Utc::now().timestamp_millis(),
    };
    let kind = |v: &Option<String>| match v {
        None => "none".to_string(),
        Some(s) if s.starts_with("data:") => format!("data-url ({} chars)", s.len()),
        Some(s) => format!("url {s}"),
    };
    crate::dlog!(
        "[profile] save avatar={} banner={}",
        kind(&draft.avatar),
        kind(&draft.banner)
    );
    crate::profile::save(owner, &local)?;
    let updated_at = local.updated_at;
    state
        .write()
        .note_account_profile(owner.to_string(), local.clone());
    nostr.send(NostrCmd::PublishProfile(local));
    gateway.send(ClientMessage::SetProfile {
        avatar: draft.avatar.clone(),
        banner: draft.banner.clone(),
        bio: bio_opt,
        status: status_opt,
        custom_status: custom_opt,
        hide_guild_owner: !draft.show_crown,
        hide_operator: !draft.show_operator,
        updated_at,
    });
    Ok(true)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_editor_opens_on_this_devices_copy_without_a_server_profile() {
        let s = AppState::empty();
        assert!(saved_fields(&s, || None).is_none());
        let draft = saved_fields(&s, || {
            Some(crate::profile::LocalProfile {
                bio: Some("hi".into()),
                hide_operator: true,
                ..Default::default()
            })
        })
        .unwrap();
        assert_eq!(draft.bio, "hi");
        assert_eq!(draft.status, "online");
        assert!(draft.show_crown && !draft.show_operator);
        assert_eq!(visibility(&s), (false, false));
        assert_eq!(trimmed("  x  ", 280).as_deref(), Some("x"));
        assert_eq!(trimmed("   ", 280), None);
        assert_eq!(trimmed(&"a".repeat(100), 80).unwrap().len(), 80);
    }
}
