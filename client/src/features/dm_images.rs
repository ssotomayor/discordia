use crate::{
    nostr::{
        dm_image::Status,
        service::{NostrCmd, NostrTx},
    },
    protocol::Id,
    state::use_app_state,
};
use dioxus::prelude::*;

#[component]
pub(super) fn EncryptedFile(channel_id: Id, message_id: Id) -> Element {
    let mut state = use_app_state();
    let identity = use_context::<crate::identity::Identity>();
    let nostr = use_context::<NostrTx>();
    let mut busy = use_signal(|| false);
    let mut error = use_signal(|| None::<String>);
    let allowed = crate::dm_image_view::allowed(&state.read(), channel_id);
    let Some(file) = state.read().dm_images.get(&message_id).cloned() else {
        return rsx! {};
    };
    let uploading = file.is_upload();
    let status = file.status().clone();
    let descriptor = file.descriptor;
    let name = descriptor
        .name
        .clone()
        .unwrap_or_else(|| "attachment".into());
    let size = descriptor.size.saturating_sub(16).div_ceil(1024);
    let retry = nostr.clone();
    let can_save = allowed && !uploading && !descriptor.url.is_empty();
    rsx! {
        div { class: "dxf-file-card",
            div { class: "dxf-file-info",
                div { class: "dxf-file-name", "{name}" }
                div { class: "dxf-file-meta", "{size} KiB" }
            }
            if can_save {
                button { r#type: "button", disabled: busy(), title: crate::i18n::text("Save a copy to your computer", &[]),
                    onclick: move |_| {
                        if busy() { return; }
                        let descriptor = descriptor.clone();
                        let name = name.clone();
                        let owner = identity.pubkey.clone();
                        busy.set(true);
                        error.set(None);
                        spawn(async move {
                            let result: Result<(), String> = async {
                                #[cfg(not(target_os = "android"))]
                                let Some(path) = crate::file_dialog::save_file(&name).await? else { return Ok(()); };
                                let data = crate::nostr::dm_image::load_original(&owner, &descriptor).await?;
                                let bytes = crate::chat_image::data_url_bytes(&data)?;
                                #[cfg(target_os = "android")]
                                crate::android::document(name, String::new(), Some(bytes)).await?;
                                #[cfg(not(target_os = "android"))]
                                tokio::task::spawn_blocking(move || super::chat_tools::save_download(&path, &bytes))
                                    .await.map_err(|e| e.to_string())??;
                                Ok(())
                            }.await;
                            error.set(result.err());
                            busy.set(false);
                        });
                    },
                    {crate::i18n::text("Download", &[])}
                }
            }
            if status == Status::Uploading {
                span { role: "status", {crate::i18n::text("Uploading encrypted file…", &[])} }
            }
            if let Status::UploadFailed(reason) = status {
                span { {crate::i18n::message(&reason)} }
                button { r#type: "button", onclick: move |_| crate::dm_image_view::retry(&mut state.write(), &retry, message_id), {crate::i18n::text("Retry", &[])} }
            }
            if uploading {
                button { r#type: "button", onclick: move |_| nostr.send(NostrCmd::CancelImage { message_id }), {crate::i18n::text("Cancel", &[])} }
            }
            if let Some(reason) = error() { span { role: "alert", {crate::i18n::message(&reason)} } }
        }
    }
}

#[component]
pub(super) fn EncryptedImage(channel_id: Id, message_id: Id) -> Element {
    let mut state = use_app_state();
    let identity = use_context::<crate::identity::Identity>();
    let nostr = use_context::<NostrTx>();
    let viewer = use_hook(uuid::Uuid::new_v4);
    use_effect(move || {
        let Some(previews) = crate::image_assets::preview_density() else {
            return;
        };
        crate::dm_image_view::see(state, message_id, viewer, !previews);
    });
    let effect_owner = identity.pubkey.clone();
    use_effect(move || {
        if crate::image_assets::preview_density().is_none() {
            return;
        }
        let load = crate::dm_image_view::due_load(
            state,
            effect_owner.clone(),
            channel_id,
            message_id,
            viewer,
        );
        if let Some(load) = load {
            spawn(load);
        }
    });
    use_drop(move || {
        if let Ok(mut s) = state.try_write()
            && let Some(image) = s.dm_images.get_mut(&message_id)
        {
            image.leave(viewer);
        }
    });
    let source = use_memo(move || {
        state
            .read()
            .dm_images
            .get(&message_id)?
            .ready()
            .map(|(data, _)| crate::image_assets::chat_source(data.clone()))
    });
    let Some(image) = state.read().dm_images.get(&message_id).cloned() else {
        return rsx! {};
    };
    let upload = image.is_upload();
    let status = image.status().clone();
    let descriptor = image.descriptor;
    let account = identity.pubkey.clone();
    let details_name = descriptor.name.clone();
    let details_width = descriptor.width;
    let details_height = descriptor.height;
    if let Status::Ready { .. } = status {
        return rsx! {
            if let Some(src) = source() {
                super::image_attachment::ImageAttachment {
                    source:src,
                    size: details_width.zip(details_height),
                    framed: true,
                      zoomable:true,
                    onclick: move |_| {

                        let view={let s=state.peek();s.dm_images.get(&message_id).and_then(|image|image.ready().map(|(data,original)|{
                            let target=(!original).then(||super::image_viewer::Original::Dm {owner:account.clone(),descriptor:Box::new(descriptor.clone())});
                            super::image_viewer::ImageView::new(data.clone(),target)
                        }))};
                        if let Some(view)=view {state.write().image_viewer=Some(view);}
                    },
                }
            }
            EncryptedImageDetails { name: details_name }
        };
    }
    let label = match &status {
        Status::Uploading => "Uploading encrypted image…",
        Status::Loading { .. } => "Loading encrypted image…",
        Status::Waiting => "Encrypted image — accept this conversation to load it.",
        Status::Evicted => "Image ready to load.",
        Status::Failed(error) | Status::UploadFailed(error) => error,
        Status::Ready { .. } => "",
    };
    let retry_nostr = nostr.clone();
    let uploading = status == Status::Uploading;
    let skeleton = if uploading || matches!(status, Status::Loading { .. }) {
        "dxf-image-skeleton"
    } else {
        ""
    };
    rsx! {
        div {
            class: "mt-1 rounded-lg border border-[var(--border)] px-3 py-2 text-xs text-[var(--text-muted)] bg-[var(--panel2)] flex flex-wrap items-center justify-center gap-y-1 text-center overflow-hidden {skeleton}",
            // Every state holds the picture's box: leaving a DM unloads its pictures,
            // so each one passes through these on every visit. A min-width widens a tall
            // box and aspect-ratio then makes it taller too, so max-height holds it.
            style: "{super::image_attachment::frame(details_width.zip(details_height))} min-width: min(120px, 100%); min-height: 48px; max-height: 300px; align-content: center; column-gap: 0.75rem;",
            span { class: if matches!(status, Status::Loading { .. }) { "dxf-late" } else { "" },
                if uploading { span { class: "dx-spinner align-[-1px]" } }
                {crate::i18n::message(label)}
            }
            if matches!(status, Status::Failed(_) | Status::UploadFailed(_) | Status::Evicted) {
                button {
                    r#type: "button",
                    class: "text-[var(--accent)] hover:underline whitespace-nowrap",
                    onclick: move |_| {
                        crate::dm_image_view::retry(&mut state.write(), &retry_nostr, message_id);
                    },
                    {crate::i18n::text(if status == Status::Evicted { "Load image" } else { "Retry" }, &[])}
                }
            }
            if upload {
                button {
                    r#type: "button",
                    class: "text-[var(--text-muted)] hover:underline whitespace-nowrap",
                    onclick: move |_| nostr.send(NostrCmd::CancelImage { message_id }),
                    {crate::i18n::text("Cancel", &[])}
                }
            }
        }
        EncryptedImageDetails { name: details_name }
    }
}

/// Never mounts `EncryptedImage`: a view there is what starts a load, and into the cache.
#[component]
pub(super) fn ViewOnce(channel_id: Id, message_id: Id) -> Element {
    let mut state = use_app_state();
    let identity = use_context::<crate::identity::Identity>();
    let nostr = use_context::<NostrTx>();
    let mut opening = use_signal(|| false);
    let Some(image) = state.read().dm_images.get(&message_id).cloned() else {
        return rsx! {};
    };
    let (mine, accepted) = crate::dm_image_view::view_once_standing(
        &state.read(),
        &identity.pubkey,
        channel_id,
        message_id,
    );
    let status = image.status().clone();
    let upload = image.is_upload();
    if mine {
        let label = match &status {
            Status::Uploading => "Sending a view-once picture…",
            Status::UploadFailed(error) | Status::Failed(error) => error,
            _ => "View-once picture · not opened yet",
        };
        let retry = nostr.clone();
        return rsx! {
            div { class: "dxf-view-once",
                span {
                    if status == Status::Uploading { span { class: "dx-spinner align-[-1px]" } }
                    {crate::i18n::message(label)}
                }
                if matches!(status, Status::UploadFailed(_)) {
                    button { r#type: "button", onclick: move |_| retry.send(NostrCmd::Retry { message_id }), {crate::i18n::text("Retry", &[])} }
                }
                if upload {
                    button { r#type: "button", onclick: move |_| nostr.send(NostrCmd::CancelImage { message_id }), {crate::i18n::text("Cancel", &[])} }
                }
            }
        };
    }
    let descriptor = image.descriptor;
    rsx! {
        button {
            r#type: "button",
            class: "dxf-view-once dxf-view-once-open",
            disabled: opening() || !accepted,
            onclick: move |_| {
                if opening() {
                    return;
                }
                opening.set(true);
                let descriptor = descriptor.clone();
                let nostr = nostr.clone();
                spawn(async move {
                    let show = move |data: String| {
                        let view = super::image_viewer::ImageView::new(std::sync::Arc::new(data), None);
                        state.write().image_viewer = Some(view);
                    };
                    let opened = crate::dm_image_view::open_view_once(
                        state, nostr, channel_id, message_id, descriptor, show,
                    )
                    .await;
                    if opened.is_err() {
                        opening.set(false);
                    }
                });
            },
            if opening() {
                span { class: "dx-spinner" }
                {crate::i18n::text("Opening…", &[])}
            } else if accepted {
                {crate::i18n::text("View-once picture · press to open", &[])}
            } else {
                {crate::i18n::text("View-once picture — accept this conversation to open it.", &[])}
            }
        }
    }
}

#[component]
fn EncryptedImageDetails(name: Option<String>) -> Element {
    rsx! {
        if let Some(name) = name {
            div {
                class: "mt-1 text-[10px] text-[var(--text-dim)]",
                style: "max-width:20rem;overflow-wrap:anywhere;",
                "{name}"
            }
        }
    }
}

#[component]
pub(crate) fn FileServerField() -> Element {
    let mut settings = use_context::<Signal<crate::settings::ClientSettings>>();
    let mut custom = use_signal(String::new);
    let mut error = use_signal(|| None::<String>);
    let current = settings.read().dm_blob_server.clone();
    let choices = settings.read().blob_server_choices();
    rsx! {
        details { class: "text-[10px] text-[var(--text-dim)] mt-2",
            summary { class: "cursor-pointer", {crate::i18n::text("Encrypted DM images — file server", &[])} }
            p { class: "my-1", {crate::i18n::text("Images are encrypted before uploading. Maximum 10 MiB per image. The server must accept encrypted binary files.", &[])} }
            select { class: "rounded border border-[var(--border)] bg-[var(--panel)] text-[var(--text)] p-1 w-full", aria_label: crate::i18n::text("File server", &[]),
                onchange: move |event| {
                    let mut next = settings.peek().clone();
                    crate::account_card::select_dm_file_server(&mut next, Some(event.value()));
                    crate::settings::save(&next); settings.set(next);
                },
                option { value: "", selected: current.is_none(), {crate::i18n::text("Off", &[])} }
                for url in choices { option { key: "{url}", value: "{url}", selected: current.as_deref() == Some(url.as_str()), "{url}" } }
            }
            div { class: "flex gap-1 mt-1",
                input { class: "min-w-0 flex-1 rounded border border-[var(--border)] bg-transparent p-1", placeholder: "https://blossom.example", value: "{custom}", oninput: move |event| custom.set(event.value()) }
                button { r#type: "button", class: "text-[var(--accent)]", onclick: move |_| {
                    let mut next = settings.peek().clone();
                    match crate::account_card::add_dm_file_server(&mut next, &custom()) {
                        Ok(()) => {
                            crate::settings::save(&next); settings.set(next); custom.set(String::new()); error.set(None);
                        }
                        Err(why) => error.set(Some(why)),
                    }
                }, {crate::i18n::text("Add", &[])} }
            }
            if let Some(why) = error() { p { class: "text-[var(--danger)]", "{why}" } }
        }
    }
}
