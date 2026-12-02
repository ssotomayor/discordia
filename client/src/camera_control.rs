//! What the camera's controls do, without the webview: the toggle, the device and
//! its quality, and the native publisher's room, shared by the Dioxus bridge and the FFI.

#[cfg(any(target_os = "android", target_os = "windows"))]
use crate::camera_quality::CameraQuality;
use crate::settings::ClientSettings;
use crate::state::{AppState, CameraDevice, CameraEvent, GatewayTx};
use crate::store::{Store, prelude::*};

pub(crate) fn start_camera_js(
    device_id: Option<&str>,
    w: u32,
    h: u32,
    fps: u32,
    bitrate: u32,
) -> String {
    let dev = serde_json::to_string(&device_id).unwrap_or_else(|_| "null".into());
    format!(
        "window.dxScreen.startCamera({{deviceId:{dev},width:{w},height:{h},\
         fps:{fps},bitrate:{bitrate}}});"
    )
}

pub(crate) fn stop_camera_js() -> String {
    "window.dxScreen.stopCamera();".into()
}

#[cfg(not(any(target_os = "android", target_os = "windows")))]
pub fn list_cameras_js() -> String {
    "window.dxScreen.listCameras();".into()
}

/// The label fallback is not belt-and-braces: a deviceId is origin-salted and
/// can change between launches, so the label is often the only match left.
pub(crate) fn resolve_device(
    available: &[CameraDevice],
    saved_id: Option<&str>,
    saved_label: Option<&str>,
) -> Option<String> {
    if let Some(id) = saved_id
        && available.iter().any(|d| d.id == id)
    {
        return Some(id.to_string());
    }
    if let Some(label) = saved_label.filter(|l| !l.is_empty()) {
        return available
            .iter()
            .find(|d| d.label == label)
            .map(|d| d.id.clone());
    }
    None
}

pub(crate) fn camera_event(
    mut state: Store<AppState>,
    gateway: &GatewayTx,
    event: CameraEvent,
) -> bool {
    let followup = state.write().camera.on(event);
    if let Some(message) = followup.server() {
        gateway.send(message);
    }
    followup.changed
}

/// Stopping tells the server here, not when the webview reports the track
/// ended: that report arrives after the camera is already off, and never
/// comes at all for a camera that had not reached the room yet.
pub fn toggle_camera(
    state: Store<AppState>,
    settings: Store<ClientSettings>,
    gateway: &GatewayTx,
    on: bool,
) {
    if !on {
        camera_event(state, gateway, CameraEvent::Stopped);
        if !crate::syscamera::supported() {
            crate::ports::webview_js(&stop_camera_js());
        }
        return;
    }
    let device = {
        let s = state.read();
        let cfg = settings.read();
        resolve_device(
            &s.available_cameras,
            cfg.camera_device_id.as_deref(),
            cfg.camera_device_label.as_deref(),
        )
    };
    camera_event(state, gateway, CameraEvent::StartRequested);
    if crate::syscamera::supported() {
        // The webview cannot capture until the app holds the permission, and
        // asking it there surfaces as a bare denial.
        #[cfg(target_os = "android")]
        if !crate::android::camera_permission_granted() {
            let gateway = gateway.clone();
            crate::service_task::spawn(async move {
                let mut state = state;
                if let Err(error) = crate::android::prepare_camera().await {
                    camera_event(state, &gateway, CameraEvent::Failed);
                    state.write().error_toast = Some(error);
                    return;
                }
                toggle_camera(state, settings, &gateway, true);
            });
        }
        return;
    }
    start_browser_camera(settings, device);
}

fn start_browser_camera(settings: Store<ClientSettings>, device: Option<String>) {
    let quality = settings.read().camera_quality.normalized();
    crate::ports::webview_js(&start_camera_js(
        device.as_deref(),
        quality.width(),
        quality.height,
        quality.fps,
        quality.bitrate(),
    ));
}

pub fn refresh_cameras(state: Store<AppState>) {
    #[cfg(any(target_os = "android", target_os = "windows"))]
    crate::service_task::spawn(async move {
        let mut state = state;
        match tokio::task::spawn_blocking(crate::syscamera::devices).await {
            Ok(Ok(devices)) => state.write().available_cameras = devices,
            result => eprintln!("[camera] device enumeration failed: {result:?}"),
        }
    });
    #[cfg(not(any(target_os = "android", target_os = "windows")))]
    {
        let _ = state;
        crate::ports::webview_js(&list_cameras_js());
    }
}

/// The settings' camera picker: a live camera restarts on the new device.
pub(crate) fn select_device(
    state: Store<AppState>,
    mut settings: Store<ClientSettings>,
    gateway: &GatewayTx,
    val: String,
) {
    let mut next = settings.read().clone();
    next.camera_device_id = (!val.is_empty()).then(|| val.clone());
    next.camera_device_label = state
        .read()
        .available_cameras
        .iter()
        .find(|d| d.id == val)
        .map(|d| d.label.clone())
        .filter(|l| !l.is_empty());
    settings.set(next.clone());
    crate::settings::save(&next);
    if state.read().camera.is_on() {
        toggle_camera(state, settings, gateway, false);
        toggle_camera(state, settings, gateway, true);
    }
}

pub(crate) type SetupCall = (Option<crate::protocol::Id>, u32);

pub(crate) fn setup_call(s: &AppState) -> SetupCall {
    (s.voice.channel_id(), s.voice_route_revision)
}

pub(crate) fn finish_setup(state: &mut AppState, call: SetupCall) -> bool {
    // Connecting voice advances the media epoch without changing the call being configured.
    let start =
        state.camera.setup_open() && (state.voice.channel_id(), state.voice_route_revision) == call;
    let _ = state.camera.on(CameraEvent::SetupClosed);
    start
}

/// The setup dialog's Start, once its preview let the camera go.
pub(crate) fn start_from_setup(
    mut state: Store<AppState>,
    mut settings: Store<ClientSettings>,
    gateway: &GatewayTx,
    call: SetupCall,
    selected: String,
    quality: crate::camera_quality::CameraQuality,
) {
    if !finish_setup(&mut state.write(), call) {
        return;
    }
    let mut next = settings.read().clone();
    next.camera_quality = quality.normalized();
    next.camera_device_label = state
        .read()
        .available_cameras
        .iter()
        .find(|c| c.id == selected)
        .map(|c| c.label.clone());
    next.camera_device_id = (!selected.is_empty()).then_some(selected);
    crate::settings::save(&next);
    settings.set(next);
    toggle_camera(state, settings, gateway, true);
}

/// What the native publisher was last handed: the call, its video room, the device and quality.
#[cfg(any(target_os = "android", target_os = "windows"))]
pub(crate) type NativeCamera = (u64, Option<(String, String)>, Option<String>, CameraQuality);

/// `NativeCameraBridge`'s effect: hands the voice service the camera's room
/// once per change; `Some` is what was sent, for the next call's `last`.
#[cfg(any(target_os = "android", target_os = "windows"))]
pub(crate) fn sync_native_camera(
    state: Store<AppState>,
    settings: Store<ClientSettings>,
    last: Option<&NativeCamera>,
    voice: &crate::voice_cmd::VoiceTx,
    gateway: &GatewayTx,
) -> Option<NativeCamera> {
    let s = state.read();
    let cfg = settings.read();
    let wanted = s.camera.wanted();
    let room = (wanted && s.voice.channel_id().is_some())
        .then(|| s.screen_video_token.clone())
        .flatten();
    let device = resolve_device(
        &s.available_cameras,
        cfg.camera_device_id.as_deref(),
        cfg.camera_device_label.as_deref(),
    );
    let now = (
        s.voice_session_epoch,
        room,
        device,
        cfg.camera_quality.normalized(),
    );
    drop(cfg);
    drop(s);
    if last == Some(&now) {
        return None;
    }
    voice.send(crate::voice_cmd::VoiceCmd::SetCamera {
        room: now.1.clone(),
        device: now.2.clone(),
        settings,
        gateway: gateway.clone(),
    });
    Some(now)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn first_voice_connection_during_preview_does_not_cancel_camera_start() {
        let mut state = crate::state::AppState::empty();
        state.voice.force_channel(Some(uuid::Uuid::from_u128(7)));
        let _ = state.camera.on(CameraEvent::SetupOpened);
        let call = (state.voice.channel_id(), state.voice_route_revision);
        state.voice.force_phase(crate::state::VoicePhase::Connected);
        state.voice_session_epoch += 1;
        assert!(finish_setup(&mut state, call));
        assert!(!state.camera.setup_open());
        assert!(!state.camera.wanted());
    }

    #[test]
    fn changed_call_closes_setup_instead_of_leaving_starting_frozen() {
        let original = uuid::Uuid::from_u128(7);
        for (channel, route) in [
            (Some(uuid::Uuid::from_u128(8)), 1),
            (Some(original), 2),
            (None, 1),
        ] {
            let mut state = crate::state::AppState::empty();
            let _ = state.camera.on(CameraEvent::SetupOpened);
            state.voice.force_channel(channel);
            state.voice_route_revision = route;
            assert!(!finish_setup(&mut state, (Some(original), 1)));
            assert!(!state.camera.setup_open());
            assert!(!state.camera.wanted());
        }
    }
}
