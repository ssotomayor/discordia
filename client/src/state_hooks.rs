use std::collections::{HashMap, HashSet};

use dioxus::prelude::*;

use crate::state::{AppState, GatewayTx};

pub fn use_app_state() -> Signal<AppState> {
    use_context::<Signal<AppState>>()
}

// Read marks change on several surfaces; one account-level writer prevents drift.
pub fn use_dm_read_persistence(state: Signal<AppState>) {
    let mut settings = use_context::<Signal<crate::settings::ClientSettings>>();
    let rev = use_memo(move || state.read().read_marks_revision);
    use_effect(move || {
        let _ = rev();
        let marks: Vec<(String, i64)> = state
            .peek()
            .dm_read_at
            .iter()
            .map(|(peer, at)| (peer.clone(), *at))
            .collect();
        if marks.is_empty() {
            return;
        }
        // `peek`, not `read`: writing back what this effect subscribes to is a
        // loop.
        let mut next = settings.peek().clone();
        let changed = marks
            .into_iter()
            .fold(false, |acc, (peer, at)| next.mark_dm_read(&peer, at) || acc);
        if changed {
            settings.set(next.clone());
            crate::settings::save(&next);
        }
    });
}

pub fn use_channel_read_persistence(state: Signal<AppState>) {
    let mut settings = use_context::<Signal<crate::settings::ClientSettings>>();
    let rev = use_memo(move || state.read().read_marks_revision);
    use_effect(move || {
        let _ = rev();
        let marks = state.peek().channel_read_at.clone();
        // `peek`, not `read`: writing back what this effect subscribes to is a
        // loop.
        if settings.peek().channel_read_at != marks {
            let mut next = settings.peek().clone();
            next.channel_read_at = marks;
            settings.set(next.clone());
            crate::settings::save(&next);
        }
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
    let mut settings = use_context::<Signal<crate::settings::ClientSettings>>();
    let guild_mates = use_memo(move || state.read().guild_mates_to_accept().next().is_some());
    use_effect(move || {
        if guild_mates() {
            state.write().accept_guild_mates();
        }
    });
    let standing = use_memo(move || {
        let s = state.read();
        let sorted = |it: &mut dyn Iterator<Item = String>| {
            let mut v: Vec<String> = it.collect();
            v.sort();
            v
        };
        let (accepted, ignored) = s.dm_choice_lists();
        (
            accepted,
            ignored,
            sorted(&mut s.mutes.pubkeys().map(str::to_string)),
        )
    });
    use_effect(move || {
        let (accepted, ignored, blocked) = standing();
        let saved = settings.peek();
        if saved.dm_accepted == accepted
            && saved.dm_ignored == ignored
            && saved.dm_blocked == blocked
        {
            return;
        }
        let mut next = saved.clone();
        drop(saved);
        next.dm_accepted = accepted;
        next.dm_ignored = ignored;
        next.dm_blocked = blocked;
        settings.set(next.clone());
        crate::settings::save(&next);
    });
}

/// Writes the saved emoji back to disk when they change.
pub fn use_saved_emoji_persistence(state: Signal<AppState>) {
    let mut settings = use_context::<Signal<crate::settings::ClientSettings>>();
    let saved = use_memo(move || state.read().saved_emoji.clone());
    use_effect(move || {
        let saved = saved();
        // `peek`: writing back what this effect subscribes to is a loop.
        if settings.peek().saved_emoji == saved {
            return;
        }
        settings.write().saved_emoji = saved;
        crate::settings::save(&settings.peek());
    });
}

/// Writes the learned clock offsets back to disk.
///
/// Separate from the read marks because it moves for a different reason and
/// almost never: an offset is learned once per peer whose clock is out.
pub fn use_dm_clock_persistence(state: Signal<AppState>) {
    let mut settings = use_context::<Signal<crate::settings::ClientSettings>>();
    let offsets = use_memo(move || {
        let mut v: Vec<(String, i64)> = state
            .read()
            .dm_clock_offset
            .iter()
            .map(|(author, off)| (author.clone(), *off))
            .collect();
        v.sort();
        v
    });
    use_effect(move || {
        let offsets = offsets();
        if offsets.is_empty() {
            return;
        }
        // `peek`, not `read`: writing back what this effect subscribes to is a
        // loop.
        let mut next = settings.peek().clone();
        let changed = offsets.into_iter().fold(false, |acc, (author, off)| {
            next.set_clock_offset(&author, off) || acc
        });
        if changed {
            settings.set(next.clone());
            crate::settings::save(&next);
        }
    });
}

/// Per-person and per-stream playback, written back as it moves. One hook, as
/// for the read marks: the sliders and mute buttons live in three components.
pub fn use_volume_persistence(state: Signal<AppState>) {
    let mut settings = use_context::<Signal<crate::settings::ClientSettings>>();
    let chosen = use_memo(move || {
        let s = state.read();
        let sorted = |m: &HashMap<String, u32>| {
            let mut v: Vec<(String, u32)> = m.iter().map(|(k, v)| (k.clone(), *v)).collect();
            v.sort();
            v
        };
        let listed = |m: &HashSet<String>| {
            let mut v: Vec<String> = m.iter().cloned().collect();
            v.sort();
            v
        };
        (
            sorted(&s.user_volumes),
            listed(&s.user_muted),
            sorted(&s.stream_volumes),
            listed(&s.stream_muted),
        )
    });
    use_effect(move || {
        let (users, muted, streams, streams_muted) = chosen();
        // `peek`, not `read`: writing back what this effect subscribes to is a loop.
        let now = settings.peek().clone();
        if now.user_volumes == users
            && now.user_muted == muted
            && now.stream_volumes == streams
            && now.stream_muted == streams_muted
        {
            return;
        }
        let mut next = now;
        next.user_volumes = users;
        next.user_muted = muted;
        next.stream_volumes = streams;
        next.stream_muted = streams_muted;
        settings.set(next.clone());
        crate::settings::save(&next);
    });
}

pub fn use_gateway() -> GatewayTx {
    use_context::<GatewayTx>()
}
