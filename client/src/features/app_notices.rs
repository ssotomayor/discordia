//! Telling a hosted app where it was installed (#557), only once the host
//! lists the install: sent before, it would name an install that may not exist.

use dioxus::prelude::*;

use crate::host::HostInfo;
use crate::nostr::event::Event;
use crate::nostr::service::{NostrCmd, NostrTx};
use crate::protocol::{AppInstallNotice, Id};
use crate::state::{AppState, SessionMode};

/// The host answers an install at once; one it refused leaves nothing behind.
const WAIT_SECS: i64 = 60;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PendingNotice {
    pub app: String,
    pub relays: Vec<String>,
    pub notice: AppInstallNotice,
    pub asked_at: i64,
}

/// What an app on another machine could dial: a keyed share string with an
/// address, or `wss://`. Never a join code, `ws://` or loopback.
pub fn dial_address(
    mode: &SessionMode,
    host: Option<&HostInfo>,
    resolved_share: Option<&str>,
) -> Option<String> {
    super::invite::server_addresses(mode, host, resolved_share)
        .into_iter()
        .find_map(|a| {
            if crate::protocol::parse_quic_share(&a).is_some_and(|s| !s.addrs.is_empty()) {
                return Some(a);
            }
            let rest = a
                .strip_prefix("wss://")
                .or_else(|| a.strip_prefix("https://"))?;
            Some(format!("wss://{rest}"))
        })
}

/// `None` when the app named no relays (it never said it listens), or this
/// session has no address for it.
pub fn pending(
    manifest_event: &str,
    app: &str,
    guild_id: Id,
    address: Option<String>,
    now: i64,
) -> Option<PendingNotice> {
    let event: Event = serde_json::from_str(manifest_event).ok()?;
    let relays = discordia_nostr::app_notice::relays_of(&event);
    if relays.is_empty() {
        return None;
    }
    Some(PendingNotice {
        app: app.to_string(),
        relays,
        notice: AppInstallNotice {
            server: address?,
            guild_id,
        },
        asked_at: now,
    })
}

/// Whether installing from this manifest leaves the app unable to find us.
pub fn unreachable(manifest_event: &str, address: Option<&str>) -> bool {
    address.is_none()
        && serde_json::from_str::<Event>(manifest_event)
            .is_ok_and(|e| !discordia_nostr::app_notice::relays_of(&e).is_empty())
}

fn listed(
    integrations: &std::collections::HashMap<Id, Vec<crate::protocol::BotInstall>>,
    p: &PendingNotice,
) -> bool {
    integrations
        .get(&p.notice.guild_id)
        .is_some_and(|bots| bots.iter().any(|b| b.bot_pubkey == p.app))
}

/// Read-only, so the effect writes, and wakes itself, only when there is work.
fn due(s: &AppState, now: i64) -> bool {
    s.app_notices
        .iter()
        .any(|p| listed(&s.integrations, p) || now - p.asked_at >= WAIT_SECS)
}

/// Those the host now lists, removed; the stale dropped.
pub fn take_confirmed(s: &mut AppState, now: i64) -> Vec<PendingNotice> {
    let mut out = Vec::new();
    let integrations = &s.integrations;
    s.app_notices.retain(|p| {
        if listed(integrations, p) {
            out.push(p.clone());
            return false;
        }
        now - p.asked_at < WAIT_SECS
    });
    out
}

/// Mounted for the whole server session, so closing Integrations right after
/// Install still sends it.
pub fn use_app_notices(mut state: Signal<AppState>) {
    let nostr = try_use_context::<NostrTx>();
    use_effect(move || {
        let now = chrono::Utc::now().timestamp();
        if !due(&state.read(), now) {
            return;
        }
        let ready = take_confirmed(&mut state.write(), now);
        let Some(nostr) = &nostr else { return };
        for p in ready {
            nostr.send(NostrCmd::TellApp {
                app: p.app,
                relays: p.relays,
                notice: p.notice,
            });
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::protocol::BotInstall;

    fn manifest_event(relays: &[&str]) -> String {
        let secret = secp256k1::SecretKey::from_slice(&[7; 32]).unwrap();
        let mut tags = vec![vec!["d".to_string(), "discordia-app".to_string()]];
        tags.extend(
            relays
                .iter()
                .map(|r| vec!["relay".to_string(), r.to_string()]),
        );
        serde_json::to_string(&crate::nostr::event::sign_with(
            &secret,
            1,
            31990,
            tags,
            "{}".into(),
        ))
        .unwrap()
    }

    fn install(guild_id: Id, app: &str) -> BotInstall {
        BotInstall {
            guild_id,
            bot_pubkey: app.into(),
            name: "App".into(),
            permissions: vec![],
            intents: vec![],
            may_call: vec![],
            app: None,
            pending: None,
            look: Default::default(),
            access: Default::default(),
        }
    }

    #[test]
    fn the_address_is_one_an_app_elsewhere_could_dial() {
        let remote = |url: &str| SessionMode::Remote {
            server_url: url.into(),
        };
        assert_eq!(
            dial_address(&remote("https://chat.example.org"), None, None).as_deref(),
            Some("wss://chat.example.org")
        );
        assert_eq!(
            dial_address(&remote("wss://chat.example.org:8443"), None, None).as_deref(),
            Some("wss://chat.example.org:8443")
        );
        assert_eq!(
            dial_address(&remote("ws://127.0.0.1:9000"), None, None),
            None
        );
        assert_eq!(dial_address(&remote("quic://abc"), None, None), None);
        let by_code = SessionMode::ByCode {
            rendezvous_url: "https://rv.example".into(),
            code: "brave-otter".into(),
        };
        assert_eq!(
            dial_address(&by_code, None, Some("quic://abc@203.0.113.4:4433")).as_deref(),
            Some("quic://abc@203.0.113.4:4433")
        );
        assert_eq!(dial_address(&by_code, None, None), None);
    }

    #[test]
    fn only_an_app_that_names_relays_is_told_and_only_with_an_address() {
        let gid = Id::new_v4();
        let with = manifest_event(&["wss://relay.example"]);
        let p = pending(&with, "app", gid, Some("wss://chat.example.org".into()), 5).unwrap();
        assert_eq!(p.relays, ["wss://relay.example"]);
        assert_eq!(p.notice.server, "wss://chat.example.org");
        assert!(
            pending(
                &manifest_event(&[]),
                "app",
                gid,
                Some("wss://x.org".into()),
                5
            )
            .is_none()
        );
        assert!(pending(&with, "app", gid, None, 5).is_none());
        assert!(unreachable(&with, None));
        assert!(!unreachable(&manifest_event(&[]), None));
    }

    #[test]
    fn a_notice_waits_for_the_host_to_list_the_install_and_then_goes_once() {
        let gid = Id::new_v4();
        let event = manifest_event(&["wss://relay.example"]);
        let mut s = AppState::empty();
        s.app_notices.push(
            pending(
                &event,
                "app",
                gid,
                Some("wss://chat.example.org".into()),
                100,
            )
            .unwrap(),
        );
        s.app_notices.push(
            pending(
                &event,
                "late",
                gid,
                Some("wss://chat.example.org".into()),
                100,
            )
            .unwrap(),
        );
        assert!(!due(&s, 101));
        assert!(take_confirmed(&mut s, 101).is_empty());
        s.integrations.insert(gid, vec![install(gid, "app")]);
        let sent = take_confirmed(&mut s, 102);
        assert_eq!(
            sent.iter().map(|p| p.app.as_str()).collect::<Vec<_>>(),
            ["app"]
        );
        assert!(take_confirmed(&mut s, 103).is_empty());
        assert_eq!(s.app_notices.len(), 1, "the unconfirmed one still waits");
        take_confirmed(&mut s, 100 + WAIT_SECS);
        assert!(
            s.app_notices.is_empty(),
            "and is dropped once the host has had its chance"
        );
    }
}
