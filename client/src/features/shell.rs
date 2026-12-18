//! What Home and a server's workspace share: the title bar, the rail's
//! labelled tiles, your account button and its menu, and the menu frame they all open.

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
pub fn open_at(
    anchor: Signal<Option<Rc<MountedData>>>,
    mut menu: Signal<Option<At>>,
    beside: bool,
) {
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
    #[props(default)] docked: bool,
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
             const card={docked} && document.querySelector('.dxf-channel-account');\
             if(m.__dxfUnplace)m.__dxfUnplace();\
             const place=()=>{{if(!m.isConnected){{m.__dxfUnplace();return;}}\
               const r=card && card.getBoundingClientRect();\
               if(r){{m.style.width=r.width+'px';\
                 m.previousElementSibling.style.clipPath='polygon(evenodd,0 0,100% 0,100% 100%,0 100%,0 0,'+\
                   r.left+'px '+r.top+'px,'+r.right+'px '+r.top+'px,'+r.right+'px '+r.bottom+'px,'+r.left+'px '+r.bottom+'px,'+r.left+'px '+r.top+'px)';}}\
               const room=r?r.top-8:innerHeight-16;m.style.maxHeight=room+'px';\
               const w=m.offsetWidth,h=Math.min(m.offsetHeight,room);\
               m.style.left=Math.max(8,Math.min(r?r.left:{x},innerWidth-8-w))+'px';\
               m.style.top=Math.max(8,Math.min(r?r.top-h:{y},innerHeight-8-h))+'px';}};\
             const ro=new ResizeObserver(place);ro.observe(m);if(card)ro.observe(card);addEventListener('resize',place);\
             m.__dxfUnplace=()=>{{ro.disconnect();removeEventListener('resize',place);}};place();\
             const f=m.querySelector('.dxf-menu-item:not(:disabled),button:not(:disabled),input');if(f)f.focus();}});"
        ));
    }));
    let trap_id = id.clone();
    rsx! {
        div { class: "dxf-menu-scrim", onclick: move |_| close(), oncontextmenu: move |e| { e.prevent_default(); close(); } }
        div {
            id: "{id}",
            class: if docked { "dxf-menu dxf-modal-in dxf-account-popup" } else { "dxf-menu dxf-modal-in" },
            role: "menu",
            aria_label: "{label}",
            style: if !docked { "left: {at.x}px; top: {at.y}px;" },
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
pub fn TitleBar(#[props(default)] workspace: bool, children: Element) -> Element {
    #[cfg(target_os = "windows")]
    let controls = rsx! { WindowControls {} };
    #[cfg(not(target_os = "windows"))]
    let controls = rsx! {};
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
            crate::app::GromiMark { kind: crate::app::Mark::Small, class: "dxf-title-logo" }
            if cfg!(target_os = "windows") {
                span { class: "dxf-brand-name", {crate::MAIN_WINDOW_TITLE} }
            }
            if workspace { WorkspaceTitle {} }
            div { class: "dxf-grow" }
            div {
                class: "dxf-no-drag flex items-center gap-2 shrink-0",
                onmousedown: move |e| e.stop_propagation(),
                {children}
                {controls}
            }
        }
    }
}

#[component]
fn WorkspaceTitle() -> Element {
    let state = crate::state::use_app_state();
    let title = use_memo(move || {
        let s = state.read();
        if s.dm_mode {
            return Some(crate::i18n::text("Direct messages", &[]));
        }
        s.guilds
            .iter()
            .find(|g| Some(g.id) == s.selected_guild)
            .map(|g| g.name.clone())
    });
    rsx! {
        if let Some(name) = title() {
            div { class: "dxf-title-context", "{name}" }
        }
    }
}

#[cfg(target_os = "windows")]
#[component]
fn WindowControls() -> Element {
    use crate::platform::tao::event::{Event, WindowEvent};
    let window = crate::platform::use_window();
    let id = window.window.id();
    let mut maximized = use_signal(|| window.is_maximized());
    crate::platform::use_wry_event_handler(move |event, _| {
        if matches!(event, Event::WindowEvent { window_id, event: WindowEvent::Resized(_), .. } if *window_id == id)
        {
            let next = window.is_maximized();
            if next != *maximized.peek() {
                maximized.set(next);
            }
        }
    });
    let size_label = if maximized() {
        crate::i18n::text("Restore window", &[])
    } else {
        crate::i18n::text("Maximize", &[])
    };
    rsx! {
        div { class: "dxf-caption",
            button {
                title: crate::i18n::text("Minimize", &[]),
                aria_label: crate::i18n::text("Minimize", &[]),
                onclick: move |_| crate::platform::window().set_minimized(true),
                "\u{e921}"
            }
            button {
                title: "{size_label}", aria_label: "{size_label}",
                onclick: move |_| crate::platform::window().toggle_maximized(),
                if maximized() { "\u{e923}" } else { "\u{e922}" }
            }
            button {
                class: "dxf-caption-close",
                title: crate::i18n::text("Close", &[]),
                aria_label: crate::i18n::text("Close", &[]),
                onclick: move |_| request_window_close(),
                "\u{e8bb}"
            }
        }
    }
}

#[cfg(target_os = "windows")]
fn request_window_close() {
    use crate::platform::tao::platform::windows::WindowExtWindows;
    use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
    use windows::Win32::UI::WindowsAndMessaging::{PostMessageW, WM_CLOSE};
    let window = crate::platform::window();
    let hwnd = HWND(window.window.hwnd() as *mut _);
    // SAFETY: The live window owns this handle. WM_CLOSE carries no pointers
    // and follows the same tray and disconnect path as Alt+F4.
    if let Err(error) = unsafe { PostMessageW(Some(hwnd), WM_CLOSE, WPARAM(0), LPARAM(0)) } {
        tracing::warn!(%error, "could not request window close");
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
    let tip_id = use_tip_id();
    let dashed = if dashed { "dxf-rail-dashed" } else { "" };
    let pulse = if pulse { "dxf-pending" } else { "" };
    let style = tint
        .map(|t| {
            format!("color: {t}; background-color: color-mix(in srgb, {t} 12%, var(--panel2));")
        })
        .unwrap_or_default();
    let name = name.unwrap_or_else(|| label.clone());
    rsx! {
        div { class: "dxf-rail-item",
            if let Some(tip) = tip {
                RailTip { id: tip_id.clone(), "{tip}" }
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
                onmouseenter: { let id = tip_id.clone(); move |_| show_tip(&id, 400) },
                onfocus: { let id = tip_id.clone(); move |_| show_tip(&id, 400) },
                onmouseleave: { let id = tip_id.clone(); move |_| hide_tip(&id) },
                onblur: { let id = tip_id.clone(); move |_| hide_tip(&id) },
                onclick: { let id = tip_id.clone(); move |_| { hide_tip(&id); on_click.call(()) } },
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

/// A rail tile's tooltip. It opens in the browser's top layer: a `fixed` tip inside the
/// rail's grid panel sat under the raised channels panel beside it (trap 22).
#[component]
pub fn RailTip(id: String, children: Element) -> Element {
    rsx! {
        span { id: "{id}", class: "dxf-tip", "popover": "manual", aria_hidden: "true", {children} }
    }
}

pub fn use_tip_id() -> String {
    use std::sync::atomic::{AtomicUsize, Ordering};
    static NEXT: AtomicUsize = AtomicUsize::new(0);
    use_hook(|| format!("dxf-rail-tip-{}", NEXT.fetch_add(1, Ordering::Relaxed)))
}

/// Shows the tip after `delay_ms` beside the host's first button, on its outer side when the rail is docked right.
pub fn show_tip(id: &str, delay_ms: u32) {
    let id = serde_json::to_string(id).unwrap_or_default();
    document::eval(&format!(
        "(()=>{{const t=document.getElementById({id});if(!t||!t.showPopover)return;clearTimeout(t.__d);\
         t.__d=setTimeout(()=>{{const b=t.parentElement&&t.parentElement.querySelector('button');if(!b||!t.isConnected)return;\
         const r=b.getBoundingClientRect();if(!t.matches(':popover-open'))t.showPopover();\
         const right=!!t.closest('[data-dock=right]');\
         t.style.left=(right?Math.max(8,r.left-10-t.offsetWidth):r.right+10)+'px';t.style.top=(r.top+r.height/2)+'px';}},{delay_ms});}})()"
    ));
}

pub fn hide_tip(id: &str) {
    let id = serde_json::to_string(id).unwrap_or_default();
    document::eval(&format!(
        "(()=>{{const t=document.getElementById({id});if(!t)return;clearTimeout(t.__d);if(t.matches(':popover-open'))t.hidePopover();}})()"
    ));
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
            let Some(el) = anchor.peek().clone() else {
                return;
            };
            if let Ok(r) = el.get_client_rect().await {
                at.set(Some(At {
                    x: r.max_x() + 12.0,
                    y: r.min_y(),
                }));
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

#[derive(Clone, Copy, PartialEq)]
pub(super) struct AccountDock {
    pub status: Memo<String>,
    pub menu: Signal<Option<At>>,
    confirm: Signal<bool>,
}

pub(super) fn use_account_dock(status: Memo<String>) -> AccountDock {
    AccountDock {
        status,
        menu: use_signal(|| None),
        confirm: use_signal(|| false),
    }
}

impl AccountDock {
    pub fn toggle(mut self) {
        if self.menu.peek().is_some() {
            self.menu.set(None);
        } else {
            super::focus::remember_opener();
            self.confirm.set(false);
            self.menu.set(Some(At { x: 0.0, y: 0.0 }));
        }
    }
}

#[component]
pub(super) fn AccountButton(
    mut appearance_open: Signal<bool>,
    #[props(default)] dock: Option<AccountDock>,
    identity: Identity,
    on_sign_out: EventHandler<()>,
    /// Your status and how to change it; only a session saves one.
    #[props(default)]
    status: Option<(String, EventHandler<&'static str>)>,
    #[props(default)] on_edit_profile: Option<EventHandler<()>>,
    children: Element,
) -> Element {
    let mut state = use_app_state();
    let anchor = use_anchor();
    let local_menu = use_signal(|| None::<At>);
    let local_confirm = use_signal(|| false);
    let mut menu = dock.map_or(local_menu, |d| d.menu);
    let mut confirm_sign_out = dock.map_or(local_confirm, |d| d.confirm);
    let mut copied = use_signal(|| false);
    let (relay_label, relay_detail, relay_dot) = relay_status();
    let npub = identity.npub();
    let short = format!(
        "{}…{}",
        &npub[..9.min(npub.len())],
        &npub[npub.len().saturating_sub(4)..]
    );
    rsx! {
        if dock.is_none() {
            button {
                r#type: "button",
                class: "dxf-pill-btn dxf-account-btn",
                aria_label: crate::i18n::text("Your account: {0}", std::slice::from_ref(&identity.display_name)),
                aria_haspopup: "menu",
                aria_expanded: menu().is_some().to_string(),
                onmounted: move |e| {
                    let mut anchor = anchor;
                    anchor.set(Some(e.data()));
                },
                onclick: move |_| {
                    copied.set(false);
                    confirm_sign_out.set(false);
                    open_at(anchor, menu, false)
                },
                crate::features::profiles::Avatar {
                    account: true,
                    pubkey: identity.pubkey.clone(),
                    name: identity.display_name.clone(),
                    size: "w-6 h-6",
                    text: "text-[10px]",
                }
                span { class: "dxf-account-name", aria_hidden: "true", "{identity.display_name}" }
                span { class: "dxf-status-dot", style: "background-color: {relay_dot};", aria_hidden: "true" }
            }
        }
        if let Some(at) = menu() {
            Menu {
                id: "dxf-account-menu",
                docked: dock.is_some(),
                at,
                label: crate::i18n::text("Your account", &[]),
                on_close: move |_| menu.set(None),
                div { class: "dxf-menu-group",
                    if dock.is_none() {
                        div { class: "dxf-menu-head flex items-center gap-3",
                            crate::features::profiles::Avatar {
                                account: true,
                                pubkey: identity.pubkey.clone(),
                                name: identity.display_name.clone(),
                                size: "w-9 h-9",
                            }
                            div { class: "dxf-grow min-w-0",
                                div { class: "dxf-menu-title", "{identity.display_name}" }
                                div { class: "dxf-menu-sub dxf-mono", title: "{npub}", "{short}" }
                            }
                            button {
                                r#type: "button",
                                class: "dxf-icon-btn",
                                aria_label: if copied() { crate::i18n::text("Copied", &[]) } else { crate::i18n::text("Copy", &[]) },
                                title: "{npub}",
                                onclick: {
                                    let npub = npub.clone();
                                    move |_| copied.set(crate::clipboard::copy_text(&npub))
                                },
                                span { class: "dxf-ico dxf-ico-sm", dangerous_inner_html: if copied() { icons::CHECK } else { icons::COPY } }
                            }
                        }
                    }
                    if let Some((current, on_status)) = status.clone() {
                        div { class: "dxf-menu-title px-2.5 py-1.5", {crate::i18n::text("Status", &[])} }
                        div { class: "dxf-status-pick", role: "group", aria_label: crate::i18n::text("Status", &[]),
                            for (id, label) in crate::profile_editor::STATUSES {
                                button {
                                    key: "{id}",
                                    r#type: "button",
                                    class: "dxf-status-chip",
                                    aria_pressed: (current == id).to_string(),
                                    onclick: move |_| on_status.call(id),
                                    span { class: "dxf-status-dot", style: "background-color: {crate::features::profiles::status_color(id)};" }
                                    {crate::i18n::label(label)}
                                }
                            }
                        }
                    }
                    div { class: "dxf-menu-sub flex items-center gap-2 px-2.5 pb-1.5", title: "{relay_detail}",
                        span { class: "dxf-status-dot", style: "background-color: {relay_dot};" }
                        "{relay_label}"
                    }
                }
                div { class: "dxf-menu-group",
                    if let Some(on_edit_profile) = on_edit_profile {
                        MenuItem {
                            label: crate::i18n::text("Edit profile", &[]),
                            icon: icons::PENCIL,
                            onclick: move |_| {
                                menu.set(None);
                                on_edit_profile.call(());
                            },
                        }
                    }
                    MenuItem {
                        label: crate::i18n::text("Agents", &[]),
                        icon: icons::BOT,
                        onclick: move |_| {
                            menu.set(None);
                            state.write().agents_open = true;
                        },
                    }
                    MenuItem {
                        label: crate::i18n::text("Appearance", &[]),
                        icon: icons::PALETTE,
                        onclick: move |_| {
                            menu.set(None);
                            appearance_open.set(true);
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
                div { class: "dxf-menu-group",
                    if confirm_sign_out() {
                        p { class: "dxf-menu-sub px-2.5 py-1.5", role: "alert",
                            {crate::i18n::text("Sign out. The key stays on this machine — the setup screen lists it again.", &[])}
                        }
                        div { class: "flex justify-end gap-2 px-2.5 pb-1.5",
                            button { r#type: "button", class: "dxf-btn-quiet dxf-btn-sm", onclick: move |_| confirm_sign_out.set(false),
                                {crate::i18n::text("Cancel", &[])}
                            }
                            button {
                                r#type: "button",
                                class: "dxf-btn-danger dxf-btn-sm",
                                onclick: move |_| {
                                    menu.set(None);
                                    on_sign_out.call(());
                                },
                                {crate::i18n::text("Sign out", &[])}
                            }
                        }
                    } else {
                        MenuItem {
                            label: crate::i18n::text("Sign out", &[]),
                            icon: icons::LOG_OUT,
                            tone: "dxf-danger",
                            onclick: move |_| confirm_sign_out.set(true),
                        }
                    }
                }
            }
        }
    }
}

#[test]
fn docked_account_keeps_audio_controls_live_while_open() {
    use crate::render_check::Checked;
    use dioxus::core::{AttributeValue, Mutation};
    dioxus::html::set_event_converter(Box::new(dioxus::html::SerializedHtmlEventConverter));
    let mut dom = VirtualDom::new(|| {
        let identity = use_context_provider(|| {
            Identity::restore_from_private_key("01".repeat(32), "Owner").unwrap()
        });
        provide_context(use_signal(crate::state::AppState::empty));
        provide_context(use_signal(crate::settings::ClientSettings::default));
        provide_context(crate::state::GatewayTx(
            tokio::sync::mpsc::unbounded_channel().0,
        ));
        provide_context(super::voice::VoiceTx(
            tokio::sync::mpsc::unbounded_channel().0,
        ));
        provide_context(crate::nostr::service::NostrTx::test_channel());
        let status = use_callback(|_: &'static str| {});
        let appearance_open = use_signal(|| false);
        let dock = use_account_dock(use_memo(|| "online".to_string()));
        rsx! {
            AccountButton { identity, dock, appearance_open, status: Some(("online".into(), status)), on_sign_out: |_| {} }
            super::channels::UserPanel { account: dock }
            if appearance_open() {
                super::appearance::AppearanceDialog { open: appearance_open }
            }
        }
    });
    let initial = dom.rebuild_to_vec();
    let button = |render: &dioxus::core::Mutations, label: &str| {
        render
            .edits
            .iter()
            .find_map(|edit| match edit {
                Mutation::SetAttribute {
                    name: "aria-label",
                    value: AttributeValue::Text(value),
                    id,
                    ..
                } if *value == crate::i18n::text(label, &[]) => Some(*id),
                _ => None,
            })
            .unwrap_or_else(|| panic!("Missing {label}"))
    };
    let click = |dom: &VirtualDom, id| {
        let data: Rc<dyn std::any::Any> = Rc::new(dioxus::html::PlatformEventData::new(Box::new(
            dioxus::html::SerializedMouseData::default(),
        )));
        dom.runtime()
            .handle_event("click", Event::new(data, true), id);
    };
    let toggle = button(
        &initial,
        &crate::i18n::text("Your account: {0}", &["Owner".into()]),
    );
    click(&dom, toggle);
    let opened = dom.render_checked();
    assert!(opened.edits.iter().any(|edit| matches!(edit,
        Mutation::SetAttribute { name: "id", value: AttributeValue::Text(value), .. } if value == "dxf-account-menu"
    )));
    // Dioxus fills sibling slots in a template from right to left.
    let labels: Vec<_> = opened
        .edits
        .iter()
        .rev()
        .filter_map(|edit| match edit {
            Mutation::SetText { value, .. } | Mutation::CreateTextNode { value, .. } => {
                Some(value.as_str())
            }
            _ => None,
        })
        .collect();
    let appearance = crate::i18n::text("Appearance", &[]);
    let settings = crate::i18n::text("Settings", &[]);
    assert!(
        labels
            .windows(2)
            .any(|pair| pair == [appearance.as_str(), settings.as_str()]),
        "Expected {appearance} immediately before {settings} in {labels:?}"
    );
    for label in ["Mute mic", "deafen"] {
        let id = button(&initial, label);
        click(&dom, id);
        assert!(dom.render_checked().edits.iter().any(|edit| matches!(edit,
            Mutation::SetAttribute { name: "aria-pressed", value: AttributeValue::Text(value), id: changed, .. }
            if *changed == id && value == "true"
        )));
    }
    let appearance_id = opened.edits.iter().take_while(|edit| !matches!(edit,
        Mutation::SetText { value, .. } | Mutation::CreateTextNode { value, .. } if *value == appearance
    )).filter_map(|edit| match edit {
        Mutation::NewEventListener { name, id } if name == "click" => Some(*id),
        _ => None,
    }).last().unwrap();
    click(&dom, appearance_id);
    let dialog = dom.render_checked();
    assert!(dialog.edits.iter().any(|edit| matches!(edit,
        Mutation::SetAttribute { name: "aria-expanded", value: AttributeValue::Text(value), id, .. }
        if *id == toggle && value == "false"
    )));
    let close = button(&dialog, "Close appearance");
    click(&dom, close);
    assert!(
        dom.render_checked()
            .edits
            .iter()
            .any(|edit| matches!(edit, Mutation::ReplaceWith { .. } | Mutation::Remove { .. }))
    );
}
