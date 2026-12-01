use std::future::Future;
use std::pin::Pin;
use std::sync::OnceLock;

use crate::protocol::{ActivityInstance, Id};

pub enum Inbound {
    Started(ActivityInstance),
    Event {
        instance_id: Id,
        from: String,
        data: String,
    },
}

pub(crate) type Stopped = Pin<Box<dyn Future<Output = Result<(), String>>>>;

static WEBVIEW_JS: OnceLock<fn(&str)> = OnceLock::new();
static ACTIVITY: OnceLock<fn(Inbound)> = OnceLock::new();
static STOP_WEBVIEW_MEDIA: OnceLock<fn() -> Stopped> = OnceLock::new();
#[cfg(any(target_os = "android", target_os = "windows"))]
static DM_NOTIFICATION: OnceLock<fn(crate::dm_alerts::Notice)> = OnceLock::new();

pub(crate) struct Ports {
    pub webview_js: fn(&str),
    pub activity: fn(Inbound),
    pub stop_webview_media: fn() -> Stopped,
    #[cfg(any(target_os = "android", target_os = "windows"))]
    pub dm_notification: fn(crate::dm_alerts::Notice),
}

pub(crate) fn register(ports: Ports) {
    let _ = WEBVIEW_JS.set(ports.webview_js);
    let _ = ACTIVITY.set(ports.activity);
    let _ = STOP_WEBVIEW_MEDIA.set(ports.stop_webview_media);
    #[cfg(any(target_os = "android", target_os = "windows"))]
    let _ = DM_NOTIFICATION.set(ports.dm_notification);
}

pub(crate) fn webview_js(js: &str) {
    if let Some(port) = WEBVIEW_JS.get() {
        port(js);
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

#[cfg(any(target_os = "android", target_os = "windows"))]
pub(crate) fn dm_notification(notice: crate::dm_alerts::Notice) {
    if let Some(port) = DM_NOTIFICATION.get() {
        port(notice);
    }
}
