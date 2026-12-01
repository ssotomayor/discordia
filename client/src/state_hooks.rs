use dioxus::prelude::*;

use crate::state::{AppState, GatewayTx};

pub fn use_app_state() -> Signal<AppState> {
    use_context::<Signal<AppState>>()
}

// Read marks change on several surfaces; one account-level writer prevents drift.
pub fn use_dm_read_persistence(state: Signal<AppState>) {
    let settings = use_context::<Signal<crate::settings::ClientSettings>>();
    let rev = use_memo(move || state.read().read_marks_revision);
    use_effect(move || {
        let _ = rev();
        crate::account_state::save_dm_read_marks(state, settings);
    });
}

pub fn use_channel_read_persistence(state: Signal<AppState>) {
    let settings = use_context::<Signal<crate::settings::ClientSettings>>();
    let rev = use_memo(move || state.read().read_marks_revision);
    use_effect(move || {
        let _ = rev();
        crate::account_state::save_channel_read_marks(state, settings);
    });
}

/// A roster exists only while connected, so a guild-mate is accepted for good
/// once seen; on Home their next DM would otherwise be a request.
/// The one writer of `dm_pane_open`, mounted by the one component per screen
/// that holds the conversation; a parent and a child both writing raced on Android.
pub fn use_dm_pane(mut state: Signal<AppState>, open: impl Fn() -> bool + 'static) {
    use_effect(move || {
        let open = open();
        if state.peek().dm_pane_open != open {
            state.write().dm_pane_open = open;
        }
    });
    use_drop(move || {
        // The account's state may be gone first when the whole account unmounts.
        if let Ok(mut state) = state.try_write() {
            state.dm_pane_open = false;
        }
    });
}

pub fn use_dm_standing_persistence(mut state: Signal<AppState>) {
    let settings = use_context::<Signal<crate::settings::ClientSettings>>();
    let guild_mates =
        use_memo(move || crate::account_state::has_guild_mates_to_accept(&state.read()));
    use_effect(move || {
        if guild_mates() {
            state.write().accept_guild_mates();
        }
    });
    let standing = use_memo(move || crate::account_state::dm_standing(&state.read()));
    use_effect(move || crate::account_state::save_dm_standing(standing(), settings));
}

/// Writes the saved emoji back to disk when they change.
pub fn use_saved_emoji_persistence(state: Signal<AppState>) {
    let settings = use_context::<Signal<crate::settings::ClientSettings>>();
    let saved = use_memo(move || state.read().saved_emoji.clone());
    use_effect(move || crate::account_state::save_saved_emoji(saved(), settings));
}

/// Writes the learned clock offsets back to disk.
///
/// Separate from the read marks because it moves for a different reason and
/// almost never: an offset is learned once per peer whose clock is out.
pub fn use_dm_clock_persistence(state: Signal<AppState>) {
    let settings = use_context::<Signal<crate::settings::ClientSettings>>();
    let offsets = use_memo(move || crate::account_state::clock_offsets(&state.read()));
    use_effect(move || crate::account_state::save_clock_offsets(offsets(), settings));
}

/// Per-person and per-stream playback, written back as it moves. One hook, as
/// for the read marks: the sliders and mute buttons live in three components.
pub fn use_volume_persistence(state: Signal<AppState>) {
    let settings = use_context::<Signal<crate::settings::ClientSettings>>();
    let chosen = use_memo(move || crate::account_state::volumes(&state.read()));
    use_effect(move || crate::account_state::save_volumes(chosen(), settings));
}

pub fn use_gateway() -> GatewayTx {
    use_context::<GatewayTx>()
}
