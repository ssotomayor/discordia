use crate::state::use_app_state;
use dioxus::prelude::*;

use std::sync::Arc;
use uuid::Uuid;

pub(crate) use super::image_view::{ImageView, Load, Original};

#[component]
pub fn ImageViewer() -> Element {
    let state = use_app_state();
    let image = use_memo(move || {
        state
            .read()
            .image_viewer
            .as_ref()
            .map(|view| (view.id, crate::image_assets::chat_source(view.data.clone())))
    });
    rsx! {
        for (id,src) in image() {
            ZoomViewer { key: "{id}", id, src }
        }
    }
}

#[component]
fn ZoomViewer(id: Uuid, src: crate::image_assets::ImageSource) -> Element {
    let mut state = use_app_state();

    let mut started = use_signal(|| None::<Uuid>);
    use_effect(move || {
        let Some(view) = state
            .read()
            .image_viewer
            .as_ref()
            .filter(|v| v.id == id && v.status == Load::Loading && v.original.is_none())
            .cloned()
        else {
            return;
        };
        let attempt = view.attempt;
        match view.target {
            Some(Original::Community(address)) => {
                let data = state.read().media_src_shared(&address);
                if let Some(data) = data
                    && let Some(view) = state.write().image_viewer.as_mut().filter(|v| v.id == id)
                {
                    view.loaded(attempt, Ok(data));
                }
            }
            Some(Original::Dm { owner, descriptor }) => {
                if *started.peek() == Some(attempt) {
                    return;
                }
                started.set(Some(attempt));
                spawn(async move {
                    let result = crate::nostr::dm_image::load_original(&owner, &descriptor)
                        .await
                        .map(Arc::new)
                        .map_err(|_| ());
                    if let Some(view) = state.write().image_viewer.as_mut().filter(|v| v.id == id) {
                        view.loaded(attempt, result);
                    }
                });
            }
            None => {}
        }
    });
    let mut timed = use_signal(|| None::<Uuid>);
    use_effect(move || {
        let Some(view) = state
            .read()
            .image_viewer
            .as_ref()
            .filter(|v| v.id == id && v.status == Load::Loading)
            .cloned()
        else {
            return;
        };
        if *timed.peek() == Some(view.attempt) {
            return;
        }
        timed.set(Some(view.attempt));
        spawn(async move {
            tokio::time::sleep(std::time::Duration::from_secs(30)).await;
            if let Some(current) = state.write().image_viewer.as_mut().filter(|v| v.id == id) {
                current.finish(view.attempt, false);
            }
        });
    });
    let candidate = use_memo(move || {
        state
            .read()
            .image_viewer
            .as_ref()
            .filter(|v| v.id == id)
            .and_then(|v| v.original.clone())
            .map(crate::image_assets::chat_source)
    });
    let instance = use_hook(|| uuid::Uuid::new_v4().to_string());
    let mut mounted = use_signal(|| false);
    crate::mobile_back::use_handler(crate::mobile_back::SETTINGS + 1, true, move |_| {
        state.write().image_viewer = None
    });
    {
        let instance = instance.clone();
        use_effect(move || {
            if !mounted() {
                return;
            }
            let instance = instance.clone();
            spawn(async move {
                let mut bridge = document::eval(&format!(
                    "return ({})({instance:?});",
                    include_str!("../../assets/image-viewer.js")
                ));
                while let Ok(action) = bridge.recv::<String>().await {
                    if action == "close" {
                        state.write().image_viewer = None;
                        break;
                    }
                    if let Some((kind, token)) = action.split_once(':')
                        && matches!(kind, "loaded" | "error")
                        && let Ok(token) = Uuid::parse_str(token)
                        && let Some(view) =
                            state.write().image_viewer.as_mut().filter(|v| v.id == id)
                    {
                        view.finish(token, kind == "loaded");
                    }
                }
            });
        });
    }
    use_drop(move || {
        document::eval(&format!(
            "if(window.__dxfImageViewerOff?.instance==={instance:?})window.__dxfImageViewerOff();"
        ));
    });
    let (status, attempt, progressive) = {
        let s = state.read();
        let Some(view) = s.image_viewer.as_ref().filter(|v| v.id == id) else {
            return rsx! {};
        };
        (view.status, view.attempt, view.target.is_some())
    };
    rsx! {
        div {
            id: "dxf-image-viewer", class: "dxf-image-viewer", role: "dialog", aria_modal: "true",
            aria_label: crate::i18n::text("Image viewer", &[]), tabindex: "-1",
            "data-viewer-original":candidate().map(|s|s.to_string()),
            "data-viewer-token":"{attempt}",
            "data-viewer-progressive":progressive.then_some("true"),
            onmounted: move |_| mounted.set(true),
            div { class: "dxf-image-stage", "data-viewer-stage": "",
                img { src: "{src}", draggable: "false", alt: crate::i18n::text("attachment", &[]) }
            }

            if status!=Load::Ready {
                div {class:"dxf-image-status",role:"status",aria_live:"polite",
                    if status==Load::Loading { {crate::i18n::text("Loading image…",&[])} }
                    else {
                        {crate::i18n::text("Could not load image.",&[])}
                        button {r#type:"button",onclick:move |_|state.write().retry_image_viewer(id), {crate::i18n::text("Retry",&[])} }
                    }
                }
            }
            div { class: "dxf-image-controls", role: "toolbar", aria_label: crate::i18n::text("Image zoom", &[]),
                button { r#type: "button", "data-viewer-action": "out", title: crate::i18n::text("Zoom out", &[]), aria_label: crate::i18n::text("Zoom out", &[]),
                    span { aria_hidden: "true", "−" }
                }
                button { r#type: "button", "data-viewer-action": "reset", title: crate::i18n::text("Reset zoom", &[]), aria_label: crate::i18n::text("Reset zoom", &[]),
                    span { "data-viewer-zoom": "" }
                }
                button { r#type: "button", "data-viewer-action": "in", title: crate::i18n::text("Zoom in", &[]), aria_label: crate::i18n::text("Zoom in", &[]), dangerous_inner_html: super::icons::PLUS }
                button { r#type: "button", "data-viewer-action": "close", title: crate::i18n::text("Close", &[]), aria_label: crate::i18n::text("Close", &[]), dangerous_inner_html: super::icons::CLOSE }
            }
        }
    }
}
