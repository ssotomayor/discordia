use std::collections::{HashMap, HashSet};

use crate::nostr::service::NostrCmd;
use crate::settings::ClientSettings;
use crate::state::AppState;
use crate::store::{Store, prelude::*};

pub(crate) fn initial_state(saved: &ClientSettings) -> AppState {
    let mut s = AppState::empty();
    s.show_mobile_presence = saved.show_mobile_presence;
    s.last_text_channels = saved.last_text_channels.clone();
    s.dm_cleared_at = saved.dm_cleared_at.iter().cloned().collect();
    s.dm_read_at = saved.dm_read_at.iter().cloned().collect();
    s.channel_read_at = saved.channel_read_at.clone();
    s.dm_clock_offset = saved.dm_clock_offset.iter().cloned().collect();
    for (peer, choice) in crate::dm_standing::choices_from(&saved.dm_accepted, &saved.dm_ignored) {
        s.choose_dm(&peer, Some(choice));
    }
    s.dm_deleted_ids = saved.dm_deleted_ids.iter().cloned().collect();
    s.mutes = crate::nostr::nip51::MuteList::from_pubkeys(saved.dm_blocked.iter().cloned());
    s.saved_emoji = saved.saved_emoji.clone();
    s.muted_channels = saved.muted_channels.iter().copied().collect();
    s.muted_guilds = saved.muted_guilds.iter().copied().collect();
    s.mic_sensitivity = saved.mic_sensitivity.clamp(1, 1000);
    s.mic_volume = saved.mic_volume.min(200);
    s.mic_processing = saved.mic_processing;
    s.auto_gain_control = saved.auto_gain_control;
    s.noise_cancellation = saved.noise_cancellation;
    s.bypass_system_audio_processing =
        saved.bypass_system_audio_processing && crate::rawmic::supported();
    s.denoise_atten_lim_db = saved.denoise_atten_lim_db.clamp(
        crate::denoise::DENOISE_ATTEN_LIM_DB_MIN,
        crate::denoise::DENOISE_ATTEN_LIM_DB_MAX,
    );
    s.selected_input_device = saved.selected_input_device.clone();
    s.selected_output_device = saved.selected_output_device.clone();
    s.user_volumes = saved.user_volumes.iter().cloned().collect();
    s.user_muted = saved.user_muted.iter().cloned().collect();
    s.stream_volumes = saved.stream_volumes.iter().cloned().collect();
    s.stream_muted = saved.stream_muted.iter().cloned().collect();
    s.voice_bitrate_kbps = crate::settings::normalize_voice_bitrate(saved.voice_bitrate_kbps);
    s.soundboard_volume = saved.soundboard_volume.min(100) as u32;
    s
}

pub(crate) fn note_saved_profile(mut state: Store<AppState>, owner: String) {
    if let Some(profile) = crate::profile::load(&owner) {
        state.write().note_account_profile(owner, profile);
    }
}

pub(crate) type ReadSync = (u64, bool, bool);

pub(crate) fn read_sync(state: &AppState, quitting: bool) -> ReadSync {
    (state.read_marks_revision, state.app_foreground, quitting)
}

pub(crate) fn read_marks_changed((_, foreground, quitting): ReadSync) -> NostrCmd {
    NostrCmd::ReadMarksChanged {
        flush: !foreground || quitting,
    }
}

pub(crate) fn save_dm_read_marks(state: Store<AppState>, mut settings: Store<ClientSettings>) {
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
}

pub(crate) fn save_channel_read_marks(state: Store<AppState>, mut settings: Store<ClientSettings>) {
    let marks = state.peek().channel_read_at.clone();
    // `peek`, not `read`: writing back what this effect subscribes to is a
    // loop.
    if settings.peek().channel_read_at != marks {
        let mut next = settings.peek().clone();
        next.channel_read_at = marks;
        settings.set(next.clone());
        crate::settings::save(&next);
    }
}

/// The one writer of `dm_pane_open`: whatever holds the conversation on screen says so.
pub(crate) fn show_dm_pane(mut state: Store<AppState>, open: bool) {
    if state.peek().dm_pane_open != open {
        state.write().dm_pane_open = open;
    }
}

/// A conversation read in front is read, whatever count it held when it came on screen.
// Android's Dioxus build marks it read from `dm_notifications` instead.
#[cfg_attr(all(feature = "ui", target_os = "android"), allow(dead_code))]
pub(crate) fn read_on_screen(mut state: Store<AppState>, on_screen: Option<crate::protocol::Id>) {
    if let Some(channel) = on_screen {
        state.write().mark_dm_read(channel);
    }
}

pub(crate) fn has_guild_mates_to_accept(state: &AppState) -> bool {
    state.guild_mates_to_accept().next().is_some()
}

pub(crate) type Standing = (Vec<String>, Vec<String>, Vec<String>);

pub(crate) fn dm_standing(s: &AppState) -> Standing {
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
}

pub(crate) fn save_dm_standing(
    (accepted, ignored, blocked): Standing,
    mut settings: Store<ClientSettings>,
) {
    let saved = settings.peek();
    if saved.dm_accepted == accepted && saved.dm_ignored == ignored && saved.dm_blocked == blocked {
        return;
    }
    let mut next = saved.clone();
    drop(saved);
    next.dm_accepted = accepted;
    next.dm_ignored = ignored;
    next.dm_blocked = blocked;
    settings.set(next.clone());
    crate::settings::save(&next);
}

pub(crate) fn save_saved_emoji(
    saved: Vec<crate::settings::SavedEmoji>,
    mut settings: Store<ClientSettings>,
) {
    // `peek`: writing back what this effect subscribes to is a loop.
    if settings.peek().saved_emoji == saved {
        return;
    }
    settings.write().saved_emoji = saved;
    crate::settings::save(&settings.peek());
}

pub(crate) fn clock_offsets(state: &AppState) -> Vec<(String, i64)> {
    let mut v: Vec<(String, i64)> = state
        .dm_clock_offset
        .iter()
        .map(|(author, off)| (author.clone(), *off))
        .collect();
    v.sort();
    v
}

pub(crate) fn save_clock_offsets(offsets: Vec<(String, i64)>, mut settings: Store<ClientSettings>) {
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
}

pub(crate) type Volumes = (
    Vec<(String, u32)>,
    Vec<String>,
    Vec<(String, u32)>,
    Vec<String>,
);

pub(crate) fn volumes(s: &AppState) -> Volumes {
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
}

pub(crate) fn save_volumes(
    (users, muted, streams, streams_muted): Volumes,
    mut settings: Store<ClientSettings>,
) {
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
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::protocol::Id;

    /// What Accept, Ignore and Block leave in the settings file must hold
    /// before the relays replay, or the next launch reshuffles the lists.
    #[test]
    fn request_decisions_survive_a_restart() {
        let saved = ClientSettings {
            dm_accepted: vec!["accepted".into()],
            dm_ignored: vec!["ignored".into()],
            dm_blocked: vec!["blocked".into()],
            ..Default::default()
        };
        let state = initial_state(&saved);
        use crate::state::DmStanding::*;
        assert_eq!(state.dm_standing("accepted"), Inbox);
        assert_eq!(state.dm_standing("ignored"), Ignored);
        assert_eq!(state.dm_standing("blocked"), Blocked);
        assert_eq!(state.dm_standing("anyone"), Request);
    }

    #[test]
    fn preferences_are_restored_before_account_services_start() {
        let saved = ClientSettings {
            mic_volume: 160,
            mic_sensitivity: 42,
            selected_input_device: Some("Microphone".into()),
            user_volumes: vec![("peer".into(), 180)],
            dm_read_at: vec![("peer".into(), 123)],
            last_text_channels: vec![crate::channel_selection::RememberedTextChannel {
                server: "server".into(),
                guild_id: Id::new_v4(),
                channel_id: Id::new_v4(),
            }],
            ..Default::default()
        };
        let state = initial_state(&saved);
        assert_eq!(state.mic_volume, 160);
        assert_eq!(state.mic_sensitivity, 42);
        assert_eq!(state.selected_input_device, saved.selected_input_device);
        assert_eq!(state.user_volumes["peer"], 180);
        assert_eq!(state.dm_read_at["peer"], 123);
        assert_eq!(state.last_text_channels, saved.last_text_channels);
    }
}
