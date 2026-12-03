use dioxus::prelude::*;
#[cfg(not(any(target_os = "android", target_os = "windows")))]
use serde_json::Value;

#[cfg(not(any(target_os = "android", target_os = "windows")))]
use crate::camera_control::{camera_event, list_cameras_js, stop_camera_js};
pub use crate::camera_control::{refresh_cameras, toggle_camera};
use crate::features::screenshare::{Drag, attach_js, detach_js};
#[cfg(not(any(target_os = "android", target_os = "windows")))]
use crate::state::{CameraDevice, CameraEvent};
use crate::state::{use_app_state, use_gateway};

#[path = "camera_setup.rs"]
mod setup;
pub use setup::CameraSourcePicker;

fn attach_local_camera_js(container: &str) -> String {
    let container = crate::features::screenshare::js_str(container);
    format!("window.dxScreen.attachLocalCamera({container});")
}

#[component]
pub fn CameraBridge() -> Element {
    #[cfg(any(target_os = "android", target_os = "windows"))]
    return rsx! { NativeCameraBridge {} };
    #[cfg(not(any(target_os = "android", target_os = "windows")))]
    rsx! { BrowserCameraBridge {} }
}

#[cfg(any(target_os = "android", target_os = "windows"))]
#[component]
fn NativeCameraBridge() -> Element {
    let mut state = use_app_state();
    let settings = use_context::<Signal<crate::settings::ClientSettings>>();
    let voice = crate::features::voice::use_voice_tx();
    let gateway = use_gateway();
    use_hook(|| refresh_cameras(state));
    use_effect(move || {
        state.write().camera_capture_available = true;
    });
    let mut last = use_signal(|| None::<crate::camera_control::NativeCamera>);
    use_effect(move || {
        let sent = crate::camera_control::sync_native_camera(
            state,
            settings,
            last.peek().as_ref(),
            &voice,
            &gateway,
        );
        if let Some(now) = sent {
            last.set(Some(now));
        }
    });
    rsx! { Fragment {} }
}

#[cfg(not(any(target_os = "android", target_os = "windows")))]
#[component]
fn BrowserCameraBridge() -> Element {
    let mut state = use_app_state();
    let mut settings = use_context::<Signal<crate::settings::ClientSettings>>();
    let gateway = use_gateway();

    use_future(move || {
        let mut s = state;
        async move {
            let mut eval = document::eval(
                "dioxus.send(!!(navigator && navigator.mediaDevices && navigator.mediaDevices.getUserMedia));",
            );
            match eval.recv::<bool>().await {
                Ok(v) => s.write().camera_capture_available = v,
                Err(e) => {
                    eprintln!("[camera] capture probe failed, assuming available: {e:?}");
                    s.write().camera_capture_available = true;
                }
            }
        }
    });

    use_hook(|| {
        let _ = document::eval(&list_cameras_js());
    });

    // Leaving, being moved or dropped from a call releases the camera itself,
    // whatever the screen room is doing: nothing a call started outlives it.
    let in_call = use_memo(move || state.read().voice.channel_id().is_some());
    use_effect(move || {
        if !in_call() {
            let _ = document::eval(&stop_camera_js());
        }
    });

    let mut had_token = use_signal(|| false);
    use_effect(move || {
        let has = state.read().screen_token.is_some();
        if has != *had_token.peek() {
            if !has {
                let mut w = state.write();
                let _ = w.camera.on(CameraEvent::Released);
                w.cameras_watching.clear();
            }
            had_token.set(has);
        }
    });

    let gateway_pump = gateway.clone();
    use_future(move || {
        let mut state = state;
        let gateway = gateway_pump.clone();
        async move {
            let bridge_js = r#"
            window.__dxfCameraSink = function (m) { try { dioxus.send(m); } catch (err) {} };
            if (!window.__dxfCameraWired) {
              window.__dxfCameraWired = true;
              var KINDS = ['camera-started','camera-ended','camera-denied','camera-error','camera-unavailable','camera-devices'];
              window.addEventListener('message', function (e) {
                var d = e.data;
                if (d && KINDS.indexOf(d.__dxf) !== -1 && window.__dxfCameraSink) {
                  window.__dxfCameraSink(d);
                }
              });
            }
            "#;
            let mut eval = document::eval(bridge_js);
            while let Ok(msg) = eval.recv::<Value>().await {
                match msg.get("__dxf").and_then(|v| v.as_str()) {
                    Some("camera-started") => {
                        // Persist what actually opened, not what was asked
                        // for, so a fallback is not saved as the choice.
                        let id = msg.get("deviceId").and_then(|v| v.as_str()).unwrap_or("");
                        let label = msg.get("label").and_then(|v| v.as_str()).unwrap_or("");
                        if !id.is_empty() {
                            let mut next = settings.read().clone();
                            next.camera_device_id = Some(id.to_string());
                            next.camera_device_label =
                                (!label.is_empty()).then(|| label.to_string());
                            settings.set(next.clone());
                            crate::settings::save(&next);
                        }
                        camera_event(state, &gateway, CameraEvent::Started);
                    }
                    Some("camera-ended") => {
                        camera_event(state, &gateway, CameraEvent::Ended);
                    }
                    Some("camera-denied") => {
                        camera_event(state, &gateway, CameraEvent::Failed);
                        state.write().error_toast = Some(
                            "Camera access was refused. On macOS, allow it under System \
                             Settings › Privacy & Security › Camera, then try again."
                                .into(),
                        );
                    }
                    Some("camera-error") => {
                        let detail = msg
                            .get("detail")
                            .and_then(|v| v.as_str())
                            .unwrap_or("unknown error");
                        eprintln!("[camera] start failed: {detail}");
                        camera_event(state, &gateway, CameraEvent::Failed);
                        state.write().error_toast =
                            Some(format!("Couldn't start your camera: {detail}"));
                    }
                    Some("camera-unavailable") => {
                        camera_event(state, &gateway, CameraEvent::Failed);
                        let mut w = state.write();
                        w.camera_capture_available = false;
                        w.error_toast = Some("This build's webview has no camera support.".into());
                    }
                    Some("camera-devices") => {
                        let devices: Vec<CameraDevice> = msg
                            .get("devices")
                            .and_then(|v| v.as_array())
                            .map(|arr| {
                                arr.iter()
                                    .filter_map(|d| {
                                        Some(CameraDevice {
                                            id: d.get("id")?.as_str()?.to_string(),
                                            label: d
                                                .get("label")
                                                .and_then(|v| v.as_str())
                                                .unwrap_or("")
                                                .to_string(),
                                        })
                                    })
                                    .collect()
                            })
                            .unwrap_or_default();
                        state.write().available_cameras = devices;
                    }
                    _ => {}
                }
            }
        }
    });

    rsx! { Fragment {} }
}

const SELF_CHROME: f64 = 32.0;

fn mirror_camera_preview(_cameras: &[crate::state::CameraDevice], _device: Option<&str>) -> bool {
    #[cfg(target_os = "android")]
    {
        _device
            .and_then(|id| _cameras.iter().find(|camera| camera.id == id))
            .or_else(|| _cameras.first())
            .is_some_and(|camera| camera.label == "Front camera")
    }
    #[cfg(not(target_os = "android"))]
    true
}

#[component]
pub fn CameraSelfPreview() -> Element {
    let state = use_app_state();
    let settings = use_context::<Signal<crate::settings::ClientSettings>>();
    let gateway = use_gateway();

    let mut px = use_signal(|| 968.0_f64);
    let mut py = use_signal(|| 280.0_f64);
    let mut pw = use_signal(|| 360.0_f64);
    let mut ph = use_signal(|| 360.0 * 9.0 / 16.0 + SELF_CHROME);
    let mut drag = use_signal(|| None::<Drag>);

    let on = use_memo(move || state.read().camera.is_on());
    let starting = use_memo(move || state.read().camera.is_starting());

    let mut last = use_signal(|| false);
    use_effect(move || {
        let v = on();
        if v != *last.peek() {
            if v {
                if crate::syscamera::supported() {
                    if let Some(user) = state.peek().self_user.as_ref() {
                        let _ = document::eval(&attach_js(&user.pubkey, "camera-self", "camera"));
                    }
                } else {
                    let _ = document::eval(&attach_local_camera_js("camera-self"));
                }
            } else if crate::syscamera::supported() {
                let _ = document::eval(&detach_js("camera-self"));
            }
            last.set(v);
        }
    });

    if !on() && !starting() {
        return rsx! { Fragment {} };
    }
    let mirror = mirror_camera_preview(
        &state.read().available_cameras,
        settings.read().camera_device_id.as_deref(),
    );

    rsx! {
        if drag().is_some() {
            div {
                class: "fixed inset-0 z-50",
                onmousemove: move |e| {
                    let c = e.client_coordinates();
                    match drag() {
                        Some(Drag::Move { dx, dy }) => { px.set(c.x - dx); py.set(c.y - dy); }
                        Some(Drag::Resize { px: spx, w0, .. }) => {
                            let w = (w0 + (c.x - spx)).max(240.0);
                            pw.set(w);
                            ph.set(w * 9.0 / 16.0 + SELF_CHROME);
                        }
                        None => {}
                    }
                },
                onmouseup: move |_| drag.set(None),
            }
        }
        div {
            class: "dxf-camera-self dxf-media-self fixed z-30 flex flex-col bg-[var(--panel-solid)] border border-[var(--border)] rounded-lg shadow-xl overflow-hidden dxf-pop-in",
            style: "left: {px}px; top: {py}px; width: {pw}px; height: {ph}px;",
            div {
                class: "dxf-media-heading h-8 px-2.5 flex items-center gap-1.5 border-b border-[var(--border)] shrink-0 cursor-move select-none",
                onmousedown: move |e| {
                    let c = e.client_coordinates();
                    drag.set(Some(Drag::Move { dx: c.x - px(), dy: c.y - py() }));
                },
                span { class: "w-2 h-2 rounded-full shrink-0", style: "background: var(--accent);" }
                span {
                    class: "text-[11px] text-[var(--text)] truncate flex-1",
                    if starting() && !on() { {crate::i18n::text("Starting your camera…", &[])} } else { {crate::i18n::text("Your camera", &[])} }
                }
                button {
                    class: "text-[9px] uppercase tracking-wider text-[var(--danger)] hover:text-[var(--accent-strong)] font-semibold",
                    onmousedown: move |e| {
                        e.stop_propagation();
                    },
                    onclick: move |_| {
                        toggle_camera(state, settings, &gateway, false);
                    },
                    {crate::i18n::text("Stop", &[])}
                }
            }
            div { id: "camera-self", class: "flex-1 min-h-0 bg-black", style: if mirror { "transform: scaleX(-1);" } else { "transform: none;" } }
            div {
                class: "dxf-media-resize absolute right-0 bottom-0 w-3 h-3 cursor-nwse-resize",
                onmousedown: move |e| {
                    let c = e.client_coordinates();
                    drag.set(Some(Drag::Resize { px: c.x, py: c.y, w0: pw(), h0: ph() }));
                },
            }
        }
    }
}

#[component]
fn CameraTile(pubkey: String) -> Element {
    let state: Signal<crate::state::AppState> = use_app_state();
    let cid = format!("camera-{pubkey}");

    let name = state.read().display_name(&pubkey);

    let attach_pk = pubkey.clone();
    let attach_cid = cid.clone();
    use_effect(move || {
        let _ = document::eval(&attach_js(&attach_pk, &attach_cid, "camera"));
    });

    let drop_cid = cid.clone();
    use_drop(move || {
        let _ = document::eval(&detach_js(&drop_cid));
    });

    rsx! {
        div {
            class: "relative rounded overflow-hidden bg-black w-full h-full min-h-0",
            div {
                class: "absolute inset-0 flex items-center justify-center text-[10px] text-[var(--text-dim)]",
                {crate::i18n::text("Connecting…", &[])}
            }
            div { id: "{cid}", class: "absolute inset-0" }
            div {
                class: "absolute left-1 bottom-1 px-1 py-0.5 rounded bg-black/70 text-[9px] pointer-events-none",
                "{name}"
            }
        }
    }
}

#[component]
pub fn CameraGridWindow() -> Element {
    let mut state = use_app_state();

    let mut px = use_signal(|| 340.0_f64);
    let mut py = use_signal(|| 120.0_f64);
    let mut pw = use_signal(|| 760.0_f64);
    let mut ph = use_signal(|| 500.0_f64);
    let mut drag = use_signal(|| None::<Drag>);

    let others = use_memo(move || {
        let s = state.read();
        let Some(cid) = s.voice.channel_id() else {
            return Vec::new();
        };
        let me = s.self_user.as_ref().map(|u| u.pubkey.clone());
        s.cameras_in(cid)
            .into_iter()
            .filter(|pk| Some(pk) != me.as_ref() && s.cameras_watching.contains(pk))
            .collect::<Vec<_>>()
    });

    let cols = use_memo(move || (others().len() as f64).sqrt().ceil().max(1.0) as usize);
    let rows = use_memo(move || others().len().div_ceil(cols()).max(1));

    if others().is_empty() {
        return rsx! { Fragment {} };
    }

    rsx! {
        if drag().is_some() {
            div {
                class: "fixed inset-0 z-50",
                onmousemove: move |e| {
                    let c = e.client_coordinates();
                    match drag() {
                        Some(Drag::Move { dx, dy }) => { px.set(c.x - dx); py.set(c.y - dy); }
                        Some(Drag::Resize { px: spx, py: spy, w0, h0 }) => {
                            pw.set((w0 + (c.x - spx)).max(300.0));
                            ph.set((h0 + (c.y - spy)).max(220.0));
                        }
                        None => {}
                    }
                },
                onmouseup: move |_| drag.set(None),
            }
        }
        div {
            class: "dxf-camera-grid fixed flex flex-col bg-[var(--panel-solid)] border border-[var(--border)] rounded-lg shadow-xl overflow-hidden dxf-pop-in",
            style: "left: {px}px; top: {py}px; width: {pw}px; height: {ph}px; z-index: 35;",
            div {
                class: "dxf-media-heading h-8 px-2.5 flex items-center gap-1.5 border-b border-[var(--border)] shrink-0 cursor-move select-none",
                onmousedown: move |e| {
                    let c = e.client_coordinates();
                    drag.set(Some(Drag::Move { dx: c.x - px(), dy: c.y - py() }));
                },
                span { class: "text-[11px] text-[var(--text)] truncate flex-1", {crate::i18n::text("Cameras · {0}", &[(others () . len ()).to_string()])} }
                button {
                    class: "text-[11px] text-[var(--text-muted)] hover:text-[var(--accent)]",
                    title: crate::i18n::text("Stop watching every camera", &[]),
                    onmousedown: move |e| {
                        e.stop_propagation();
                    },
                    onclick: move |_| {
                        state.write().cameras_watching.clear();
                    },
                    "✕"
                }
            }
            div {
                class: "flex-1 min-h-0 overflow-hidden p-1.5",
                style: "display: grid; grid-template-columns: repeat({cols()}, minmax(0, 1fr)); grid-template-rows: repeat({rows()}, minmax(0, 1fr)); gap: 6px;",
                for pk in others() {
                    CameraTile { key: "{pk}", pubkey: pk.clone() }
                }
            }
            div {
                class: "dxf-media-resize absolute right-0 bottom-0 w-3 h-3 cursor-nwse-resize",
                onmousedown: move |e| {
                    let c = e.client_coordinates();
                    drag.set(Some(Drag::Resize { px: c.x, py: c.y, w0: pw(), h0: ph() }));
                },
            }
        }
    }
}
