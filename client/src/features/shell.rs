//! What Home and a server's workspace share: the title bar, the rail's
//! labelled tiles, your avatar's menu, and the menu frame they all open.

use std::rc::Rc;

use dioxus::prelude::*;

use crate::features::icons;
use crate::identity::Identity;
use crate::state::use_app_state;

/// Where a menu opens: beside the control that opened it.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct At {
    pub x: f64,
    pub y: f64,
}

/// Remembers a control's element so a menu can open beside it, also when Enter or Space pressed it.
pub fn use_anchor() -> Signal<Option<Rc<MountedData>>> {
    use_signal(|| None)
}

/// Opens `menu` beside `anchor`: to its right when `beside`, else below it.
pub fn open_at(anchor: Signal<Option<Rc<MountedData>>>, mut menu: Signal<Option<At>>, beside: bool) {
    super::focus::remember_opener();
    spawn(async move {
        let Some(el) = anchor.peek().clone() else {
            menu.set(Some(At { x: 8.0, y: 8.0 }));
            return;
        };
        let at = match el.get_client_rect().await {
            Ok(r) if beside => At {
                x: r.max_x() + 8.0,
                y: r.min_y(),
            },
            Ok(r) => At {
                x: r.min_x(),
                y: r.max_y() + 6.0,
            },
            Err(_) => At { x: 8.0, y: 8.0 },
        };
        menu.set(Some(at));
    });
}

/// A menu that holds focus while open: Tab and the arrows stay inside, Escape
/// or a click outside closes it, and focus goes back to what opened it.
#[component]
pub fn Menu(
    #[props(into)] id: String,
    at: At,
    #[props(into)] label: String,
    on_close: EventHandler<()>,
    children: Element,
) -> Element {
    // Focus goes back however the menu ends, an item included; Escape and a click outside only close it.
    use_drop(super::focus::restore_opener);
    let close = move || on_close.call(());
    let id_js = serde_json::to_string(&id).unwrap_or_default();
    // Kept inside the window whenever it or its content changes size. offsetWidth/Height,
    // not the client rect: the opening animation draws it scaled down for its first frames.
    use_effect(use_reactive((&at,), move |(at,)| {
        let (x, y) = (at.x, at.y);
        document::eval(&format!(
            "requestAnimationFrame(()=>{{const m=document.getElementById({id_js});if(!m)return;\
             if(m.__dxfUnplace)m.__dxfUnplace();\
             const place=()=>{{if(!m.isConnected){{m.__dxfUnplace();return;}}\
               const room=innerHeight-16;m.style.maxHeight=room+'px';\
               const w=m.offsetWidth,h=Math.min(m.offsetHeight,room);\
               m.style.left=Math.max(8,Math.min({x},innerWidth-8-w))+'px';\
               m.style.top=Math.max(8,Math.min({y},innerHeight-8-h))+'px';}};\
             const ro=new ResizeObserver(place);ro.observe(m);addEventListener('resize',place);\
             m.__dxfUnplace=()=>{{ro.disconnect();removeEventListener('resize',place);}};place();\
             const f=m.querySelector('.dxf-menu-item:not(:disabled),button:not(:disabled),input');if(f)f.focus();}});"
        ));
    }));
    let trap_id = id.clone();
    rsx! {
        div { class: "dxf-menu-scrim", onclick: move |_| close(), oncontextmenu: move |e| { e.prevent_default(); close(); } }
        div {
            id: "{id}",
            class: "dxf-menu dxf-modal-in",
            role: "menu",
            aria_label: "{label}",
            style: "left: {at.x}px; top: {at.y}px;",
            onclick: move |e| e.stop_propagation(),
            onkeydown: move |e| {
                if super::focus::menu_keys(&e, &trap_id) {
                    close();
                }
            },
            {children}
        }
    }
}

#[component]
pub fn MenuItem(
    #[props(into)] label: String,
    icon: &'static str,
    #[props(default)] tone: &'static str,
    #[props(default)] end: Option<String>,
    #[props(default)] disabled: bool,
    onclick: EventHandler<()>,
) -> Element {
    rsx! {
        button {
            r#type: "button",
            role: "menuitem",
            class: "dxf-menu-item {tone}",
            disabled,
            onclick: move |_| onclick.call(()),
            span { class: "dxf-ico dxf-ico-sm", dangerous_inner_html: icon }
            span { class: "dxf-grow", "{label}" }
            if let Some(end) = end {
                span { class: "dxf-menu-end", "{end}" }
            }
        }
    }
}

/// The window's own bar: the native controls sit over its left end on macOS.
#[component]
pub fn TitleBar(children: Element) -> Element {
    let clear = if cfg!(target_os = "macos") {
        "padding-left: 76px;"
    } else {
        ""
    };
    rsx! {
        div {
            class: "dxf-titlebar dxf-drag-region shrink-0",
            style: "{clear}",
            onmousedown: move |_| crate::app::start_window_drag(),
            // Windows draws its own title bar with the name and icon above ours.
            if !cfg!(target_os = "windows") {
                crate::app::DiscordiaLogo { class: "w-5 h-5 shrink-0", compact: false }
                span { class: "dxf-titlebar-title", "Discordia" }
            }
            div { class: "dxf-grow" }
            div {
                class: "dxf-no-drag flex items-center gap-2 shrink-0",
                onmousedown: move |e| e.stop_propagation(),
                {children}
            }
        }
    }
}

#[component]
pub fn AppearanceToggle(open: Signal<bool>) -> Element {
    rsx! {
        button {
            r#type: "button",
            id: "dxf-appearance-toggle",
            class: "dxf-pill-btn",
            aria_pressed: open().to_string(),
            title: crate::i18n::text("Theme, accent, background and layout", &[]),
            onclick: move |_| open.toggle(),
            span { class: "dxf-ico dxf-ico-sm", dangerous_inner_html: icons::PALETTE }
            {crate::i18n::text("Appearance", &[])}
        }
    }
}

/// A rail tile, labelled under it unless `label` is empty. `label` is also its accessible name unless `name` says more.
#[component]
pub fn RailTile(
    #[props(into)] label: String,
    #[props(default)] name: Option<String>,
    #[props(default)] tip: Option<String>,
    #[props(default)] pressed: Option<bool>,
    #[props(default)] dashed: bool,
    #[props(default)] count: Option<String>,
    #[props(default)] dot: Option<String>,
    #[props(default)] pulse: bool,
    #[props(default)] expanded: Option<bool>,
    #[props(default)] tint: Option<String>,
    #[props(default)] anchor: Option<Signal<Option<Rc<MountedData>>>>,
    on_click: EventHandler<()>,
    #[props(default)] on_menu: Option<EventHandler<MouseEvent>>,
    children: Element,
) -> Element {
    let mut tip_at = use_signal(|| (0.0f64, 0.0f64));
    let dashed = if dashed { "dxf-rail-dashed" } else { "" };
    let pulse = if pulse { "dxf-pending" } else { "" };
    let style = tint
        .map(|t| format!("color: {t}; background-color: color-mix(in srgb, {t} 12%, var(--panel2));"))
        .unwrap_or_default();
    let name = name.unwrap_or_else(|| label.clone());
    rsx! {
        div { class: "dxf-rail-item dxf-tip-host dxf-tip-quick",
            if let Some(tip) = tip {
                span { class: "dxf-tip", style: "left: {tip_at().0}px; top: {tip_at().1}px;", "{tip}" }
            }
            button {
                r#type: "button",
                class: "dxf-rail-tile {dashed} {pulse}",
                style: "{style}",
                aria_label: "{name}",
                aria_pressed: pressed.map(|p| p.to_string()),
                aria_expanded: expanded.map(|p| p.to_string()),
                aria_haspopup: expanded.map(|_| "menu"),
                onmounted: move |e| {
                    if let Some(mut anchor) = anchor {
                        anchor.set(Some(e.data()));
                    }
                },
                onmouseenter: move |e: MouseEvent| {
                    let c = e.client_coordinates();
                    tip_at.set((c.x + 18.0, c.y));
                },
                onclick: move |_| on_click.call(()),
                oncontextmenu: move |e| {
                    if let Some(menu) = on_menu {
                        e.prevent_default();
                        menu.call(e);
                    }
                },
                {children}
                if let Some(count) = count {
                    span { class: "dxf-rail-count", aria_hidden: "true", "{count}" }
                }
                if let Some(dot) = dot {
                    span { class: "dxf-rail-dot", style: "background-color: {dot};", aria_hidden: "true" }
                }
            }
            if !label.is_empty() {
                span { class: "dxf-rail-label", aria_hidden: "true", "{label}" }
            }
        }
    }
}

pub fn unread_badge(n: u32) -> Option<String> {
    match n {
        0 => None,
        1..=99 => Some(n.to_string()),
        _ => Some("99+".into()),
    }
}

/// Messages: every DM and the Social window, which need no server.
#[component]
pub fn MessagesTile(pressed: bool, on_open: EventHandler<()>) -> Element {
    let state = use_app_state();
    let unread = state.read().dm_unread_total();
    let label = crate::i18n::text("Messages", &[]);
    let name = if unread > 0 {
        format!("{label} {unread}")
    } else {
        label.clone()
    };
    rsx! {
        RailTile {
            label,
            name,
            pressed,
            count: unread_badge(unread),
            on_click: move |_| on_open.call(()),
            span { class: "dxf-ico", dangerous_inner_html: icons::CHAT }
        }
    }
}

/// Add server: opens the dialog (1b). On Home, a first-run hint points at it once.
#[component]
pub fn AddServerTile(#[props(default)] hint: bool) -> Element {
    let add = use_context::<super::add_server::AddServer>();
    let mut settings = use_context::<Signal<crate::settings::ClientSettings>>();
    let anchor = use_anchor();
    let mut at = use_signal(|| None::<At>);
    let mut done = move || {
        if !settings.peek().add_server_hint_done {
            let mut next = settings.peek().clone();
            next.add_server_hint_done = true;
            settings.set(next.clone());
            crate::settings::save(&next);
        }
    };
    let show_hint = hint && !settings.read().add_server_hint_done;
    use_effect(move || {
        if !show_hint {
            return;
        }
        spawn(async move {
            let Some(el) = anchor.peek().clone() else { return };
            if let Ok(r) = el.get_client_rect().await {
                at.set(Some(At { x: r.max_x() + 12.0, y: r.min_y() }));
            }
        });
    });
    rsx! {
        RailTile {
            label: "",
            name: crate::i18n::text("Add a server", &[]),
            tip: crate::i18n::text("Add a server", &[]),
            dashed: true,
            anchor,
            on_click: move |_| {
                done();
                add.open(super::add_server::AddView::Code);
            },
            span { class: "dxf-ico", dangerous_inner_html: icons::SERVER }
        }
        if show_hint {
            if let Some(at) = at() {
                div {
                    class: "dxf-hint-bubble fade-in flex items-start gap-2",
                    role: "note",
                    style: "left: {at.x}px; top: {at.y}px;",
                    span { class: "dxf-grow", {crate::i18n::text("Your servers will show up here", &[])} }
                    button {
                        r#type: "button",
                        class: "dxf-icon-btn dxf-icon-btn-sm dxf-icon-btn-quiet",
                        aria_label: crate::i18n::text("Dismiss", &[]),
                        onclick: move |_| done(),
                        span { class: "dxf-ico dxf-ico-sm", dangerous_inner_html: icons::CLOSE }
                    }
                }
            }
        }
    }
}

/// The relays DMs ride on: how many answer, and which.
pub fn relay_status() -> (String, String, &'static str) {
    let state = use_app_state();
    let settings = use_context::<Signal<crate::settings::ClientSettings>>();
    let configured: Vec<String> = {
        let saved = settings.read();
        if saved.dm_relays.is_empty() {
            crate::nostr::relay::DEFAULT_RELAYS
                .iter()
                .map(|s| s.to_string())
                .collect()
        } else {
            saved.dm_relays.clone()
        }
    };
    let up = state.read().nostr_relays_up.clone();
    let relays = up.len();
    let total = configured.len();
    // Three of four is one relay down; the set says which.
    let mut lines: Vec<String> = configured
        .iter()
        .map(|r| {
            let host = r.trim_start_matches("wss://").trim_start_matches("ws://");
            if up.contains(r) {
                crate::i18n::text("· {0} — connected", &[host.to_string()])
            } else {
                crate::i18n::text("· {0} — not connected", &[host.to_string()])
            }
        })
        .collect();
    lines.insert(
        0,
        crate::i18n::text(
            "Direct messages travel over these Nostr relays. One is enough to send and receive.",
            &[],
        ),
    );
    let label = if relays == 0 {
        crate::i18n::text("No relays connected", &[])
    } else {
        crate::i18n::text(
            "{0} of {1} relays connected",
            &[relays.to_string(), total.to_string()],
        )
    };
    let dot = if relays == 0 {
        "var(--danger)"
    } else if relays < total {
        "var(--warn)"
    } else {
        "var(--up)"
    };
    (label, lines.join("\n"), dot)
}

/// Your avatar at the rail's foot, and its menu: Agents, Settings, the relays,
/// then whatever the shell adds (`children`).
#[component]
pub fn AccountFoot(identity: Identity, children: Element) -> Element {
    let mut state = use_app_state();
    let anchor = use_anchor();
    let mut menu = use_signal(|| None::<At>);
    let (relay_label, relay_detail, relay_dot) = relay_status();
    let npub = identity.npub();
    let short = format!("{}…{}", &npub[..9.min(npub.len())], &npub[npub.len().saturating_sub(4)..]);
    let you = crate::i18n::text("You", &[]);
    rsx! {
        div { class: "dxf-rail-item",
            button {
                r#type: "button",
                class: "dxf-rail-avatar",
                aria_label: crate::i18n::text("Your account: {0}", std::slice::from_ref(&identity.display_name)),
                aria_haspopup: "menu",
                aria_expanded: menu().is_some().to_string(),
                onmounted: move |e| {
                    let mut anchor = anchor;
                    anchor.set(Some(e.data()));
                },
                onclick: move |_| open_at(anchor, menu, true),
                crate::features::profiles::Avatar {
                    account: true,
                    pubkey: identity.pubkey.clone(),
                    name: identity.display_name.clone(),
                    size: "w-10 h-10",
                    text: "text-sm",
                }
            }
            span { class: "dxf-rail-label", aria_hidden: "true", "{you}" }
        }
        if let Some(at) = menu() {
            Menu {
                id: "dxf-account-menu",
                at,
                label: crate::i18n::text("Your account", &[]),
                on_close: move |_| menu.set(None),
                div { class: "dxf-menu-group",
                    div { class: "dxf-menu-head flex items-center gap-3",
                        crate::features::profiles::Avatar {
                            account: true,
                            pubkey: identity.pubkey.clone(),
                            name: identity.display_name.clone(),
                            size: "w-9 h-9",
                        }
                        div { class: "dxf-grow",
                            div { class: "dxf-menu-title", "{identity.display_name}" }
                            div { class: "dxf-menu-sub dxf-mono", title: "{npub}", "{short}" }
                        }
                    }
                    div { class: "dxf-menu-sub flex items-center gap-2 px-2.5 pb-1.5", title: "{relay_detail}",
                        span { class: "dxf-status-dot", style: "background-color: {relay_dot};" }
                        "{relay_label}"
                    }
                }
                div { class: "dxf-menu-group",
                    MenuItem {
                        label: crate::i18n::text("Agents", &[]),
                        icon: icons::BOT,
                        onclick: move |_| {
                            menu.set(None);
                            state.write().agents_open = true;
                        },
                    }
                    MenuItem {
                        label: crate::i18n::text("Settings", &[]),
                        icon: icons::GEAR,
                        onclick: move |_| {
                            menu.set(None);
                            state.write().audio_settings = true;
                        },
                    }
                }
                {children}
            }
        }
    }
}
