//! Telling a hosted app where it was installed (#557), only once the host
//! lists the install: sent before, it would name an install that may not exist.

use dioxus::prelude::*;

use crate::nostr::service::NostrTx;
use crate::state::AppState;

use super::pending_notice::send_due;
pub use super::pending_notice::unreachable;

/// Mounted for the whole server session, so closing Integrations right after
/// Install still sends it.
pub fn use_app_notices(state: Signal<AppState>) {
    let nostr = try_use_context::<NostrTx>();
    use_effect(move || send_due(state, nostr.as_ref()));
}
