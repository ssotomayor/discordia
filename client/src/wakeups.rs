//! The app coming back to the foreground and the network changing, as Android
//! reports them, for the sockets that must not keep a dead connection.

use std::sync::OnceLock;

use tokio::sync::watch;

static NETWORK_CHANGES: OnceLock<watch::Sender<u64>> = OnceLock::new();
static NOSTR_WAKEUPS: OnceLock<watch::Sender<u64>> = OnceLock::new();
static RESUMES: OnceLock<watch::Sender<u64>> = OnceLock::new();

fn sender(cell: &'static OnceLock<watch::Sender<u64>>) -> &'static watch::Sender<u64> {
    cell.get_or_init(|| watch::channel(0).0)
}

fn bump(cell: &'static OnceLock<watch::Sender<u64>>) {
    sender(cell).send_modify(|revision| *revision = revision.wrapping_add(1));
}

/// The Activity coming back to the foreground, which is when a session that
/// slept is first looked at again.
pub(crate) fn resumes() -> watch::Receiver<u64> {
    sender(&RESUMES).subscribe()
}

pub(crate) fn note_resume() {
    bump(&RESUMES);
    wake_nostr();
}

pub(crate) fn nostr_wakeups() -> watch::Receiver<u64> {
    sender(&NOSTR_WAKEUPS).subscribe()
}

pub(crate) fn wake_nostr() {
    bump(&NOSTR_WAKEUPS);
}

pub fn network_changes() -> watch::Receiver<u64> {
    sender(&NETWORK_CHANGES).subscribe()
}

pub(crate) fn network_changed() {
    wake_nostr();
    bump(&NETWORK_CHANGES);
}

/// On the way to `killProcess`: where the app left off is kept, the servers told.
#[cfg(target_os = "android")]
pub(crate) fn process_ending(restarting: bool) {
    crate::left_off::keep(restarting);
    crate::net::say_goodbye(std::time::Duration::from_millis(400));
}
