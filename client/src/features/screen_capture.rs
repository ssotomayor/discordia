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
}
