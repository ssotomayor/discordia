//! Installing an app in a guild (`integrations`): reading a manifest the key
//! signed, what a newer version adds, and the consent's install with its notice.

use crate::features::pending_notice::{PendingNotice, dial_address, pending};
use crate::identity::pubkey_from_input;
use crate::nostr::event::Event;
use crate::nostr::service::{NostrCmd, NostrTx};
use crate::protocol::{
    APP_MANIFEST_DS, APP_MANIFEST_KIND, AppManifest, ClientMessage, Id, Intent, Permission,
    validate_manifest,
};
use crate::state::{AppState, GatewayTx, SessionMode};

/// Checked here as well as on the host: the consent screen must not draw a
/// manifest the key never signed.
pub fn read_manifest(json: &str, author: &str) -> Result<AppManifest, String> {
    let ev: Event = serde_json::from_str(json).map_err(|e| format!("not an event: {e}"))?;
    if ev.pubkey != author {
        return Err("signed by a different key".into());
    }
    if u32::from(ev.kind) != APP_MANIFEST_KIND
        || !ev.tag("d").is_some_and(|d| APP_MANIFEST_DS.contains(&d))
    {
        return Err("not an app manifest".into());
    }
    if !ev.verify() {
        return Err("the signature does not verify".into());
    }
    let raw: AppManifest =
        serde_json::from_str(&ev.content).map_err(|e| format!("unreadable manifest: {e}"))?;
    validate_manifest(raw)
}

/// What `newer` asks for that `pinned` was never granted, in words.
pub fn asks_more(pinned: &AppManifest, newer: &AppManifest) -> Vec<String> {
    let mut out: Vec<String> = newer
        .permissions
        .iter()
        .filter(|p| !pinned.permissions.contains(p))
        .map(|p| crate::i18n::label(p.label()).to_string())
        .collect();
    out.extend(
        newer
            .intents
            .iter()
            .filter(|i| !pinned.intents.contains(i))
            .map(|i| crate::i18n::label(i.label()).to_string()),
    );
    let caps = |m: &AppManifest| {
        m.activity
            .as_ref()
            .map(|a| a.capabilities.clone())
            .unwrap_or_default()
    };
    let old_caps = caps(pinned);
    out.extend(
        caps(newer)
            .into_iter()
            .filter(|c| !old_caps.contains(c))
            .map(|c| crate::i18n::label(c.label()).to_string()),
    );
    let players = |m: &AppManifest| m.activity.as_ref().map_or(1, |a| a.max_players);
    if players(newer) > players(pinned) {
        out.push(format!("Up to {} players", players(newer)));
    }
    out
}

/// The curator whose followed list names `app`, from what the host sent.
pub fn blocked_by(state: &AppState, guild_id: Id, app: &str) -> Option<String> {
    state
        .guild_blocklists
        .get(&guild_id)?
        .1
        .iter()
        .find(|l| l.blocked.iter().any(|k| k == app))
        .map(|l| l.curator.clone())
}

/// What a lookup of `key` has found so far, from the host's copy and the relays'.
pub struct Lookup {
    pub best: Option<(AppManifest, String)>,
    pub problem: Option<String>,
    pub host_answered: bool,
}

pub fn lookup(s: &AppState, key: &str) -> Lookup {
    let host = s.app_manifest_events.get(key).cloned();
    let relay = s.relay_app_manifests.get(key).map(|(_, j)| j.clone());
    let mut best: Option<(AppManifest, String)> = None;
    let mut problem = None;
    // Relays first, so a tie goes to what the app publishes now: a host's
    // copy from an older SDK lacks the `relay` tags that tell us where to reach it.
    for json in [relay.clone(), host.clone().flatten()]
        .into_iter()
        .flatten()
    {
        match read_manifest(&json, key) {
            Ok(m) if best.as_ref().is_none_or(|(b, _)| m.version > b.version) => {
                best = Some((m, json))
            }
            Ok(_) => {}
            Err(e) => problem = Some(e),
        }
    }
    let host_answered = host.is_some();
    Lookup {
        best,
        problem,
        host_answered,
    }
}

/// Look up: the host and the relays are both asked for the typed key's manifest.
pub fn look_up(
    gateway: &GatewayTx,
    nostr: Option<&NostrTx>,
    input: &str,
) -> Result<String, String> {
    let key = pubkey_from_input(input)?;
    gateway.send(ClientMessage::FetchAppManifest {
        bot_pubkey: key.clone(),
    });
    if let Some(n) = nostr {
        n.send(NostrCmd::FetchAppManifest {
            author: key.clone(),
        });
    }
    Ok(key)
}

/// The address the install notice names, if this session has one an app could dial.
pub fn notice_address(s: &AppState, mode: Option<&SessionMode>) -> Option<String> {
    mode.and_then(|m| dial_address(m, s.host_info.as_ref(), s.resolved_share.as_deref()))
}

/// Approve and install: the manifest's own grants; the notice it returns waits
/// in `AppState::app_notices` for the host to list the install.
pub fn install(
    gateway: &GatewayTx,
    guild_id: Id,
    bot_pubkey: &str,
    manifest: &AppManifest,
    event: &str,
    address: Option<String>,
) -> Option<PendingNotice> {
    gateway.send(ClientMessage::InstallBot {
        guild_id,
        bot_pubkey: bot_pubkey.to_string(),
        name: String::new(),
        permissions: manifest.permissions.clone(),
        intents: manifest.intents.clone(),
        manifest: Some(event.to_string()),
    });
    let now = chrono::Utc::now().timestamp();
    pending(event, bot_pubkey, guild_id, address, now)
}

/// The manual install's key field.
pub fn manual_key(input: &str) -> Result<String, String> {
    if input.trim().is_empty() {
        return Err("Enter the bot's public key.".into());
    }
    pubkey_from_input(input)
}

pub fn manual_install(
    guild_id: Id,
    bot_pubkey: String,
    name: &str,
    permissions: Vec<Permission>,
    intents: Vec<Intent>,
) -> ClientMessage {
    let name = {
        let n = name.trim().to_string();
        if n.is_empty() { "Bot".to_string() } else { n }
    };
    ClientMessage::InstallBot {
        guild_id,
        bot_pubkey,
        name,
        permissions,
        intents,
        manifest: None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::nostr::event::{sign_with, xonly_hex};
    use crate::protocol::APP_MANIFEST_D;
    use crate::protocol::{ActivityCapability, ActivityManifest};

    fn manifest(version: u64) -> AppManifest {
        AppManifest {
            name: "RPS".into(),
            description: String::new(),
            icon: "✊".into(),
            version,
            permissions: vec![Permission::SendMessages],
            intents: vec![Intent::GuildMessages],
            commands: Vec::new(),
            agent: None,
            activity: Some(ActivityManifest {
                sha256: "0".repeat(64),
                capabilities: vec![ActivityCapability::UserRead],
                max_players: 2,
                url: None,
            }),
        }
    }

    fn signed(secret: &secp256k1::SecretKey, kind: u16, d: &str, content: String) -> String {
        let tags = vec![vec!["d".to_string(), d.to_string()]];
        serde_json::to_string(&sign_with(secret, 1, kind, tags, content)).unwrap()
    }

    #[test]
    fn only_a_signed_manifest_from_that_key_is_read() {
        let secret = secp256k1::SecretKey::from_slice(&[7; 32]).unwrap();
        let key = xonly_hex(&secret);
        let body = serde_json::to_string(&manifest(1)).unwrap();
        let good = signed(&secret, 31990, APP_MANIFEST_D, body.clone());
        assert_eq!(read_manifest(&good, &key).unwrap().version, 1);

        assert!(read_manifest(&good, &"1".repeat(64)).is_err());
        assert!(
            read_manifest(&signed(&secret, 30078, APP_MANIFEST_D, body.clone()), &key).is_err()
        );
        assert!(read_manifest(&signed(&secret, 31990, "other", body.clone()), &key).is_err());

        let mut tampered: Event = serde_json::from_str(&good).unwrap();
        tampered.content = body.replace("\"version\":1", "\"version\":9");
        let tampered = serde_json::to_string(&tampered).unwrap();
        assert!(
            read_manifest(&tampered, &key)
                .unwrap_err()
                .contains("signature")
        );
    }

    #[test]
    fn only_a_followed_list_blocks() {
        let mut state = crate::state::AppState::empty();
        let guild = Id::new_v4();
        let list = crate::protocol::AppBlocklist {
            curator: "c".repeat(64),
            created_at: 1,
            blocked: vec!["b".repeat(64)],
        };
        state
            .guild_blocklists
            .insert(guild, (vec![list.curator.clone()], vec![list]));
        assert_eq!(
            blocked_by(&state, guild, &"b".repeat(64)),
            Some("c".repeat(64))
        );
        assert_eq!(blocked_by(&state, guild, &"a".repeat(64)), None);
        assert_eq!(blocked_by(&state, Id::new_v4(), &"b".repeat(64)), None);
    }

    #[test]
    fn an_update_names_only_what_it_adds() {
        let v1 = manifest(1);
        let mut v2 = manifest(2);
        assert!(asks_more(&v1, &v2).is_empty());
        v2.permissions.push(Permission::AddReactions);
        v2.activity
            .as_mut()
            .unwrap()
            .capabilities
            .push(ActivityCapability::MessageSend);
        v2.activity.as_mut().unwrap().max_players = 4;
        let more = asks_more(&v1, &v2);
        assert_eq!(more.len(), 3, "{more:?}");
        assert!(more.contains(&"Up to 4 players".to_string()));
    }
}
