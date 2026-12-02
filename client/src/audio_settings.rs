//! What the audio settings do when changed, for the Dioxus panel and the FFI.

use crate::mic_profile::{Config, Profile};
use crate::settings::ClientSettings;
use crate::state::AppState;
use crate::store::{Store, prelude::*};
use crate::voice_cmd::{VoiceCmd, VoiceTx};

/// Settings first (saved when `persist`; a slider saves once it settles), then
/// the state, then the running voice.
pub(crate) fn apply(
    mut state: Store<AppState>,
    mut settings: Store<ClientSettings>,
    voice: &VoiceTx,
    config: Config,
    persist: bool,
) {
    let mut next = settings.peek().clone();
    config.apply_settings(&mut next);
    settings.set(next.clone());
    if persist {
        crate::settings::save(&next);
    }
    config.apply_state(&mut state.write());
    voice.send(VoiceCmd::ApplyMicrophone { config });
}

/// A profile button: its preset, or what calibration saved for this microphone and output.
pub(crate) fn chosen_profile(s: &AppState, settings: &ClientSettings, profile: Profile) -> Config {
    let mut next = Config::from_state(s).select_profile(profile, settings);
    if profile != Profile::Custom
        && let Ok(context) = crate::features::voice::microphone_context(s)
        && let Some(saved) = settings.mic_calibrations.iter().rev().find(|saved| {
            saved.version == 1
                && saved.context == context
                && saved.config.processing.profile == profile
        })
    {
        next = saved.config;
    }
    next
}

/// Another microphone is a custom profile: what suited the last one may not suit it.
pub(crate) fn select_input(
    mut state: Store<AppState>,
    mut settings: Store<ClientSettings>,
    voice: &VoiceTx,
    input: Option<String>,
) {
    let mut next = settings.peek().clone();
    next.selected_input_device = input.clone();
    let mut mic = Config::from_state(&state.peek());
    mic.processing.profile = Profile::Custom;
    mic.apply_settings(&mut next);
    settings.set(next.clone());
    crate::settings::save(&next);
    {
        let mut current = state.write();
        current.selected_input_device = input.clone();
        mic.apply_state(&mut current);
    }
    voice.send(VoiceCmd::ApplyMicrophone { config: mic });
    voice.send(VoiceCmd::SetDevices {
        input,
        output: None,
    });
}

/// Another output resets echo handling to the speakers' default.
pub(crate) fn select_output(
    mut state: Store<AppState>,
    mut settings: Store<ClientSettings>,
    voice: &VoiceTx,
    output: Option<String>,
) {
    let mut next = settings.read().clone();
    next.selected_output_device = output.clone();
    let mic = (next.selected_output_device != settings.peek().selected_output_device)
        .then(|| Config::from_state(&state.peek()).for_new_output());
    if let Some(config) = mic {
        config.apply_settings(&mut next);
    }
    settings.set(next.clone());
    crate::settings::save(&next);

    let mut s = state.write();
    s.selected_output_device = output;
    if let Some(config) = mic {
        config.apply_state(&mut s);
        voice.send(VoiceCmd::ApplyMicrophone { config });
    }
    voice.send(VoiceCmd::SetDevices {
        input: None,
        output: s.selected_output_device.clone(),
    });
}

pub(crate) fn set_bitrate(
    mut state: Store<AppState>,
    mut settings: Store<ClientSettings>,
    voice: &VoiceTx,
    kbps: u32,
) {
    let kbps = crate::settings::normalize_voice_bitrate(kbps);
    let mut next = settings.peek().clone();
    next.voice_bitrate_kbps = kbps;
    settings.set(next.clone());
    crate::settings::save(&next);
    state.write().voice_bitrate_kbps = kbps;
    voice.send(VoiceCmd::SetVoiceBitrate { kbps });
}

pub(crate) fn set_bypass(
    mut state: Store<AppState>,
    mut settings: Store<ClientSettings>,
    voice: &VoiceTx,
    enabled: bool,
) {
    let mut next = settings.peek().clone();
    next.bypass_system_audio_processing = enabled;
    settings.set(next.clone());
    crate::settings::save(&next);
    state.write().bypass_system_audio_processing = enabled;
    voice.send(VoiceCmd::SetBypassSystemProcessing { enabled });
}

pub(crate) fn retry_denoise(mut state: Store<AppState>, voice: &VoiceTx) {
    {
        let mut s = state.write();
        s.denoise_fallback = None;
        s.denoise_retry = s.denoise_retry.wrapping_add(1);
    }
    voice.send(VoiceCmd::RetryNoiseCancellation);
}

/// Only what I hear; saved once the slider settles.
pub(crate) fn set_soundboard_volume(
    mut state: Store<AppState>,
    mut settings: Store<ClientSettings>,
    voice: &VoiceTx,
    percent: u32,
) {
    let percent = percent.min(100);
    state.write().soundboard_volume = percent;
    settings.write().soundboard_volume = percent as u8;
    voice.send(VoiceCmd::SetSoundboardVolume { percent });
}

/// A voice or DM call still dialling: the devices hold until it settles.
pub(crate) fn reconnecting(s: &AppState) -> bool {
    s.voice.phase() == crate::state::VoicePhase::Connecting
        || s.dm_call.as_ref().is_some_and(|c| {
            matches!(
                c.phase,
                crate::features::dm_call_view::Phase::Connecting
                    | crate::features::dm_call_view::Phase::Reconnecting
            )
        })
}

/// The devices actually open, while something holds them; `fallback` is the
/// microphone used in place of an unavailable chosen one.
pub(crate) struct InUse {
    pub(crate) active: bool,
    pub(crate) input: Option<String>,
    pub(crate) output: Option<String>,
    pub(crate) fallback: Option<String>,
}

pub(crate) fn in_use(current: &AppState) -> InUse {
    let active = current.mic_test_active
        || current.voice.phase() == crate::state::VoicePhase::Connected
        || current
            .dm_call
            .as_ref()
            .is_some_and(|c| c.phase == crate::features::dm_call_view::Phase::Connected);
    let input = current.active_input_device.clone().filter(|_| active);
    let output = current.active_output_device.clone().filter(|_| active);
    let fallback = input
        .as_ref()
        .filter(|actual| {
            current
                .selected_input_device
                .as_ref()
                .is_some_and(|wanted| wanted != *actual)
        })
        .cloned();
    InUse {
        active,
        input,
        output: output.or_else(|| current.selected_output_device.clone()),
        fallback,
    }
}
