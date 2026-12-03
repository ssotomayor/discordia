//! Screen-capture settings and the share bodies `ScreenShareBridge` runs, without the webview.

use crate::settings::ClientSettings;
use crate::state::AppState;
use crate::store::{Store, prelude::*};
use crate::voice_cmd::{VoiceCmd, VoiceTx};

pub const QUALITY_PRESETS: &[(&str, &str, &str)] = &[
    (
        "720",
        "720p — 30 FPS",
        "Lower upload and processing requirements",
    ),
    (
        "4k",
        "4K — 2160p30",
        "Maximum detail; needs very strong upload",
    ),
    (
        "smooth",
        "Smooth — 1080p60",
        "Video and animation: stays fluid, softens when busy",
    ),
    (
        "balanced",
        "Balanced — 1080p30",
        "Good default for most sharing",
    ),
    (
        "crisp",
        "Crisp — 1080p15",
        "Sharpest text; drops frames when the screen is busy",
    ),
    (
        "ultra",
        "Ultra — 1440p60",
        "High detail; needs strong upload",
    ),
];

pub(crate) fn quality_preset(id: &str) -> (u32, u32, u32, u32, &'static str, &'static str) {
    let (width, height, fps, hint, degradation) = match id {
        "720" => (1280, 720, 30, "motion", "balanced"),
        "4k" => (3840, 2160, 30, "detail", "maintain-resolution"),
        "smooth" => (1920, 1080, 60, "motion", "maintain-framerate"),
        "crisp" => (1920, 1080, 15, "detail", "maintain-resolution"),
        "ultra" => (2560, 1440, 60, "detail", "balanced"),
        _ => (1920, 1080, 30, "motion", "balanced"),
    };
    (
        width,
        height,
        fps,
        upload_budget(height, fps),
        hint,
        degradation,
    )
}

fn upload_budget(height: u32, fps: u32) -> u32 {
    match (height, fps) {
        (720, _) => 8_000_000,
        (1440, 60) => 34_000_000,
        (1440, _) => 21_000_000,
        (2160, 60) => 50_000_000,
        (2160, _) => 42_000_000,
        (_, 60) => 17_000_000,
        _ => 14_000_000,
    }
}

pub fn native_settings(quality: &str) -> crate::sysvideo::Settings {
    let (width, height, fps, bitrate, _hint, degradation) = quality_preset(quality);
    crate::sysvideo::Settings {
        width,
        height,
        fps,
        max_bitrate: bitrate as u64,
        adaptive_quality: false,
        priority: match degradation {
            "maintain-framerate" => crate::sysvideo::Priority::Motion,
            "maintain-resolution" => crate::sysvideo::Priority::Detail,
            _ => crate::sysvideo::Priority::Balanced,
        },
        codec: crate::sysvideo::Codec::default(),
        encoder: crate::sysvideo::Encoder::Auto,
        gpu_preprocessing: true,
    }
}

pub fn screen_quality_supported(id: &str) -> bool {
    !cfg!(target_os = "android") || matches!(id, "720" | "balanced" | "crisp")
}

pub fn quality_for_platform(saved: &str) -> &str {
    if screen_quality_supported(saved) {
        saved
    } else {
        "balanced"
    }
}

pub(crate) fn selected_capture_settings(
    settings: &crate::settings::ClientSettings,
) -> crate::sysvideo::Settings {
    let mut capture = native_settings(quality_for_platform(&settings.screenshare_quality));
    capture.codec = settings.screenshare_codec;
    capture.encoder = settings.screenshare_encoder;
    capture.gpu_preprocessing = settings.screenshare_gpu_preprocessing;
    capture.adaptive_quality = settings.screenshare_adaptive_quality;
    if let Some(fps @ (15 | 30 | 60)) = settings.screenshare_fps {
        capture.fps = fps;
    }
    capture.max_bitrate = u64::from(upload_budget(capture.height, capture.fps));
    if capture.fps == 60 && capture.priority == crate::sysvideo::Priority::Balanced {
        capture.priority = crate::sysvideo::Priority::Motion;
    }
    #[cfg(target_os = "android")]
    {
        capture = crate::sysvideo::mobile_budget::limit_settings(capture);
    }
    #[cfg(target_os = "ios")]
    mobile_capture_budget(&mut capture);
    capture
}

// iOS retains the conservative capture ceiling until its native cost is measured.
#[cfg(target_os = "ios")]
fn mobile_capture_budget(capture: &mut crate::sysvideo::Settings) {
    let scale = (1280.0 / capture.width.max(1) as f64)
        .min(720.0 / capture.height.max(1) as f64)
        .min(1.0);
    capture.width = ((capture.width as f64 * scale) as u32).max(2);
    capture.height = ((capture.height as f64 * scale) as u32).max(2);
    capture.fps = capture.fps.min(30);
    capture.max_bitrate = u64::from(upload_budget(capture.height, capture.fps));
}

pub(crate) type ScreenBridgeState = (
    u64,
    Option<(String, String)>,
    bool,
    bool,
    Option<(String, String)>,
    Option<crate::sysvideo::Target>,
    crate::sysvideo::Settings,
);

pub(crate) fn capture_settings_for_session(
    previous: Option<&ScreenBridgeState>,
    epoch: u64,
    room: &Option<(String, String)>,
    target: Option<crate::sysvideo::Target>,
    selected: crate::sysvideo::Settings,
) -> crate::sysvideo::Settings {
    // Preferences apply to the next capture, never restart a live publication.
    if let Some(previous) = previous
        && previous.0 == epoch
        && previous.4.is_some()
        && previous
            .4
            .as_ref()
            .zip(room.as_ref())
            .is_some_and(|(old, next)| crate::media_tokens::same_room(old, next))
        && previous.5 == target
    {
        previous.6
    } else {
        selected
    }
}

pub(crate) fn announce(
    announced: Option<crate::protocol::Id>,
    (live, channel): (bool, Option<crate::protocol::Id>),
    gateway: &crate::state::GatewayTx,
) -> Option<crate::protocol::Id> {
    let (next, message) = crate::local_share::announce(announced, live, channel);
    if let Some(message) = message {
        gateway.send(message);
    }
    next
}

/// Hands the voice service the native share and stream-audio rooms; `Some` is
/// what was sent, for the next call's `last`.
pub(crate) fn reconcile(
    state: Store<AppState>,
    settings: Store<ClientSettings>,
    last: Option<&ScreenBridgeState>,
    voice: &VoiceTx,
) -> Option<ScreenBridgeState> {
    let s = state.read();
    let self_pk = s.self_user.as_ref().map(|u| u.pubkey.as_str());
    let others_sharing = s
        .voice
        .channel_id()
        .and_then(|cid| s.screen_shares.get(&cid))
        .is_some_and(|sharers| sharers.iter().any(|pk| Some(pk.as_str()) != self_pk));
    let want = if others_sharing {
        s.screen_audio_token.clone()
    } else {
        None
    };
    let publish_system = s.screen_share.system_audio();
    let epoch = s.voice_session_epoch;
    let joined = s.screen_audio_joined;
    let target = s.screen_share.native_target();
    let want_video = match (crate::sysvideo::supported(), target) {
        (true, Some(_)) => s.screen_video_token.clone(),
        _ => None,
    };
    drop(s);
    let capture_settings = capture_settings_for_session(
        last,
        epoch,
        &want_video,
        target,
        selected_capture_settings(&settings.read()),
    );

    let now = (
        epoch,
        want,
        publish_system,
        joined,
        want_video,
        target,
        capture_settings,
    );
    if last == Some(&now) {
        return None;
    }
    voice.send(VoiceCmd::SetScreenAudio {
        room: now.1.clone(),
    });
    #[cfg(target_os = "android")]
    voice.send(VoiceCmd::SetScreenVideo {
        room: now.4.clone(),
        target: target.unwrap_or(crate::sysvideo::Target::Display(0)),
        settings: capture_settings,
    });
    voice.send(VoiceCmd::SetSystemAudio {
        enabled: now.2 && (!cfg!(target_os = "android") || now.4.is_some()),
        target,
    });
    #[cfg(not(target_os = "android"))]
    voice.send(VoiceCmd::SetScreenVideo {
        room: now.4.clone(),
        target: target.unwrap_or(crate::sysvideo::Target::Display(0)),
        settings: capture_settings,
    });
    Some(now)
}

/// The stream volumes to apply, or `None` when the last ones still hold.
pub(crate) fn stream_gains(
    state: Store<AppState>,
    last: &[(String, f32)],
    last_epoch: Option<u64>,
) -> Option<(Vec<(String, f32)>, u64)> {
    let s = state.read();
    let epoch = s.voice_session_epoch;
    let desired = crate::stream_audio::playback_gains(&s, last);
    drop(s);
    if last == desired.as_slice() && last_epoch == Some(epoch) {
        return None;
    }
    Some((desired, epoch))
}

pub(crate) fn apply_stream_gains(
    watched: &std::collections::HashSet<String>,
    desired: &[(String, f32)],
    playback: &crate::features::voice::StreamPlaybackControls,
    voice: &VoiceTx,
) {
    crate::dlog!(
        "watch gains changed watched={:?} gains={:?}",
        watched,
        desired
            .iter()
            .map(|(p, g)| (&p[..p.len().min(8)], g))
            .collect::<Vec<_>>()
    );
    playback.apply(desired);
    for (pk, gain) in desired.iter() {
        voice.send(VoiceCmd::SetStreamVolume {
            pubkey: pk.clone(),
            gain: *gain,
        });
    }
}

fn native_audio_mode() -> &'static str {
    match crate::sysaudio::scope() {
        crate::sysaudio::NativeScope::Always => "always",
        crate::sysaudio::NativeScope::MonitorOnly => "monitor",
        crate::sysaudio::NativeScope::Never => "never",
    }
}

pub(crate) fn js_str(s: &str) -> String {
    serde_json::to_string(s).unwrap_or_else(|_| "\"\"".into())
}

pub fn share_js(on: bool, quality: &str, audio: bool) -> String {
    if !on {
        return "window.dxScreen.stopShare();".into();
    }
    let (w, h, fps, bitrate, hint, degradation) = quality_preset(quality);
    let mode = native_audio_mode();
    let (hint, degradation, mode) = (js_str(hint), js_str(degradation), js_str(mode));
    format!(
        "window.dxScreen.requestAndStartShare({{width:{w},height:{h},fps:{fps},\
         bitrate:{bitrate},hint:{hint},degradation:{degradation},audio:{audio},nativeAudio:{mode}}});"
    )
}

pub(crate) fn screen_connection_target(
    s: &crate::state::AppState,
) -> Option<super::video_lifecycle::Target> {
    let channel = s.voice.channel_id()?;
    let needed = !crate::sysvideo::supported()
        || s.screen_share.is_live()
        || !s.screen_viewing.is_empty()
        || s.camera.wanted()
        || s.voice_states
            .iter()
            .any(|v| v.channel_id == Some(channel) && v.camera_on);
    if !needed {
        return None;
    }
    s.screen_token
        .as_ref()
        .map(|(url, token)| super::video_lifecycle::Target {
            url: url.clone(),
            token: token.clone(),
            voice_epoch: s.voice_session_epoch,
            ice_servers: s.ice_servers.clone(),
        })
}

pub(crate) fn choose_source(
    mut state: Store<AppState>,
    settings: Store<ClientSettings>,
    target: crate::sysvideo::Target,
) {
    let audio = settings.read().screenshare_audio && crate::sysaudio::supported_for(Some(target));
    state
        .write()
        .screen_share
        .on(crate::local_share::ShareEvent::Chosen { target, audio });
}

#[cfg(any(target_os = "android", test))]
fn screen_consent_matches(
    call: (crate::protocol::Id, u32),
    channel: Option<crate::protocol::Id>,
    route: u32,
) -> bool {
    channel == Some(call.0) && route == call.1
}

pub fn open_screen_picker(state: Store<AppState>, settings: Store<ClientSettings>) {
    // Android's consent dialog is the picker: one screen, and no thumbnail can
    // be taken without starting the projection. It is asked for first, so the
    // share only reads as live once the person agreed.
    #[cfg(target_os = "android")]
    {
        crate::service_task::spawn(async move {
            let mut state = state;
            let call = {
                let current = state.peek();
                let Some(channel) = current.server_voice_channel() else {
                    return;
                };
                (channel, current.voice_route_revision)
            };
            if let Err(error) = crate::android::request_screen_capture().await {
                state.write().error_toast = Some(format!("Couldn't share your screen: {error}"));
                return;
            }
            {
                let current = state.peek();
                if !screen_consent_matches(
                    call,
                    current.server_voice_channel(),
                    current.voice_route_revision,
                ) {
                    return;
                }
            }
            choose_source(state, settings, crate::sysvideo::Target::AndroidScreen);
        });
    }
    #[cfg(not(target_os = "android"))]
    {
        let _ = settings;
        let mut state = state;
        state
            .write()
            .screen_share
            .on(crate::local_share::ShareEvent::PickerOpened);
        if !crate::sysvideo::supported() {
            return;
        }
        crate::service_task::spawn(async move {
            let found = tokio::task::spawn_blocking(crate::sysvideo::sources)
                .await
                .unwrap_or_else(|e| Err(format!("listing screens failed: {e}")));
            let listed = crate::local_share::ShareEvent::SourcesListed(found);
            if state.peek().screen_share.clone().on(listed.clone()) {
                state.write().screen_share.on(listed);
            }
        });
    }
}

/// The voice bar's share button: a native capture opens the picker, the webview's asks the page.
pub(crate) fn press_share(
    mut state: Store<AppState>,
    settings: Store<ClientSettings>,
    sharing: bool,
) {
    let now = !sharing;
    if !now {
        state
            .write()
            .screen_share
            .on(crate::local_share::ShareEvent::Stopped);
    }

    if crate::sysvideo::supported() {
        if now && state.peek().screen_video_token.is_none() {
            state.write().error_toast = Some(
                "This server is too old to accept a natively \
                 captured screen share."
                    .into(),
            );
        } else if now {
            open_screen_picker(state, settings);
        }
    } else if now {
        let quality = settings.read().screenshare_quality.clone();
        let audio = settings.read().screenshare_audio;
        crate::ports::webview_js(&share_js(true, &quality, audio));
    } else {
        crate::ports::webview_js(&share_js(false, "", true));
    }
}

pub(crate) fn set_quality(mut settings: Store<ClientSettings>, quality: String) {
    let mut next = settings.read().clone();
    next.screenshare_quality = quality;
    next.screenshare_fps = None;
    settings.set(next.clone());
    crate::settings::save(&next);
}

pub(crate) fn set_share_audio(mut settings: Store<ClientSettings>, on: bool) {
    let mut next = settings.read().clone();
    next.screenshare_audio = on;
    settings.set(next.clone());
    crate::settings::save(&next);
}

pub(crate) fn set_adaptive_quality(mut settings: Store<ClientSettings>, on: bool) {
    let mut next = settings.read().clone();
    next.screenshare_adaptive_quality = on;
    settings.set(next.clone());
    crate::settings::save(&next);
}

#[cfg(test)]
mod tests {
    #[test]
    fn live_capture_keeps_all_preferences_until_the_next_share() {
        use crate::sysvideo::{Codec, Encoder, Target};
        let original =
            super::selected_capture_settings(&crate::settings::ClientSettings::default());
        let selected = crate::sysvideo::Settings {
            width: 2560,
            height: 1440,
            fps: 30,
            max_bitrate: original.max_bitrate + 1,
            adaptive_quality: !original.adaptive_quality,
            priority: crate::sysvideo::Priority::Detail,
            codec: Codec::Vp8,
            encoder: Encoder::Cpu,
            gpu_preprocessing: !original.gpu_preprocessing,
        };
        use base64::Engine as _;
        let jwt = |exp| {
            format!("e30.{}.signature", base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(
            serde_json::json!({"exp":exp,"iss":"issuer","sub":"me#video","video":{"room":"screen-one"}}).to_string()))
        };
        let room = Some(("url".into(), jwt(100)));
        let target = Some(Target::Display(0));
        let previous = (1, None, true, true, room.clone(), target, original);
        let retained =
            super::capture_settings_for_session(Some(&previous), 1, &room, target, selected);
        assert_eq!(retained, original);
        let renewed = Some(("url".into(), jwt(1000)));
        assert_eq!(
            super::capture_settings_for_session(Some(&previous), 1, &renewed, target, selected),
            original
        );
        assert_eq!(
            (1, None, true, true, room.clone(), target, retained),
            previous
        );
        for (epoch, next_room, next_target) in [
            (2, room.clone(), target),
            (1, Some(("url".into(), "new-token".into())), target),
            (1, room.clone(), Some(Target::Display(1))),
            (1, None, target),
        ] {
            assert_eq!(
                super::capture_settings_for_session(
                    Some(&previous),
                    epoch,
                    &next_room,
                    next_target,
                    selected,
                ),
                selected
            );
        }
        let stopped = (1, None, false, false, None, target, original);
        assert_eq!(
            super::capture_settings_for_session(Some(&stopped), 1, &room, target, selected,),
            selected
        );
        assert_eq!(
            super::capture_settings_for_session(None, 1, &room, target, selected,),
            selected
        );
    }

    #[test]
    fn screen_preparation_mode_does_not_change_encoder_resolution_or_fps() {
        let original =
            super::selected_capture_settings(&crate::settings::ClientSettings::default());
        for enabled in [true, false] {
            let preferences = crate::settings::ClientSettings {
                screenshare_encoder: crate::sysvideo::Encoder::Gpu,
                screenshare_gpu_preprocessing: enabled,
                ..Default::default()
            };
            let capture = super::selected_capture_settings(&preferences);
            assert_eq!(capture.gpu_preprocessing, enabled);
            assert_eq!(capture.encoder, crate::sysvideo::Encoder::Gpu);
            assert_eq!(
                (capture.width, capture.height, capture.fps),
                (original.width, original.height, original.fps)
            );
        }
    }

    #[test]
    fn native_sixty_fps_selection_prioritizes_motion_and_preserves_codec() {
        let mut settings = crate::settings::ClientSettings {
            screenshare_quality: "balanced".into(),
            screenshare_fps: Some(60),
            screenshare_codec: crate::sysvideo::Codec::Vp8,
            ..Default::default()
        };
        let capture = super::selected_capture_settings(&settings);
        assert_eq!(capture.priority, crate::sysvideo::Priority::Motion);
        assert_eq!(capture.codec, crate::sysvideo::Codec::Vp8);
        settings.screenshare_quality = "crisp".into();
        assert_eq!(
            super::selected_capture_settings(&settings).priority,
            crate::sysvideo::Priority::Detail
        );
    }

    #[test]
    fn screen_consent_survives_media_setup_but_not_a_changed_call() {
        let channel = crate::protocol::Id::new_v4();
        let call = (channel, 7);
        assert!(super::screen_consent_matches(call, Some(channel), 7));
        assert!(!super::screen_consent_matches(call, None, 7));
        assert!(!super::screen_consent_matches(
            call,
            Some(crate::protocol::Id::new_v4()),
            7
        ));
        assert!(!super::screen_consent_matches(call, Some(channel), 8));
    }
    #[test]
    fn voice_only_join_keeps_video_idle_until_capture_or_viewing_needs_it() {
        let mut state = crate::state::AppState::empty();
        let channel = uuid::Uuid::new_v4();
        state.voice.force_channel(Some(channel));
        state.screen_token = Some(("wss://video.invalid".into(), "token".into()));
        if !crate::sysvideo::supported() {
            assert!(super::screen_connection_target(&state).is_some());
            return;
        }
        assert!(super::screen_connection_target(&state).is_none());
        state.screen_viewing.watch("publisher");
        assert!(super::screen_connection_target(&state).is_some());
        state.screen_viewing.clear();
        assert!(super::screen_connection_target(&state).is_none());
        state.screen_share.on(crate::state::ShareEvent::Chosen {
            target: crate::sysvideo::Target::Display(0),
            audio: false,
        });
        assert!(super::screen_connection_target(&state).is_some());
        state.screen_share.on(crate::state::ShareEvent::Stopped);
        let _ = state.camera.on(crate::state::CameraEvent::StartRequested);
        assert!(super::screen_connection_target(&state).is_some());
        let _ = state.camera.on(crate::state::CameraEvent::Started);
        assert!(super::screen_connection_target(&state).is_some());
        let _ = state.camera.on(crate::state::CameraEvent::Released);
        let peer = crate::protocol::VoiceState {
            user_pubkey: "peer".into(),
            guild_id: uuid::Uuid::new_v4(),
            channel_id: Some(channel),
            camera_on: true,
            muted: false,
            deafened: false,
            speaking: false,
            screen_sharing: false,
            screen_watching: Vec::new(),
            camera_watching: Vec::new(),
        };
        state.voice_states.push(peer);
        assert!(super::screen_connection_target(&state).is_some());
        state.voice_states[0].channel_id = Some(uuid::Uuid::new_v4());
        assert!(super::screen_connection_target(&state).is_none());
        state.voice.force_channel(None);
        let _ = state.camera.on(crate::state::CameraEvent::Started);
        assert!(super::screen_connection_target(&state).is_none());
    }
}
