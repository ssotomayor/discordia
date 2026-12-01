use crate::nostr::service::{NostrCmd, NostrTx};
use crate::protocol::{AppInstallNotice, Id};
use crate::state::AppState;
use crate::store::{Store, prelude::*};

/// The host answers an install at once; one it refused leaves nothing behind.
pub(crate) const WAIT_SECS: i64 = 60;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PendingNotice {
    pub app: String,
    pub relays: Vec<String>,
    pub notice: AppInstallNotice,
    pub asked_at: i64,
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
pub(crate) fn due(s: &AppState, now: i64) -> bool {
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

pub(crate) fn send_due(mut state: Store<AppState>, nostr: Option<&NostrTx>) {
    let now = chrono::Utc::now().timestamp();
    if !due(&state.read(), now) {
        return;
    }
    let ready = take_confirmed(&mut state.write(), now);
    let Some(nostr) = nostr else { return };
    for p in ready {
        nostr.send(NostrCmd::TellApp {
            app: p.app,
            relays: p.relays,
            notice: p.notice,
        });
    }
}
