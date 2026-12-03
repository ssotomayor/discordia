//! Server Settings: what only the operator changes, for the whole server.
//! A field the launch configuration set is shown and cannot be edited here.

use dioxus::prelude::*;

use crate::protocol::{ClientMessage, ServerSettingsView};
use crate::server_settings_form::{Form, MIB, Submit, UnlistedDefault, megabytes};
use crate::state::{use_app_state, use_gateway};

const INPUT: &str = "w-full bg-transparent border border-[var(--border)] focus:border-[var(--accent)] rounded px-2 py-1 text-xs text-[var(--text)] outline-none transition-colors disabled:opacity-60";
const LABEL: &str =
    "text-[10px] font-semibold uppercase tracking-wider text-[var(--text-muted)] mb-1";
const HINT: &str = "text-[10px] text-[var(--text-dim)] mt-1";

#[derive(Clone, Copy, PartialEq, Eq)]
enum Section {
    Identity,
    Storage,
    Guilds,
    Apps,
}

#[component]
pub fn ServerSettingsButton() -> Element {
    let mut state = use_app_state();
    let shown = crate::server_settings_form::shown(&state.read());
    if !shown {
        return rsx! {};
    }
    rsx! {
        button {
            class: "dxf-workspace-server-settings w-8 h-8 flex items-center justify-center rounded-lg border border-[var(--border)] bg-[var(--panel2)] text-[var(--text-muted)] hover:text-[var(--accent)] hover:border-[var(--accent)] transition-colors",
            title: crate::i18n::text("Server Settings", &[]),
            aria_label: crate::i18n::text("Server Settings", &[]),
            onclick: move |_| state.write().server_settings_open = true,
            span { class: "block w-4 h-4", dangerous_inner_html: crate::features::icons::SERVER }
        }
    }
}

#[component]
pub fn ServerSettingsDialog() -> Element {
    let mut state = use_app_state();
    let gateway = use_gateway();
    let open = use_memo(move || {
        let s = state.read();
        s.server_settings_open && crate::server_settings_form::shown(&s)
    });
    {
        let gateway = gateway.clone();
        use_effect(move || {
            if open() {
                gateway.send(ClientMessage::FetchServerSettings);
            }
        });
    }
    let mut section = use_signal(|| Section::Identity);
    crate::mobile_back::use_handler(crate::mobile_back::SETTINGS, open(), move |_| {
        state.write().server_settings_open = false
    });
    if !open() {
        return rsx! {};
    }
    let close = move |_| state.write().server_settings_open = false;
    let view = state.read().server_settings.clone();
    let item = move |s: Section| {
        if section() == s {
            "w-full text-left rounded px-2 py-1.5 text-xs text-[var(--text)] bg-[var(--accent-soft)]"
        } else {
            "w-full text-left rounded px-2 py-1.5 text-xs text-[var(--text)] hover:bg-[var(--hover)]"
        }
    };
    let sections = [
        (Section::Identity, crate::i18n::text("Identity", &[])),
        (
            Section::Storage,
            crate::i18n::text("Storage and limits", &[]),
        ),
        (Section::Guilds, crate::i18n::text("Guilds", &[])),
        (Section::Apps, crate::i18n::text("Apps", &[])),
    ];
    rsx! {
        div {
            class: "dxf-sheet-backdrop dxf-backdrop-in fixed inset-0 z-[60] flex items-center justify-center bg-black/50",
            onclick: close,
            div {
                class: "dxf-sheet dxf-modal-in w-[44rem] max-w-[95vw] h-[80vh] flex flex-col bg-[var(--panel-solid)] border border-[var(--border)] rounded-lg shadow-xl overflow-hidden",
                role: "dialog",
                aria_modal: "true",
                onclick: move |e| e.stop_propagation(),
                div { class: "dxf-sheet-heading px-4 py-3 border-b border-[var(--border)] flex items-center",
                    h3 { class: "text-sm font-medium text-[var(--accent)] flex-1", {crate::i18n::text("Server Settings", &[])} }
                    button {
                        class: "text-[var(--text-dim)] hover:text-[var(--text)] text-lg leading-none",
                        aria_label: crate::i18n::text("Close", &[]),
                        onclick: close,
                        "✕"
                    }
                }
                div { class: "dxf-sheet-body flex-1 min-h-0 flex",
                    nav { class: "dxf-sheet-nav w-44 shrink-0 border-r border-[var(--border)] p-2 space-y-1",
                        for (s, label) in sections {
                            button { key: "{label}", class: item(s), onclick: move |_| section.set(s), "{label}" }
                        }
                    }
                    div { class: "flex-1 min-w-0 overflow-y-auto p-4",
                        match (section(), view) {
                            (Section::Apps, _) => rsx! { crate::features::agents::ServerAppsPanel {} },
                            (_, None) => rsx! {
                                div { class: "text-xs text-[var(--text-dim)]", {crate::i18n::text("Loading…", &[])} }
                            },
                            (current, Some(view)) => {
                                let version = format!("{:?}", view.settings);
                                rsx! {
                                    SettingsForm { key: "{version}", section: current, view }
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}

/// Keyed by the saved settings: a save, or another operator's, arrives as a
/// new view and the form starts again from it.
#[component]
fn SettingsForm(section: Section, view: ServerSettingsView) -> Element {
    let gateway = use_gateway();
    let mut form = use_signal({
        let saved = view.settings.clone();
        move || Form::from(&saved)
    });
    let mut error = use_signal(|| None::<String>);
    let mut confirm = use_signal(|| None::<u32>);
    let dirty = form() != Form::from(&view.settings);
    let pinned = view.pinned.clone();
    let pin_hint = crate::server_settings_form::pin_hint(view.source);
    let submit = {
        let gateway = gateway.clone();
        let current = view.settings.limits.max_message_retention_days;
        move |confirmed: bool| match crate::server_settings_form::submit(
            &form.peek(),
            current,
            confirmed,
        ) {
            Ok(Submit::Confirm(days)) => confirm.set(Some(days)),
            Ok(Submit::Send(message)) => {
                error.set(None);
                confirm.set(None);
                gateway.send(*message);
            }
            Err(message) => error.set(Some(message)),
        }
    };
    let f = form();
    let text_field = move |value: String, disabled: bool, set: fn(&mut Form, String)| -> Element {
        rsx! {
            input {
                class: INPUT,
                value: "{value}",
                disabled,
                oninput: move |e| set(&mut form.write(), e.value()),
            }
        }
    };
    let body = match section {
        Section::Identity => rsx! {
            if !view.publishes {
                div { class: "{HINT} mb-3",
                    {crate::i18n::text("This server is not published on a rendezvous, so the name only labels it in members' server list.", &[])}
                }
            }
            div {
                div { class: LABEL, {crate::i18n::text("Server name", &[])} }
                {text_field(f.name.clone(), pinned.name, |f, v| f.name = v)}
                div { class: HINT,
                    if pinned.name { "{pin_hint}" } else { {crate::i18n::text("What friends type to find it, and what the server list calls it. Blank asks the rendezvous for a random code.", &[])} }
                }
            }
            div {
                div { class: LABEL, {crate::i18n::text("Description", &[])} }
                {text_field(f.description.clone(), pinned.description, |f, v| f.description = v)}
                div { class: HINT,
                    if pinned.description { "{pin_hint}" } else { {crate::i18n::text("One line shown beside the name.", &[])} }
                }
            }
            div {
                label { class: "flex items-center gap-2 text-xs text-[var(--text)]",
                    input {
                        r#type: "checkbox",
                        checked: f.listed_public,
                        disabled: pinned.listed_public,
                        onchange: move |e| form.write().listed_public = e.checked(),
                    }
                    {crate::i18n::text("List it in the public directory", &[])}
                }
                div { class: HINT,
                    if pinned.listed_public { "{pin_hint}" } else { {crate::i18n::text("Otherwise only someone who knows the name or code finds it.", &[])} }
                }
            }
            div {
                div { class: LABEL, {crate::i18n::text("Location on the globe", &[])} }
                div { class: "flex gap-2",
                    input {
                        class: INPUT,
                        placeholder: crate::i18n::text("Latitude", &[]),
                        value: "{f.lat}",
                        disabled: pinned.location,
                        oninput: move |e| form.write().lat = e.value(),
                    }
                    input {
                        class: INPUT,
                        placeholder: crate::i18n::text("Longitude", &[]),
                        value: "{f.lon}",
                        disabled: pinned.location,
                        oninput: move |e| form.write().lon = e.value(),
                    }
                }
                div { class: HINT,
                    if pinned.location { "{pin_hint}" } else { {crate::i18n::text("Self-declared and kept to a tenth of a degree. Leave both blank to stay off the globe.", &[])} }
                }
            }
        },
        Section::Storage => rsx! {
            div {
                div { class: LABEL, {crate::i18n::text("Media storage (MB)", &[])} }
                input {
                    class: INPUT,
                    r#type: "number",
                    min: (crate::protocol::MIN_MEDIA_MAX_BYTES / MIB).to_string(),
                    value: "{f.media_mb}",
                    disabled: pinned.media_max_bytes,
                    oninput: move |e| form.write().media_mb = e.value(),
                }
                div { class: HINT,
                    {crate::i18n::text("{0} MB in use. Past the cap, uploads are refused; nothing is deleted.", &[megabytes(view.media_used_bytes)])}
                    if pinned.media_max_bytes { " {pin_hint}" }
                }
            }
            div {
                div { class: LABEL, {crate::i18n::text("Largest upload any guild may allow (KB)", &[])} }
                div { class: "grid grid-cols-3 gap-2",
                    label { class: "flex flex-col gap-1 text-[10px] text-[var(--text-dim)]",
                        {crate::i18n::text("Chat files", &[])}
                        input { class: INPUT, r#type: "number", min: 1, max: 10000, value: "{f.upload_kb}", oninput: move |e| form.write().upload_kb = e.value() }
                    }
                    label { class: "flex flex-col gap-1 text-[10px] text-[var(--text-dim)]",
                        {crate::i18n::text("Avatars and banners", &[])}
                        input { class: INPUT, r#type: "number", min: 1, max: 10000, value: "{f.avatar_kb}", oninput: move |e| form.write().avatar_kb = e.value() }
                    }
                    label { class: "flex flex-col gap-1 text-[10px] text-[var(--text-dim)]",
                        {crate::i18n::text("Emojis and stickers", &[])}
                        input { class: INPUT, r#type: "number", min: 1, max: 10000, value: "{f.sticker_kb}", oninput: move |e| form.write().sticker_kb = e.value() }
                    }
                }
                div { class: HINT, {crate::i18n::text("Up to 10000 KB. A guild keeps its own lower limit; one set higher is held to this.", &[])} }
            }
            div {
                div { class: LABEL, {crate::i18n::text("Longest a chat file is kept (days)", &[])} }
                input { class: INPUT, r#type: "number", min: 1, max: 365, value: "{f.file_days}", oninput: move |e| form.write().file_days = e.value() }
                div { class: HINT, {crate::i18n::text("Applies to files uploaded from now on.", &[])} }
            }
            div {
                div { class: LABEL, {crate::i18n::text("Longest message history any guild keeps (days)", &[])} }
                input {
                    class: INPUT,
                    r#type: "number",
                    min: 1,
                    max: 3650,
                    placeholder: crate::i18n::text("forever", &[]),
                    value: "{f.message_days}",
                    oninput: move |e| form.write().message_days = e.value(),
                }
                div { class: HINT, {crate::i18n::text("Blank lets each guild decide. Older messages are deleted by the hourly sweep, in every guild.", &[])} }
            }
        },
        _ => rsx! {
            div {
                div { class: LABEL, {crate::i18n::text("Who may create guilds", &[])} }
                label { class: "flex items-center gap-2 py-0.5 text-xs text-[var(--text)]",
                    input { r#type: "radio", name: "dxf-guild-creation", checked: !f.operators_only, onchange: move |_| form.write().operators_only = false }
                    {crate::i18n::text("Anyone on this server", &[])}
                }
                label { class: "flex items-center gap-2 py-0.5 text-xs text-[var(--text)]",
                    input { r#type: "radio", name: "dxf-guild-creation", checked: f.operators_only, onchange: move |_| form.write().operators_only = true }
                    {crate::i18n::text("Only operators", &[])}
                }
                div { class: HINT, {crate::i18n::text("Guilds that already exist stay.", &[])} }
            }
            div {
                div { class: LABEL, {crate::i18n::text("Guilds one person may own", &[])} }
                input { class: INPUT, r#type: "number", min: 1, max: 1000, value: "{f.max_guilds}", oninput: move |e| form.write().max_guilds = e.value() }
            }
            div {
                div { class: LABEL, {crate::i18n::text("Guilds this server may hold", &[])} }
                input {
                    class: INPUT,
                    r#type: "number",
                    min: 1,
                    max: 100000,
                    placeholder: crate::i18n::text("no limit", &[]),
                    value: "{f.max_total_guilds}",
                    oninput: move |e| form.write().max_total_guilds = e.value(),
                }
                div { class: HINT, {crate::i18n::text("Counts every guild, the Lobby too. Past it nobody can create one; guilds that already exist stay.", &[])} }
            }
            DefaultGuildPicker {}
        },
    };
    rsx! {
        form {
            class: "space-y-4",
            onsubmit: {
                let mut submit = submit.clone();
                move |e: FormEvent| {
                    e.prevent_default();
                    submit(false);
                }
            },
            {body}
            if let Some(days) = confirm() {
                div { class: "rounded border border-[var(--danger)] p-2 space-y-2",
                    div { class: "text-xs text-[var(--text)]",
                        {crate::i18n::text("Messages older than {0} days will be deleted in every guild within the hour. This cannot be undone.", &[days.to_string()])}
                    }
                    div { class: "flex gap-2 justify-end",
                        button {
                            r#type: "button",
                            class: "rounded px-2.5 py-1 text-[11px] text-[var(--text-dim)] border border-[var(--border)]",
                            onclick: move |_| confirm.set(None),
                            {crate::i18n::text("Cancel", &[])}
                        }
                        button {
                            r#type: "button",
                            class: "rounded px-2.5 py-1 text-[11px] text-[var(--danger)] border border-[var(--danger)]",
                            onclick: {
                                let mut submit = submit.clone();
                                move |_| submit(true)
                            },
                            {crate::i18n::text("Delete and save", &[])}
                        }
                    }
                }
            }
            if section != Section::Guilds || dirty {
                div { class: "flex items-center gap-2 pt-1",
                    if let Some(message) = error() {
                        span { class: "text-[var(--danger)] text-xs", {crate::i18n::message(&message)} }
                    }
                    button {
                        r#type: "submit",
                        class: "dxf-cta ml-auto rounded-lg px-3 py-1 text-xs",
                        disabled: !dirty || confirm().is_some(),
                        {crate::i18n::text("Save", &[])}
                    }
                }
            }
        }
    }
}

/// Applied at once, like the guild menu's own toggle: it is its own command.
#[component]
fn DefaultGuildPicker() -> Element {
    let state = use_app_state();
    let gateway = use_gateway();
    let (current, public, unlisted) = {
        let s = state.read();
        let public = crate::server_settings_form::public_guilds(&s);
        let unlisted = crate::server_settings_form::unlisted_default(&s.guilds, s.default_guild);
        (s.default_guild, public, unlisted)
    };
    let selected = current.map(|id| id.to_string()).unwrap_or_default();
    rsx! {
        div {
            div { class: LABEL, {crate::i18n::text("Where newcomers land", &[])} }
            select {
                class: INPUT,
                value: "{selected}",
                onchange: move |e| {
                    let guild_id = e.value().parse().ok();
                    gateway.send(ClientMessage::SetDefaultGuild { guild_id });
                },
                option { value: "", selected: current.is_none(), {crate::i18n::text("The system guilds", &[])} }
                for (id, name) in public {
                    option { key: "{id}", value: "{id}", selected: current == Some(id), "{name}" }
                }
                if let (Some(id), Some(unlisted)) = (current, unlisted.clone()) {
                    option { key: "{id}", value: "{id}", selected: true, {unlisted.label()} }
                }
            }
            div { class: HINT, {crate::i18n::text("Only public guilds you belong to are listed. Applies at once.", &[])} }
            if matches!(unlisted, Some(UnlistedDefault::Private(_))) {
                div { class: "text-[10px] text-[var(--warn)] mt-1",
                    {crate::i18n::text("This guild is private, so newcomers join no guild. They can still browse public guilds, or create one if this server lets them.", &[])}
                }
            }
        }
    }
}
