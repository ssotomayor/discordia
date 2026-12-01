use std::future::Future;
use std::pin::Pin;
use std::sync::OnceLock;

use libwebrtc::peer_connection_factory::PeerConnectionFactory;

use crate::features::dm_call_actor::CallAudio;
use crate::protocol::{ActivityInstance, Id};
use crate::state::AppState;
use crate::store::Store;

pub enum Inbound {
    Started(ActivityInstance),
    Event {
        instance_id: Id,
        from: String,
        data: String,
    },
}

pub(crate) type Stopped = Pin<Box<dyn Future<Output = Result<(), String>>>>;
pub(crate) type CallAudioStart =
    fn(&PeerConnectionFactory, Store<AppState>) -> Result<Box<dyn CallAudio>, String>;

static WEBVIEW_JS: OnceLock<fn(&str)> = OnceLock::new();
static SOUND: OnceLock<fn(&str)> = OnceLock::new();
static ACTIVITY: OnceLock<fn(Inbound)> = OnceLock::new();
static STOP_WEBVIEW_MEDIA: OnceLock<fn() -> Stopped> = OnceLock::new();
static CALL_AUDIO: OnceLock<CallAudioStart> = OnceLock::new();
#[cfg(any(target_os = "android", target_os = "windows"))]
static DM_NOTIFICATION: OnceLock<fn(crate::dm_alerts::Notice)> = OnceLock::new();

pub(crate) struct Ports {
    pub webview_js: fn(&str),
    pub sound: fn(&str),
    pub activity: fn(Inbound),
    pub stop_webview_media: fn() -> Stopped,
    pub call_audio: CallAudioStart,
    #[cfg(any(target_os = "android", target_os = "windows"))]
    pub dm_notification: fn(crate::dm_alerts::Notice),
}

pub(crate) fn register(ports: Ports) {
    let _ = WEBVIEW_JS.set(ports.webview_js);
    let _ = SOUND.set(ports.sound);
    let _ = ACTIVITY.set(ports.activity);
    let _ = STOP_WEBVIEW_MEDIA.set(ports.stop_webview_media);
    let _ = CALL_AUDIO.set(ports.call_audio);
    #[cfg(any(target_os = "android", target_os = "windows"))]
    let _ = DM_NOTIFICATION.set(ports.dm_notification);
}

pub(crate) fn webview_js(js: &str) {
    if let Some(port) = WEBVIEW_JS.get() {
        port(js);
    }
}

pub(crate) fn sound(name: &str) {
    if let Some(port) = SOUND.get() {
        port(name);
    }
}

pub(crate) fn activity(msg: Inbound) {
    if let Some(port) = ACTIVITY.get() {
        port(msg);
    }
}

/// Resolves once the webview's voice media has stopped; at once with no webview.
pub(crate) fn stop_webview_media() -> Stopped {
    match STOP_WEBVIEW_MEDIA.get() {
        Some(port) => port(),
        None => Box::pin(async { Ok(()) }),
    }
}

pub(crate) fn call_audio(
    factory: &PeerConnectionFactory,
    state: Store<AppState>,
) -> Result<Box<dyn CallAudio>, String> {
    match CALL_AUDIO.get() {
        Some(port) => port(factory, state),
        None => Err("This build has no call audio.".into()),
    }
}

#[cfg(any(target_os = "android", target_os = "windows"))]
pub(crate) fn dm_notification(notice: crate::dm_alerts::Notice) {
    if let Some(port) = DM_NOTIFICATION.get() {
        port(notice);
    }
}
