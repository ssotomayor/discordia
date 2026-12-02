//! The seam between a server's count and the number published to relays.
//!
//! A server is the authority on what happened on it; the ledger on this disk is
//! the only place those authorities are ever added together, and the relay copy
//! is a claim its owner signs. Nothing downstream may treat it as more.

use dioxus::prelude::*;

use crate::nostr::service::{NostrCmd, NostrTx};
use crate::state::use_app_state;

/// Mounted inside a session. Watches what this server says we have earned,
/// files it under this server, and asks for a republish when the sum moves.
#[component]
pub fn XpLedgerService() -> Element {
    let state = use_app_state();
    let nostr = use_context::<NostrTx>();
    let settings = use_context::<Signal<crate::settings::ClientSettings>>();

    let owner = use_context::<crate::identity::Identity>().pubkey;
    let mut ledger = use_signal(|| crate::xp_ledger::load(&owner));

    use_effect(move || {
        let publish = settings.read().publish_global_level;
        let Some((origin, earned)) = this_servers_count(&state.read()) else {
            return;
        };

        // The ledger is kept either way: turning publishing back on should not
        // start the count over, and the number is ours before it is anyone's.
        let moved = ledger.write().record(&origin, earned);
        if moved && let Err(e) = crate::xp_ledger::save(&owner, &ledger.read()) {
            crate::dlog!("[xp] ledger not saved: {e}");
        }
        if publish {
            nostr.send(NostrCmd::PublishXp(ledger.read().total()));
        }
    });

    rsx! { Fragment {} }
}

/// Only once Ready has brought this session's rows: the origin is set at
/// connect, and before Ready an empty roster reads as having earned nothing.
fn this_servers_count(s: &crate::state::AppState) -> Option<(String, u64)> {
    if s.status != crate::state::ConnectionStatus::Ready {
        return None;
    }
    Some((s.server_origin.clone()?, s.my_server_xp()))
}

pub use crate::leveling::{global_label, progress};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nothing_is_filed_for_a_server_before_its_ready_names_our_rows() {
        let me = "ab".repeat(32);
        let mut s = crate::state::AppState::empty();
        s.status = crate::state::ConnectionStatus::Connecting;
        s.server_origin = Some("server-b:443".into());
        assert_eq!(this_servers_count(&s), None, "connected, no Ready yet");

        s.self_user = Some(crate::protocol::User {
            pubkey: me.clone(),
            username: "me".into(),
        });
        s.members.push(crate::protocol::Member {
            user: s.self_user.clone().unwrap(),
            guild_id: crate::protocol::Id::nil(),
            online: true,
            mobile: false,
            bot: false,
            roles: Vec::new(),
            xp: 120,
            look: Default::default(),
            agent: None,
            reads: None,
        });
        s.status = crate::state::ConnectionStatus::Ready;
        assert_eq!(
            this_servers_count(&s),
            Some(("server-b:443".to_string(), 120))
        );
    }
}
