use base64::Engine as _;
use dioxus::prelude::*;

use crate::app::THEMES;
use crate::settings::{self, ClientSettings};

pub(crate) use crate::appearance_settings::BACKGROUND_TILES;
use crate::appearance_settings::{MAX_BACKGROUND_BYTES, SizeKind};

#[component]
pub fn AppearanceButton() -> Element {
    let mut open = use_signal(|| false);
    let mut at = use_signal(|| (0.0_f64, 0.0_f64));
    rsx! {
        div {
            button {
                class: "w-8 h-8 flex items-center justify-center rounded-lg border border-[var(--border)] bg-[var(--panel2)] text-[var(--text-muted)] hover:text-[var(--accent)] hover:border-[var(--accent)] transition-colors",
                title: crate::i18n::text("Theme, accent and background", &[]),
                onclick: move |e| {
                    let c = e.client_coordinates();
                    at.set((c.x, c.y));
                    open.set(true);
                },
                span { class: "block w-4 h-4", dangerous_inner_html: crate::features::icons::PALETTE }
            }
            if open() {
                AppearancePanel { open, at: Some(at()) }
            }
        }
    }
}

/// `at` is the tap that opened it; without one it is a sheet above Android's bottom bar.
#[component]
pub fn AppearancePanel(mut open: Signal<bool>, at: Option<(f64, f64)>) -> Element {
    let mut settings = use_context::<Signal<ClientSettings>>();
    let err = use_signal::<Option<String>>(|| None);

    let mut update = move |f: &dyn Fn(&mut ClientSettings)| {
        let mut next = settings.read().clone();
        f(&mut next);
        settings.set(next.clone());
        settings::save(&next);
    };

    let current = settings.read().clone();
    // Drops from the title-bar button: anchored upward it opened off the top of the screen.
    let place = match at {
        Some((at_x, at_y)) => format!("width: min(320px, calc(100vw - 16px)); left: min(max({at_x}px - 280px, 8px), max(8px, calc(100vw - 328px))); top: calc({at_y}px + 18px); max-height: calc(100vh - {at_y}px - 32px); overflow-y: auto;"),
        None => "left: 8px; right: 8px; bottom: calc(var(--mobile-nav-reach) + 8px); max-height: calc(100dvh - var(--mobile-nav-reach) - 16px - var(--safe-top)); overflow-y: auto;".into(),
    };

    rsx! {
        div {
            class: "fixed inset-0 z-[55]",
            onclick: move |_| open.set(false),
        }
        div {
            class: if at.is_some() { "dxf-pop-in fixed z-[60] w-80 bg-[var(--panel-solid)] border border-[var(--border)] rounded-lg shadow-xl p-4" } else { "dxf-pop-in fixed z-[60] bg-[var(--panel-solid)] border border-[var(--border)] rounded-xl shadow-xl p-4" },
            style: "{place}",
            onclick: move |e| e.stop_propagation(),
            h3 { class: "text-sm font-medium text-[var(--accent)] mb-3", {crate::i18n::text("Appearance", &[])} }

            for (label, kind) in [
                ("Text size", SizeKind::Text),
                ("Chat emoji size", SizeKind::Emoji),
                ("Reaction emoji size", SizeKind::Reaction),
            ] {
                {
                    let (lo, hi) = kind.bounds();
                    let size = kind.get(&current);
                    rsx! {
                        label { class: "flex items-center gap-2 mb-3 text-xs",
                            span { class: "flex-1", {crate::i18n::label(label)} }
                            input {
                                r#type: "range", min: "{lo}", max: "{hi}", step: "10", value: "{size}",
                                class: "w-24 accent-[var(--accent)]",
                                oninput: move |e| {
                                    if let Ok(value) = e.value().parse::<u16>() {
                                        update(&move |s| kind.set(s, value));
                                    }
                                },
                            }
                            span { "{size}%" }
                        }
                    }
                }
            }
            button { class: "dxf-btn-quiet dxf-btn-sm mb-4",
                onclick: move |_| update(&|s| { s.text_size_percent = 100; s.emoji_size_percent = 100; s.reaction_size_percent = 100; }),
                {crate::i18n::text("Reset sizes", &[])}
            }

            div { class: "text-[10px] uppercase tracking-wider text-[var(--text-muted)] mb-1.5", {crate::i18n::text("Theme", &[])} }
            div { class: "dxf-theme-grid", role: "group", aria_label: crate::i18n::text("Theme", &[]),
                for theme in THEMES.iter() {
                    {
                        let id = theme.id;
                        let preview_vars = crate::app::theme_vars(id);
                        let selected = current.theme == id;
                        let ring = if selected {
                            "ring-2 ring-[var(--accent)] ring-offset-2 ring-offset-[var(--panel-solid)]"
                        } else {
                            "border border-[var(--edge)]"
                        };
                        rsx! {
                            button {
                                key: "{id}",
                                class: "dxf-theme-tile",
                                title: crate::i18n::label(theme.label),
                                aria_label: crate::i18n::label(theme.label),
                                aria_pressed: selected,
                                onclick: move |_| update(&|s| s.theme = id.to_string()),
                                span {
                                    class: "dxf-theme-swatch {ring}",
                                    style: "{preview_vars}background-color:var(--bg);background-image:linear-gradient(150deg,{theme.swatch},transparent 78%);",
                                }
                                span { class: "dxf-theme-name",
                                    {crate::i18n::label(theme.label)}
                                }
                            }
                        }
                    }
                }
            }

            div { class: "text-[10px] uppercase tracking-wider text-[var(--text-muted)] mb-1.5", {crate::i18n::text("Background", &[])} }
            div { class: "grid grid-cols-3 gap-2 mb-4",
                for (id, label, preview) in BACKGROUND_TILES.iter().copied() {
                    {
                        let selected = current.pattern == id && current.background.is_none();
                        let ring = if selected {
                            "ring-2 ring-[var(--accent)] ring-offset-2 ring-offset-[var(--panel-solid)]"
                        } else {
                            "border border-[var(--edge)] hover:border-[var(--border-strong)]"
                        };
                        rsx! {
                            button {
                                key: "{id}",
                                class: "h-14 rounded-lg flex items-center justify-center text-xs font-medium text-[var(--text)] {ring}",
                                style: "{preview}",
                                onclick: move |_| update(&|s| { s.pattern = id.to_string(); s.background = None; }),
                                {crate::i18n::label(label)}
                            }
                        }
                    }
                }
            }

            div { class: "text-[10px] uppercase tracking-wider text-[var(--text-muted)] mb-1.5", {crate::i18n::text("Accent", &[])} }
            div { class: "flex items-center gap-2 mb-4",
                input {
                    r#type: "color",
                    class: "w-8 h-8 rounded border border-[var(--border)] bg-transparent cursor-pointer",
                    value: "{current.accent.clone().unwrap_or_else(|| \"#e0a06a\".into())}",
                    oninput: move |e| {
                        let v = e.value();
                        update(&move |s| s.accent = Some(v.clone()));
                    },
                }
                span { class: "text-xs text-[var(--text-muted)] flex-1",
                    if current.accent.is_some() { {crate::i18n::text("Custom accent", &[])} } else { {crate::i18n::text("Theme default", &[])} }
                }
                if current.accent.is_some() {
                    button {
                        class: "px-2 py-1 text-[10px] uppercase tracking-wider text-[var(--text-dim)] hover:text-[var(--danger)] transition-colors",
                        onclick: move |_| update(&|s| s.accent = None),
                        {crate::i18n::text("Reset", &[])}
                    }
                }
            }
            label { class: "flex items-center gap-2 cursor-pointer select-none mb-1",
                input {
                    r#type: "checkbox",
                    class: "accent-[var(--accent)]",
                    checked: current.keep_my_accent,
                    onchange: move |e| {
                        let on = e.checked();
                        update(&move |s| s.keep_my_accent = on);
                    },
                }
                span { class: "text-xs text-[var(--text)] flex-1", {crate::i18n::text("Keep my accent everywhere", &[])} }
            }
            div { class: "text-[10px] text-[var(--text-dim)] mb-4",
                if current.keep_my_accent {
                    {crate::i18n::text("Guilds that set their own accent are ignored — you see this colour everywhere.", &[])}
                } else {
                    {crate::i18n::text("A guild that sets its own accent overrides this inside that guild. Your colour comes back in direct messages and on the home screen.", &[])}
                }
            }

            div { class: "text-[10px] uppercase tracking-wider text-[var(--text-muted)] mb-1.5", {crate::i18n::text("Custom image", &[])} }
            div { class: "h-20 rounded-md border border-[var(--border)] overflow-hidden bg-[var(--accent-soft)] flex items-center justify-center text-[var(--text-dim)] text-xs mb-2",
                if let Some(url) = current.background.clone() {
                    img { class: "w-full h-full object-cover", src: "{url}", alt: crate::i18n::text("background preview", &[]) }
                } else {
                    {crate::i18n::text("no background", &[])}
                }
            }
            div { class: "flex items-center gap-2 mb-3",
                label {
                    class: "dxf-btn-quiet dxf-btn-sm",
                    {crate::i18n::text("Choose image", &[])}
                    input {
                        r#type: "file",
                        accept: "image/*",
                        class: "hidden",
                        onchange: move |evt: FormEvent| {
                            let files = evt.files();
                            let mut settings = settings;
                            let mut err = err;
                            spawn(async move {
                                let Some(file) = files.into_iter().next() else { return };
                                match file.read_bytes().await {
                                    Ok(bytes) => {
                                        if bytes.len() > MAX_BACKGROUND_BYTES {
                                            err.set(Some("Image too large (max 4 MB).".into()));
                                            return;
                                        }
                                        let mime = file
                                            .content_type()
                                            .filter(|m| m.starts_with("image/"))
                                            .unwrap_or_else(|| "image/png".to_string());
                                        let b64 = base64::engine::general_purpose::STANDARD
                                            .encode(&bytes);
                                        err.set(None);
                                        let mut next = settings.read().clone();
                                        next.background = Some(format!("data:{mime};base64,{b64}"));
                                        settings.set(next.clone());
                                        settings::save(&next);
                                    }
                                    Err(_) => err.set(Some("Couldn't read that file.".into())),
                                }
                            });
                        },
                    }
                }
                if current.background.is_some() {
                    button {
                        class: "px-3 py-1 text-[10px] uppercase tracking-wider text-[var(--text-dim)] hover:text-[var(--danger)] transition-colors",
                        onclick: move |_| update(&|s| s.background = None),
                        {crate::i18n::text("Remove", &[])}
                    }
                }
            }

            if current.background.is_some() {
                div { class: "flex items-center gap-2 mb-1",
                    span { class: "text-[10px] uppercase tracking-wider text-[var(--text-muted)] w-10", {crate::i18n::text("Dim", &[])} }
                    input {
                        r#type: "range",
                        class: "flex-1 accent-[var(--accent)]",
                        min: "0",
                        max: "90",
                        value: "{current.background_dim}",
                        oninput: move |e| {
                            if let Ok(v) = e.value().parse::<u8>() {
                                update(&move |s| s.background_dim = v);
                            }
                        },
                    }
                    span { class: "text-[10px] text-[var(--text-dim)] w-8 text-right", "{current.background_dim}%" }
                }
            }

            if let Some(e) = err() {
                div { class: "mt-2 text-[10px] text-[var(--danger)]", {crate::i18n::message(&(e).to_string())} }
            }

            if at.is_some() {
                div { class: "mt-4 pt-3 border-t border-[var(--edge)] text-[11px] text-[var(--text-dim)] leading-relaxed",
                    {crate::i18n::text("Tip: drag panel headers to move, corners to resize. Toggle Edit layout for snap presets.", &[])}
                }
            }

            div { class: "mt-3 flex justify-end",
                button {
                    class: "dxf-cta",
                    onclick: move |_| open.set(false),
                    {crate::i18n::text("Done", &[])}
                }
            }
        }
    }
}

/// The themes drawn under "Discordia"; every other one is an editor classic.
const DISCORDIA_THEMES: [&str; 5] = ["ember", "midnight", "violet", "forest", "daylight"];

fn theme_groups() -> [(&'static str, Vec<&'static crate::themes::ThemeDef>); 2] {
    let (ours, classics) = THEMES
        .iter()
        .partition(|t| DISCORDIA_THEMES.contains(&t.id));
    [("Discordia", ours), ("Editor classics", classics)]
}

/// `layout` is the workspace's; Home has no panels to arrange and leaves it out.
#[component]
pub fn AppearanceDialog(
    mut open: Signal<bool>,
    #[props(default)] layout: Option<dioxus_grid_layout::LayoutStore>,
    #[props(default)] edit_mode: Option<Signal<bool>>,
) -> Element {
    let mut settings = use_context::<Signal<ClientSettings>>();
    let err = use_signal::<Option<String>>(|| None);
    let mut update = move |f: &dyn Fn(&mut ClientSettings)| {
        let mut next = settings.read().clone();
        f(&mut next);
        settings.set(next.clone());
        settings::save(&next);
    };
    let current = settings.read().clone();
    let mut close = move |_: ()| {
        open.set(false);
        document::eval("document.getElementById('dxf-appearance-toggle')?.focus()");
    };
    // Opened from the title bar, so focus moves in; × hands it back to the toggle.
    use_hook(|| super::focus::focus_first("dxf-appearance"));
    let sizes = [SizeKind::Text, SizeKind::Emoji, SizeKind::Reaction]
        .map(|k| format!("{}%", k.get(&current)))
        .join(" · ");

    rsx! {
        // A clear backdrop, unlike other dialogs: what it changes is the window behind it.
        div {
            class: "dxf-dialog-backdrop dxf-dialog-backdrop-clear dxf-backdrop-in",
            onclick: move |_| close(()),
            section {
                id: "dxf-appearance",
                class: "dxf-dialog dxf-modal-in dxf-appearance",
                "data-dxf-steady": "true",
                role: "dialog",
                aria_modal: "true",
                aria_labelledby: "dxf-appearance-title",
                onclick: move |e| e.stop_propagation(),
                onkeydown: move |e: KeyboardEvent| {
                    if super::focus::trap(&e, "dxf-appearance") {
                        close(());
                    }
                },
                div { class: "dxf-appearance-head",
                    div { class: "flex-1 min-w-0",
                        h2 { id: "dxf-appearance-title", class: "dxf-appearance-title", {crate::i18n::text("Appearance", &[])} }
                        p { class: "dxf-small", {crate::i18n::text("Changes show at once.", &[])} }
                    }
                    button {
                        r#type: "button",
                        class: "dxf-icon-btn dxf-icon-btn-sm dxf-icon-btn-quiet",
                        aria_label: crate::i18n::text("Close appearance", &[]),
                        title: crate::i18n::text("Close", &[]),
                        onclick: move |_| close(()),
                        span { class: "dxf-ico", dangerous_inner_html: crate::features::icons::CLOSE }
                    }
                }
                div { class: "dxf-appearance-body",
                    section { aria_label: crate::i18n::text("Theme", &[]),
                        h3 { class: "dxf-label", {crate::i18n::text("Theme", &[])} }
                        for (group, themes) in theme_groups() {
                            div { key: "{group}",
                                p { class: "dxf-group-name", {crate::i18n::label(group)} }
                                div { class: "dxf-theme-tiles", role: "group", aria_label: crate::i18n::label(group),
                                    for theme in themes {
                                        {
                                            let id = theme.id;
                                            let vars = crate::app::theme_vars(id);
                                            rsx! {
                                                button {
                                                    key: "{id}",
                                                    r#type: "button",
                                                    class: "dxf-theme-pick",
                                                    aria_pressed: (current.theme == id).to_string(),
                                                    onclick: move |_| update(&|s| s.theme = id.to_string()),
                                                    span { class: "dxf-mini", style: "{vars}", aria_hidden: "true", i {} i {} i {} }
                                                    span { {crate::i18n::label(theme.label)} }
                                                }
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    }

                    section { aria_label: crate::i18n::text("Accent", &[]),
                        h3 { class: "dxf-label", {crate::i18n::text("Accent", &[])} }
                        div { class: "dxf-swatches", role: "group", aria_label: crate::i18n::text("Accent", &[]),
                            button {
                                r#type: "button",
                                class: "dxf-swatch dxf-swatch-icon",
                                aria_label: crate::i18n::text("Theme default", &[]),
                                title: crate::i18n::text("Theme default", &[]),
                                aria_pressed: current.accent.is_none().to_string(),
                                onclick: move |_| update(&|s| s.accent = None),
                                span { class: "dxf-ico", dangerous_inner_html: crate::features::icons::RESET }
                            }
                            for swatch in super::workspace_menus::accent_swatches() {
                                button {
                                    key: "{swatch}",
                                    r#type: "button",
                                    class: "dxf-swatch",
                                    style: "--swatch: {swatch};",
                                    aria_label: "{swatch}",
                                    title: "{swatch}",
                                    aria_pressed: current.accent.as_deref().is_some_and(|a| a.eq_ignore_ascii_case(swatch)).to_string(),
                                    onclick: move |_| update(&move |s| s.accent = Some(swatch.to_string())),
                                }
                            }
                            label {
                                class: "dxf-swatch dxf-swatch-icon",
                                title: crate::i18n::text("Custom colour…", &[]),
                                span { class: "dxf-ico", dangerous_inner_html: crate::features::icons::PIPETTE }
                                input {
                                    r#type: "color",
                                    class: "sr-only",
                                    aria_label: crate::i18n::text("Custom colour…", &[]),
                                    value: "{current.accent.clone().unwrap_or_else(|| \"#e0a06a\".into())}",
                                    oninput: move |e| {
                                        let v = e.value();
                                        update(&move |s| s.accent = Some(v.clone()));
                                    },
                                }
                            }
                        }
                        label { class: "dxf-toggle-row mt-3",
                            input {
                                r#type: "checkbox",
                                class: "accent-[var(--accent)]",
                                checked: current.keep_my_accent,
                                onchange: move |e| {
                                    let on = e.checked();
                                    update(&move |s| s.keep_my_accent = on);
                                },
                            }
                            {crate::i18n::text("Use my accent in every guild", &[])}
                        }
                        p { class: "dxf-small mt-1",
                            if current.keep_my_accent {
                                {crate::i18n::text("Guilds that set their own accent are ignored — you see this colour everywhere.", &[])}
                            } else {
                                {crate::i18n::text("A guild that sets its own accent overrides this inside that guild. Your colour comes back in direct messages and on the home screen.", &[])}
                            }
                        }
                    }

                    section { aria_label: crate::i18n::text("Background", &[]),
                        h3 { class: "dxf-label", {crate::i18n::text("Background", &[])} }
                        div { class: "dxf-bg-tiles", role: "group", aria_label: crate::i18n::text("Background", &[]),
                            for (id, label, preview) in BACKGROUND_TILES.iter().copied() {
                                button {
                                    key: "{id}",
                                    r#type: "button",
                                    class: "dxf-bg-tile",
                                    style: "{preview}",
                                    aria_pressed: (current.pattern == id && current.background.is_none()).to_string(),
                                    onclick: move |_| update(&|s| { s.pattern = id.to_string(); s.background = None; }),
                                    span { {crate::i18n::label(label)} }
                                }
                            }
                            BackgroundUpload { err, chosen: current.background.clone() }
                        }
                        if current.background.is_some() {
                            div { class: "dxf-range-row mt-3",
                                label { r#for: "dxf-bg-dim", {crate::i18n::text("Dim", &[])} }
                                input {
                                    id: "dxf-bg-dim",
                                    r#type: "range", min: "0", max: "90",
                                    value: "{current.background_dim}",
                                    oninput: move |e| {
                                        if let Ok(v) = e.value().parse::<u8>() {
                                            update(&move |s| s.background_dim = v);
                                        }
                                    },
                                }
                                span { "{current.background_dim}%" }
                                button {
                                    r#type: "button",
                                    class: "dxf-btn-quiet dxf-btn-sm",
                                    onclick: move |_| update(&|s| s.background = None),
                                    {crate::i18n::text("Remove", &[])}
                                }
                            }
                        }
                        if let Some(e) = err() {
                            p { class: "dxf-small mt-2 text-[var(--danger)]", role: "alert", {crate::i18n::message(&e)} }
                        }
                    }

                    if let (Some(layout), Some(edit_mode)) = (layout, edit_mode) {
                        LayoutSection { layout, edit_mode, open }
                    }

                    details { class: "dxf-disclose",
                        summary {
                            span { class: "min-w-0", {crate::i18n::text("Text & emoji size", &[])} }
                            span { class: "dxf-small", "{sizes}" }
                            span { class: "dxf-ico dxf-disclose-chev", dangerous_inner_html: crate::features::icons::CHEVRON_DOWN }
                        }
                        div { class: "dxf-disclose-body",
                            for (label, kind) in [
                                ("Text size", SizeKind::Text),
                                ("Chat emoji size", SizeKind::Emoji),
                                ("Reaction emoji size", SizeKind::Reaction),
                            ] {
                                {
                                    let (lo, hi) = kind.bounds();
                                    let size = kind.get(&current);
                                    rsx! {
                                        label { key: "{label}", class: "dxf-range-row",
                                            span { class: "min-w-0", {crate::i18n::label(label)} }
                                            input {
                                                r#type: "range", min: "{lo}", max: "{hi}", step: "10", value: "{size}",
                                                oninput: move |e| {
                                                    if let Ok(value) = e.value().parse::<u16>() {
                                                        update(&move |s| kind.set(s, value));
                                                    }
                                                },
                                            }
                                            span { "{size}%" }
                                        }
                                    }
                                }
                            }
                            button {
                                r#type: "button",
                                class: "dxf-btn-quiet dxf-btn-sm self-start",
                                onclick: move |_| update(&|s| { s.text_size_percent = 100; s.emoji_size_percent = 100; s.reaction_size_percent = 100; }),
                                {crate::i18n::text("Reset sizes", &[])}
                            }
                        }
                    }
                }
            }
        }
    }
}

#[component]
fn LayoutSection(
    layout: dioxus_grid_layout::LayoutStore,
    mut edit_mode: Signal<bool>,
    mut open: Signal<bool>,
) -> Element {
    let mut settings = use_context::<Signal<ClientSettings>>();
    let mut update = move |f: &dyn Fn(&mut ClientSettings)| {
        let mut next = settings.read().clone();
        f(&mut next);
        settings.set(next.clone());
        settings::save(&next);
    };
    let current = settings.read().clone();
    let templates = super::workspace::layout_templates();
    rsx! {
        section { aria_label: crate::i18n::text("Layout", &[]),
            h3 { class: "dxf-label", {crate::i18n::text("Layout", &[])} }
            for (name, make, hint) in templates.iter().copied() {
                button {
                    key: "{name}",
                    r#type: "button",
                    class: "dxf-preset",
                    onclick: move |_| super::workspace::apply_template(layout, settings, make, name),
                    strong { {crate::i18n::label(name)} }
                    span { {crate::i18n::label(hint)} }
                }
            }
            div { class: "flex flex-col gap-2 mt-3",
                label { class: "dxf-toggle-row",
                    input { r#type: "checkbox", class: "accent-[var(--accent)]",
                        checked: !current.hide_channels_panel,
                        onchange: move |e| { let on = e.checked(); update(&move |s| s.hide_channels_panel = !on); },
                    }
                    {crate::i18n::text("Channels panel", &[])}
                }
                label { class: "dxf-toggle-row",
                    input { r#type: "checkbox", class: "accent-[var(--accent)]",
                        checked: !current.hide_members_panel,
                        onchange: move |e| { let on = e.checked(); update(&move |s| s.hide_members_panel = !on); },
                    }
                    {crate::i18n::text("Members panel", &[])}
                }
                label { class: "dxf-toggle-row",
                    input { r#type: "checkbox", class: "accent-[var(--accent)]",
                        checked: !current.hide_guild_banner,
                        onchange: move |e| { let on = e.checked(); update(&move |s| s.hide_guild_banner = !on); },
                    }
                    {crate::i18n::text("Guild banner", &[])}
                }
            }
            div { class: "flex items-center gap-2 mt-3 flex-wrap",
                button {
                    r#type: "button",
                    class: "dxf-btn-quiet dxf-btn-sm",
                    aria_pressed: edit_mode().to_string(),
                    // The dialog would cover the panels being dragged; rearranging has its own Done.
                    onclick: move |_| {
                        edit_mode.toggle();
                        if edit_mode() {
                            open.set(false);
                        }
                    },
                    if edit_mode() { {crate::i18n::text("Stop rearranging", &[])} } else { {crate::i18n::text("Rearrange by hand…", &[])} }
                }
                button {
                    r#type: "button",
                    class: "dxf-btn-quiet dxf-btn-sm",
                    onclick: move |_| {
                        let (name, make, _) = templates[0];
                        super::workspace::apply_template(layout, settings, make, name);
                        update(&|s| { s.hide_channels_panel = false; s.hide_members_panel = false; s.hide_guild_banner = false; });
                    },
                    {crate::i18n::text("Reset", &[])}
                }
            }
            p { class: "dxf-small mt-2", {crate::i18n::text("Drag a panel by its top edge, resize from the corner.", &[])} }
        }
    }
}

/// "Your image": the custom background flow as one more tile.
#[component]
fn BackgroundUpload(err: Signal<Option<String>>, chosen: Option<String>) -> Element {
    let settings = use_context::<Signal<ClientSettings>>();
    rsx! {
        label {
            class: "dxf-bg-tile dxf-bg-upload",
            "aria-pressed": chosen.is_some().to_string(),
            style: match &chosen {
                Some(url) => format!("background-image: url('{url}'); background-size: cover; background-position: center;"),
                None => String::new(),
            },
            span { class: "dxf-ico", dangerous_inner_html: crate::features::icons::IMAGE_PLUS }
            span { {crate::i18n::text("Your image", &[])} }
            input {
                r#type: "file",
                accept: "image/*",
                class: "sr-only",
                aria_label: crate::i18n::text("Your image", &[]),
                onchange: move |evt: FormEvent| {
                    let files = evt.files();
                    let mut settings = settings;
                    let mut err = err;
                    spawn(async move {
                        let Some(file) = files.into_iter().next() else { return };
                        match file.read_bytes().await {
                            Ok(bytes) => {
                                if bytes.len() > MAX_BACKGROUND_BYTES {
                                    err.set(Some("Image too large (max 4 MB).".into()));
                                    return;
                                }
                                let mime = file
                                    .content_type()
                                    .filter(|m| m.starts_with("image/"))
                                    .unwrap_or_else(|| "image/png".to_string());
                                let b64 = base64::engine::general_purpose::STANDARD.encode(&bytes);
                                err.set(None);
                                let mut next = settings.read().clone();
                                next.background = Some(format!("data:{mime};base64,{b64}"));
                                settings.set(next.clone());
                                settings::save(&next);
                            }
                            Err(_) => err.set(Some("Couldn't read that file.".into())),
                        }
                    });
                },
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_theme_sits_in_one_group_and_ours_are_all_there() {
        let [(_, ours), (_, classics)] = theme_groups();
        assert_eq!(ours.len(), DISCORDIA_THEMES.len());
        assert_eq!(ours.len() + classics.len(), THEMES.len());
    }
}
