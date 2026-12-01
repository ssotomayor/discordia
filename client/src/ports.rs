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

static WEBVIEW_JS: OnceLock<fn(&str)> = OnceLock::new();
static SOUND: OnceLock<fn(&str)> = OnceLock::new();
static ACTIVITY: OnceLock<fn(Inbound)> = OnceLock::new();

pub(crate) struct Ports {
    pub webview_js: fn(&str),
    pub sound: fn(&str),
    pub activity: fn(Inbound),
}

pub(crate) fn register(ports: Ports) {
    let _ = WEBVIEW_JS.set(ports.webview_js);
    let _ = SOUND.set(ports.sound);
    let _ = ACTIVITY.set(ports.activity);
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
