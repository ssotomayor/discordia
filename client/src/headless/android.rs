//! What `AccountView` mounts only on Android, without Dioxus: DM notifications
//! and the call notification's buttons, each step shared with its hook.

use std::collections::HashMap;

use super::account::Memo;
use crate::call_notifications::{self as calls, Bridge};
use crate::dm_alerts::notification_read_marks;
use crate::dm_notifications as dm;
use crate::nostr::service::NostrTx;
use crate::state::AppState;
use crate::store::Store;

/// Runs until its owner cancels it; Android then forgets the account.
pub(crate) async fn notifications(state: Store<AppState>, account: String, nostr: NostrTx) {
    struct End(String);
    impl Drop for End {
        fn drop(&mut self) {
            dm::end(std::mem::take(&mut self.0));
        }
    }
    dm::begin(account.clone());
    let _end = End(account.clone());
    let mut events = dm::events().subscribe();
    let mut changes = state.changes();
    let mut dismissed = HashMap::new();
    let mut pending: Option<String> = None;
    let mut viewing = Memo::default();
    loop {
        let marks = notification_read_marks(&state.read());
        for (peer, at) in dm::newly_read(marks, &dismissed) {
            dm::dismiss_read(&account, &peer, at);
            dismissed.insert(peer, at);
        }
        let event = events.borrow_and_update().clone();
        if let Some(peer) = dm::take_events(state, &account, event, &nostr) {
            pending = Some(peer);
        }
        if let Some(peer) = pending.clone()
            && dm::open_tapped(state, &peer)
        {
            pending = None;
        }
        let looking = dm::viewing(&state.read());
        if let Some(looking) = viewing.changed(looking) {
            dm::view(state, looking);
        }
        let woke = tokio::select! {
            changed = events.changed() => changed,
            changed = changes.changed() => changed,
        };
        if woke.is_err() {
            break;
        }
        changes.borrow_and_update();
    }
}

/// `call_notifications::use_controls`: its effect refreshes on every write.
pub(crate) fn call_controls(state: Store<AppState>, nostr: NostrTx) -> (uuid::Uuid, Bridge) {
    let (owner, bridge) = calls::start(state, nostr);
    let refresh = bridge.clone();
    crate::service_task::spawn(async move {
        let mut changes = state.changes();
        while changes.changed().await.is_ok() {
            calls::refresh(&refresh);
        }
    });
    (owner, bridge)
}
