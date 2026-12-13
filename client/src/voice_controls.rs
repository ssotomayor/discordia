//! What the voice controls do when pressed, shared by the Dioxus buttons and the FFI.

use std::time::{Duration, Instant};

use crate::protocol::{ClientMessage, GuildSound, Id};
use crate::settings::ClientSettings;
use crate::state::{AppState, EntryNeeds, GatewayTx, MuteChange, VoicePhase};
use crate::store::{Store, prelude::*};
use crate::voice_cmd::{VoiceCmd, VoiceTx};

/// Under the gateway's limit of ten notices per ten seconds.
pub(crate) const PLAY_COOLDOWN: Duration = Duration::from_millis(1000);

/// `Err` carries what a locked channel asks for, also left in `locked_channel`
/// for the desktop's notice.
pub(crate) fn join(
    mut state: Store<AppState>,
    gateway: &GatewayTx,
    channel: Id,
) -> Result<(), EntryNeeds> {
    if state.peek().dm_call.is_some() {
        state.write().error_toast = Some("End your DM call before joining a voice channel.".into());
        return Ok(());
    }
    let refused = {
        let s = state.peek();
        s.channels
            .iter()
            .find(|c| c.id == channel)
            .and_then(|c| s.entry_refusal(c))
    };
    if let Some(needs) = refused {
        state.write().locked_channel = Some(channel);
        return Err(needs);
    }
    tracing::debug!(channel_id = %channel, "join voice clicked");
    gateway.send(state.read().voice.join_message(channel));
    Ok(())
}

pub(crate) fn leave(gateway: &GatewayTx, voice: &VoiceTx) {
    gateway.send(ClientMessage::LeaveVoice);
    voice.send(VoiceCmd::Disconnect { done: None });
}

/// A DM call has no gateway to tell, so `route` is `None` there.
pub(crate) fn change_mute(
    mut state: Store<AppState>,
    change: MuteChange,
    route: Option<(&GatewayTx, &VoiceTx)>,
) {
    let followup = state.write().voice.change_mute(change);
    if let (Some(followup), Some((gateway, voice))) = (followup, route) {
        followup.send(gateway, voice);
    }
}

pub(crate) fn set_user_volume(mut state: Store<AppState>, voice: &VoiceTx, pubkey: &str, pct: u32) {
    state.write().user_volumes.insert(pubkey.to_string(), pct);
    let gain = state.read().voice_gain_of(pubkey);
    voice.send(VoiceCmd::SetUserVolume {
        pubkey: pubkey.to_string(),
        gain,
    });
}

/// How loud I am to others, 0 to 200; saving it is the caller's, once the slider settles.
pub(crate) fn set_mic_volume(s: &mut AppState, settings: &mut ClientSettings, volume: u16) {
    let volume = volume.min(200);
    s.mic_volume = volume;
    settings.mic_volume = volume;
}

/// Only what I hear; a guild call's mixer is told, a DM call's audio reads it itself.
pub(crate) fn set_user_muted(
    mut state: Store<AppState>,
    voice: Option<&VoiceTx>,
    pubkey: &str,
    muted: bool,
) {
    {
        let mut s = state.write();
        if muted {
            s.user_muted.insert(pubkey.to_string());
        } else {
            s.user_muted.remove(pubkey);
        }
    }
    if let Some(voice) = voice {
        let gain = state.read().voice_gain_of(pubkey);
        voice.send(VoiceCmd::SetUserVolume {
            pubkey: pubkey.to_string(),
            gain,
        });
    }
}

/// The connection-stats panel opening (true) or closing: readings flow only while it is shown.
pub(crate) fn show_stats(mut state: Store<AppState>, voice: &VoiceTx, open: bool) {
    state.write().media_diagnostics = open;
    voice.send(VoiceCmd::SetStatsPolling { enabled: open });
}

/// Each voice's reading under its name, by name, as the panel lists them.
pub(crate) fn stats_rows(s: &AppState) -> Vec<(String, crate::state::TrackStats)> {
    let mut rows: Vec<(String, crate::state::TrackStats)> = s
        .voice_stats
        .iter()
        .map(|(pk, st)| (s.display_name(pk), *st))
        .collect();
    rows.sort_by(|a, b| a.0.cmp(&b.0));
    rows
}

pub(crate) fn stats_polling(s: &AppState) -> VoiceCmd {
    VoiceCmd::SetStatsPolling {
        enabled: s.connected_voice_channel().is_some(),
    }
}

/// Why a sound cannot be played now, as the soundboard shows it.
pub(crate) fn sound_blocked(s: &AppState) -> Option<&'static str> {
    if s.voice.phase() != VoicePhase::Connected {
        Some("Waiting for voice to connect…")
    } else if s.voice.deafened() {
        Some("You're deafened")
    } else {
        None
    }
}

pub(crate) fn cooling(last: Option<Instant>) -> bool {
    last.is_some_and(|t| t.elapsed() < PLAY_COOLDOWN)
}

pub(crate) fn blob_of(s: &AppState, sound: &GuildSound) -> Option<(String, String)> {
    let address = sound.audio.strip_prefix("media:")?;
    let data_url = s.emoji_images.get(address).filter(|u| !u.is_empty())?;
    Some((address.to_string(), data_url.clone()))
}

pub(crate) fn play(
    mut state: Store<AppState>,
    gateway: GatewayTx,
    voice: VoiceTx,
    sound: GuildSound,
) {
    let Some((address, data_url)) = blob_of(&state.peek(), &sound) else {
        return;
    };
    crate::service_task::spawn(async move {
        let decoded =
            tokio::task::spawn_blocking(move || crate::sound_decode::decoded(&address, &data_url))
                .await;
        match decoded {
            Ok(Ok(pcm)) => {
                voice.send(VoiceCmd::PlaySound { pcm });
                gateway.send(ClientMessage::PlaySound { sound_id: sound.id });
                let mut s = state.write();
                if let Some(me) = s.self_user.as_ref().map(|u| u.pubkey.clone()) {
                    s.recent_sounds.insert(me, (sound.name, Instant::now()));
                }
            }
            Ok(Err(e)) => {
                state.write().error_toast = Some(format!("Couldn't play {}: {e}", sound.name));
            }
            Err(_) => {}
        }
    });
}

/// How long a played sound's chip shows beside who played it.
pub(crate) const CHIP_SHOWN_FOR: Duration = Duration::from_secs(3);

/// The soundboard button: a click closes the board only from its sounds, not its volume.
pub(crate) fn toggle_soundboard(s: &mut AppState) {
    s.soundboard_open = !(s.soundboard_open && !s.soundboard_adjusting);
    s.soundboard_adjusting = false;
}

pub(crate) fn toggle_camera_watch(s: &mut AppState, pubkey: &str) {
    if !s.cameras_watching.remove(pubkey) {
        s.cameras_watching.insert(pubkey.to_string());
    }
}
/// The guild whose voice `pubkey` may be disconnected from by me: never its
/// owner. The server re-checks; this only hides a button that would be refused.
pub(crate) fn disconnect_guild(s: &AppState, pubkey: &str) -> Option<Id> {
    s.voice_states
        .iter()
        .find(|v| v.user_pubkey == pubkey)
        .map(|v| v.guild_id)
        .filter(|gid| {
            s.can(*gid, crate::protocol::Permission::DisconnectMembers)
                && !s
                    .guilds
                    .iter()
                    .any(|g| g.id == *gid && g.owner_pubkey == pubkey)
        })
}
