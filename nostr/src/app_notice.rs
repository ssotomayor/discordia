//! The one message an admin's client sends an app after installing it: where
//! to dial. Gift-wrapped, so a relay sees the app's key and nothing else.

use discordia_protocol::{
    APP_INSTALL_NOTICE_KIND, APP_RELAY_TAG, AppInstallNotice, MAX_APP_RELAYS,
};
use secp256k1::SecretKey;

use crate::event::{self, Event};
use crate::nip59;

/// How long a notice stays worth acting on, and how long relays are asked to keep it.
pub const MAX_AGE: i64 = 3 * 24 * 60 * 60;
/// A sender's clock may run a little ahead of ours.
const MAX_AHEAD: i64 = 10 * 60;
const MAX_CONTENT: usize = 4096;

pub fn wrap(
    sender: &SecretKey,
    app_pubkey: &str,
    notice: &AppInstallNotice,
    now: i64,
) -> Result<Event, String> {
    let content = serde_json::to_string(notice).map_err(|e| format!("encode notice: {e}"))?;
    let rumor = event::rumor(
        &event::xonly_hex(sender),
        now,
        APP_INSTALL_NOTICE_KIND as u16,
        vec![],
        content,
    );
    nip59::wrap_with_expiration(sender, app_pubkey, &rumor, now, Some(now + MAX_AGE))
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Opened {
    /// The rumor's id: the same notice relayed twice has the same one.
    pub id: String,
    pub sender: String,
    pub created_at: i64,
    pub notice: AppInstallNotice,
}

pub fn open(app_secret: &SecretKey, gift: &Event, now: i64) -> Result<Opened, String> {
    if gift.content.len() > 4 * MAX_CONTENT {
        return Err("gift wrap too large for a notice".into());
    }
    let rumor = nip59::unwrap(app_secret, gift)?;
    if u32::from(rumor.kind) != APP_INSTALL_NOTICE_KIND {
        return Err(format!("not an install notice (kind {})", rumor.kind));
    }
    if rumor.created_at < now - MAX_AGE || rumor.created_at > now + MAX_AHEAD {
        return Err("the notice is stale or from the future".into());
    }
    if rumor.content.len() > MAX_CONTENT {
        return Err("the notice is too large".into());
    }
    let notice: AppInstallNotice =
        serde_json::from_str(&rumor.content).map_err(|e| format!("decode notice: {e}"))?;
    Ok(Opened {
        id: rumor.id,
        sender: rumor.pubkey,
        created_at: rumor.created_at,
        notice,
    })
}

/// The relays a manifest event names for notices: `wss://`, or `ws://` on
/// loopback for a local test relay. Deduplicated, at most `MAX_APP_RELAYS`.
pub fn relays_of(manifest: &Event) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for url in manifest
        .tags
        .iter()
        .filter(|t| t.first().is_some_and(|n| n == APP_RELAY_TAG))
        .filter_map(|t| t.get(1))
    {
        if out.len() >= MAX_APP_RELAYS {
            break;
        }
        if is_relay_url(url) && !out.contains(url) {
            out.push(url.clone());
        }
    }
    out
}

/// The tags an app adds to its manifest event to name its relays.
pub fn relay_tags(relays: &[String]) -> Vec<Vec<String>> {
    relays
        .iter()
        .filter(|u| is_relay_url(u))
        .take(MAX_APP_RELAYS)
        .map(|u| vec![APP_RELAY_TAG.to_string(), u.clone()])
        .collect()
}

fn is_relay_url(raw: &str) -> bool {
    if raw.len() > 256 {
        return false;
    }
    let lower = raw.to_ascii_lowercase();
    if lower.starts_with("wss://") {
        return raw.len() > "wss://".len() && !raw.contains(char::is_whitespace);
    }
    let Some(rest) = lower.strip_prefix("ws://") else {
        return false;
    };
    let host = rest.split(['/', '?', '#']).next().unwrap_or("");
    let host = host.rsplit_once(':').map_or(host, |(h, _)| h);
    let host = host.trim_start_matches('[').trim_end_matches(']');
    host == "localhost"
        || host
            .parse::<std::net::IpAddr>()
            .is_ok_and(|ip| ip.is_loopback())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::event::xonly_hex;

    fn key(seed: u8) -> SecretKey {
        SecretKey::from_slice(&[seed; 32]).expect("valid key")
    }

    fn notice() -> AppInstallNotice {
        AppInstallNotice {
            server: "wss://chat.example".into(),
            guild_id: discordia_protocol::Id::nil(),
        }
    }

    const NOW: i64 = 1_700_000_000;

    #[test]
    fn the_app_opens_what_the_admin_sent_and_learns_who_sent_it() {
        let (admin, app) = (key(1), key(2));
        let gift = wrap(&admin, &xonly_hex(&app), &notice(), NOW).unwrap();
        let opened = open(&app, &gift, NOW + 5).unwrap();
        assert_eq!(opened.notice, notice());
        assert_eq!(opened.sender, xonly_hex(&admin));
    }

    #[test]
    fn a_relay_sees_the_app_key_and_an_expiration_only() {
        let (admin, app) = (key(1), key(2));
        let gift = wrap(&admin, &xonly_hex(&app), &notice(), NOW).unwrap();
        assert_ne!(gift.pubkey, xonly_hex(&admin));
        assert!(!gift.content.contains("chat.example"));
        let names: Vec<&str> = gift.tags.iter().map(|t| t[0].as_str()).collect();
        assert_eq!(names, ["p", "expiration"]);
        assert_eq!(
            gift.tag("expiration"),
            Some((NOW + MAX_AGE).to_string().as_str())
        );
    }

    #[test]
    fn a_stale_notice_or_another_kind_is_refused() {
        let (admin, app) = (key(1), key(2));
        let gift = wrap(&admin, &xonly_hex(&app), &notice(), NOW).unwrap();
        assert!(open(&app, &gift, NOW + MAX_AGE + 1).is_err());
        assert!(open(&app, &gift, NOW - MAX_AHEAD - 1).is_err());
        let dm = event::rumor(&xonly_hex(&admin), NOW, 14, vec![], "{}".into());
        let gift = nip59::wrap(&admin, &xonly_hex(&app), &dm, NOW).unwrap();
        assert!(open(&app, &gift, NOW).is_err());
    }

    #[test]
    fn relay_tags_round_trip_and_junk_is_dropped() {
        let relays = vec![
            "wss://relay.example".to_string(),
            "ws://127.0.0.1:7000".to_string(),
            "ws://relay.example".to_string(),
            "https://relay.example".to_string(),
        ];
        let mut tags = relay_tags(&relays);
        tags.push(vec![APP_RELAY_TAG.into(), "wss://relay.example".into()]);
        let ev = event::sign_with(&key(3), NOW, 31990, tags, "{}".into());
        assert_eq!(
            relays_of(&ev),
            ["wss://relay.example", "ws://127.0.0.1:7000"]
        );
    }
}
