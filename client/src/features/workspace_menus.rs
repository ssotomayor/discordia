//! The server menu (2b), opened from the server chip, and the guild menu (2c),
//! opened from a guild tile or the guild's name. Mounted at the workspace root
//! (CLAUDE.md trap 22), so the rail and the channels panel only ask for them.

use dioxus::prelude::*;

use crate::features::icons;
use crate::features::shell::{At, Menu, MenuItem};
use crate::protocol::{ClientMessage, Id, Permission};
use crate::state::{ConnectionStatus, GuildDialog, SessionMode, use_app_state, use_gateway};

#[derive(Clone, Copy)]
pub struct WorkspaceMenus {
    pub server: Signal<Option<At>>,
    pub guild: Signal<Option<(Id, At)>>,
    /// The guild whose Create channel form is open in the channels panel.
    pub create_channel: Signal<Option<Id>>,
}

pub fn use_workspace_menus() -> WorkspaceMenus {
    let server = use_signal(|| None);
    let guild = use_signal(|| None);
    let create_channel = use_signal(|| None);
    use_context_provider(|| WorkspaceMenus {
        server,
        guild,
        create_channel,
    })
}

impl WorkspaceMenus {
    /// From a right-click: the pointer is where the menu goes.
    pub fn open_guild(mut self, guild: Id, at: At) {
        super::focus::remember_opener();
        self.guild.set(Some((guild, at)));
    }
}

#[component]
pub fn MenuHost(on_disconnect: EventHandler<()>) -> Element {
    let menus = use_context::<WorkspaceMenus>();
    let mut server = menus.server;
    let mut guild = menus.guild;
    rsx! {
        if let Some(at) = server() {
            ServerMenu { at, on_close: move |_| server.set(None), on_disconnect }
        }
        if let Some((gid, at)) = guild() {
            GuildMenu { key: "{gid}", guild_id: gid, at, on_close: move |_| guild.set(None) }
        }
    }
}

/// The chip at the top of the connected server's capsule: a server icon carrying the
/// connection dot, a short name and ⌄, framed like a button so the menu behind it is found.
#[component]
pub fn ServerChip() -> Element {
    let state = use_app_state();
    let rail = use_context::<super::server_rail::ServerRail>();
    let menus = use_context::<WorkspaceMenus>();
    let anchor = super::shell::use_anchor();
    let server = rail.current_server();
    let label = state
        .read()
        .server_info
        .name
        .clone()
        .filter(|n| !n.trim().is_empty())
        .unwrap_or_else(|| server.label());
    let status = state.read().status;
    let (dot, said) = status_dot(status);
    let short = crate::rail::chip_name(&label);
    let open = menus.server.read().is_some();
    let tip_id = super::shell::use_tip_id();
    let tip = crate::i18n::text(
        "{0} · {1} — click for server options",
        &[label.clone(), said.clone()],
    );
    rsx! {
        div { class: "dxf-server-chip-wrap",
            super::shell::RailTip { id: tip_id.clone(), "{tip}" }
            button {
                r#type: "button",
                class: "dxf-server-chip",
                aria_label: crate::i18n::text("{0}, {1}: server menu", &[label.clone(), said.clone()]),
                aria_haspopup: "menu",
                aria_expanded: open.to_string(),
                onmounted: move |e| {
                    let mut anchor = anchor;
                    anchor.set(Some(e.data()));
                },
                onmouseenter: { let id = tip_id.clone(); move |_| super::shell::show_tip(&id, 400) },
                onfocus: { let id = tip_id.clone(); move |_| super::shell::show_tip(&id, 400) },
                onmouseleave: { let id = tip_id.clone(); move |_| super::shell::hide_tip(&id) },
                onblur: { let id = tip_id.clone(); move |_| super::shell::hide_tip(&id) },
                onclick: { let id = tip_id.clone(); move |_| {
                    super::shell::hide_tip(&id);
                    super::shell::open_at(anchor, menus.server, true);
                } },
                span { class: "dxf-server-chip-icon",
                    span { class: "dxf-ico", dangerous_inner_html: icons::SERVER }
                    span { class: "dxf-rail-dot", style: "background-color: {dot};" }
                }
                span { class: "dxf-server-chip-name",
                    span { "{short}" }
                    span { class: "dxf-ico dxf-chev", dangerous_inner_html: icons::CHEVRON_DOWN }
                }
            }
        }
    }
}

fn status_dot(status: ConnectionStatus) -> (&'static str, String) {
    match status {
        ConnectionStatus::Ready => ("var(--up)", crate::i18n::text("Connected", &[])),
        ConnectionStatus::Reconnecting => ("var(--warn)", crate::i18n::text("Reconnecting…", &[])),
        _ => ("var(--warn)", crate::i18n::text("Connecting…", &[])),
    }
}

/// What the connection is, in words: "Connected · Direct · IPv4".
fn connection_line(s: &crate::state::AppState) -> String {
    let (_, said) = status_dot(s.status);
    let route = if s.host_info.is_some() {
        Some(crate::i18n::text("Hosted here", &[]))
    } else {
        s.gateway_route
            .clone()
            .map(|r| crate::i18n::label(&r).to_owned())
            .or_else(|| {
                Some(crate::i18n::text(
                    match s.transport {
                        crate::state::Transport::Loopback => "local",
                        crate::state::Transport::Quic => "direct",
                        crate::state::Transport::QuicRelayed => "relayed",
                        crate::state::Transport::Proxied => "proxied",
                    },
                    &[],
                ))
            })
    };
    match route {
        Some(route) => format!("{said} · {route}"),
        None => said,
    }
}

#[component]
fn ServerMenu(at: At, on_close: EventHandler<()>, on_disconnect: EventHandler<()>) -> Element {
    let mut state = use_app_state();
    let rail = use_context::<super::server_rail::ServerRail>();
    let mode = use_context::<SessionMode>();
    let mut copied = use_signal(|| false);
    let server = rail.current_server();
    let s = state.read();
    let name = s
        .server_info
        .name
        .clone()
        .filter(|n| !n.trim().is_empty())
        .unwrap_or_else(|| server.label());
    let line = connection_line(&s);
    let host = s.host_info.clone();
    let settings_shown = crate::server_settings_form::shown(&s);
    drop(s);
    let via = match &mode {
        SessionMode::ByCode { rendezvous_url, .. } => {
            Some(crate::settings::rendezvous_label(rendezvous_url))
        }
        SessionMode::SelfHost {
            rendezvous_url: Some(r),
            ..
        } => Some(crate::settings::rendezvous_label(r)),
        _ => None,
    };
    // What a friend types: the code where there is one, else the address dialled.
    let invite = match &mode {
        SessionMode::ByCode { code, .. } => Some(code.clone()),
        SessionMode::Remote { server_url } => Some(server_url.clone()),
        SessionMode::SelfHost { .. } => host.as_ref().and_then(|h| h.shortcode.clone()),
    };
    let key = rail.current_key();

    rsx! {
        Menu {
            id: "dxf-server-menu",
            at,
            label: crate::i18n::text("Server menu", &[]),
            on_close,
            div { class: "dxf-menu-head",
                div { class: "dxf-menu-title", "{name}" }
                div { class: "dxf-menu-sub", "{line}" }
                if let Some(via) = via {
                    div { class: "dxf-menu-sub", {crate::i18n::text("via {0}", &[via])} }
                }
            }
            if let Some(code) = invite {
                div { class: "dxf-code-row",
                    code { class: "dxf-mono", "{code}" }
                    button {
                        r#type: "button",
                        class: "dxf-btn-quiet dxf-btn-sm",
                        aria_label: crate::i18n::text("Copy the invite code", &[]),
                        onclick: move |_| copied.set(crate::clipboard::copy_text(&code)),
                        span { class: "dxf-ico dxf-ico-sm", dangerous_inner_html: icons::COPY }
                        if copied() { {crate::i18n::text("Copied", &[])} } else { {crate::i18n::text("Copy", &[])} }
                    }
                }
            }
            if host.is_some() {
                div { class: "dxf-menu-group",
                    super::workspace::HostBanner { stacked: true }
                }
            }
            div { class: "dxf-menu-group flex flex-col items-start gap-1 px-1.5",
                super::workspace::ConnectionBadges {}
            }
            div { class: "dxf-menu-group",
                if settings_shown {
                    button {
                        r#type: "button",
                        role: "menuitem",
                        class: "dxf-menu-item dxf-only",
                        onclick: move |_| {
                            on_close.call(());
                            state.write().server_settings_open = true;
                        },
                        span { class: "dxf-ico dxf-ico-sm", dangerous_inner_html: icons::SERVER }
                        span { class: "dxf-grow", {crate::i18n::text("Server settings", &[])} }
                        super::owner_badge::OnlyBadge { only: super::owner_badge::Only::ServerOwner }
                    }
                }
                MenuItem {
                    label: crate::i18n::text("Your connection", &[]),
                    icon: icons::NETWORK,
                    onclick: move |_| {
                        on_close.call(());
                        state.write().topology_open = true;
                    },
                }
                MenuItem {
                    label: crate::i18n::text("New guild", &[]),
                    icon: icons::PLUS,
                    onclick: move |_| {
                        on_close.call(());
                        state.write().guild_dialog = Some(GuildDialog::AddGuild);
                    },
                }
            }
            div { class: "dxf-menu-group",
                MenuItem {
                    label: crate::i18n::text("Remove from rail", &[]),
                    icon: icons::EYE_OFF,
                    onclick: move |_| {
                        on_close.call(());
                        rail.remove(&key);
                        on_disconnect.call(());
                    },
                }
                MenuItem {
                    label: crate::i18n::text("Disconnect", &[]),
                    icon: icons::POWER,
                    tone: "dxf-danger",
                    onclick: move |_| {
                        on_close.call(());
                        on_disconnect.call(());
                    },
                }
            }
        }
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Confirm {
    Delete,
    Leave,
    Transfer,
}

/// The guild's colours to pick from: each theme's accent, once.
pub(super) fn accent_swatches() -> Vec<&'static str> {
    let mut out: Vec<&'static str> = Vec::new();
    for theme in crate::themes::THEMES {
        if !out.contains(&theme.swatch) {
            out.push(theme.swatch);
        }
    }
    out
}

#[component]
fn GuildMenu(guild_id: Id, at: At, on_close: EventHandler<()>) -> Element {
    let mut state = use_app_state();
    let gateway = use_gateway();
    let settings = use_context::<Signal<crate::settings::ClientSettings>>();
    let menus = use_context::<WorkspaceMenus>();
    let mut confirming = use_signal(|| None::<Confirm>);
    let s = state.read();
    let Some(guild) = s.guilds.iter().find(|g| g.id == guild_id).cloned() else {
        return rsx! {};
    };
    let crate::rail::GuildPowers {
        is_owner,
        manage_guild,
        invite,
        manage_roles,
        is_system,
        can_be_default,
        is_default,
        can_delete,
        ..
    } = crate::rail::guild_powers(&s, guild_id);
    let manage_channels = s.can(guild_id, Permission::ManageChannels);
    let muted = s.guild_muted(guild_id);
    drop(s);
    let current_accent = guild.accent.clone();
    let name = guild.name.clone();
    let close = move || on_close.call(());
    let mut open_dialog = move |dialog: GuildDialog| {
        on_close.call(());
        state.write().guild_dialog = Some(dialog);
    };
    let set_accent = {
        let gateway = gateway.clone();
        move |accent: Option<String>| {
            if let Some(change) =
                crate::accent_color::guild_accent_change(&state.read(), guild_id, accent)
            {
                gateway.send(change);
            }
        }
    };
    let create_gateway = gateway.clone();
    let gw_default = gateway.clone();
    let gw_delete = gateway.clone();
    let gw_leave = gateway.clone();

    rsx! {
        Menu {
            id: "dxf-guild-menu",
            at,
            label: crate::i18n::text("{0} menu", std::slice::from_ref(&name)),
            on_close,
            div { class: "dxf-menu-head",
                div { class: "dxf-menu-title", "{name}" }
            }
            match confirming() {
                Some(Confirm::Delete) => rsx! {
                    div { class: "dxf-menu-group",
                        div { class: "dxf-menu-sub px-2.5 py-1.5", {crate::i18n::text("Delete \"{0}\"? This can't be undone.", std::slice::from_ref(&name))} }
                        div { class: "flex gap-1.5 px-1.5 pb-1",
                            button {
                                r#type: "button",
                                class: "dxf-btn-danger dxf-btn-sm flex-1",
                                onclick: move |_| {
                                    gw_delete.send(ClientMessage::DeleteGuild { guild_id });
                                    close();
                                },
                                {crate::i18n::text("Delete", &[])}
                            }
                            button { r#type: "button", class: "dxf-btn-quiet dxf-btn-sm flex-1", onclick: move |_| close(), {crate::i18n::text("Cancel", &[])} }
                        }
                    }
                },
                Some(Confirm::Leave) => rsx! {
                    div { class: "dxf-menu-group",
                        div { class: "dxf-menu-sub px-2.5 py-1.5", {crate::i18n::text("Leave \"{0}\"? You can rejoin later if it's public (or with an invite).", std::slice::from_ref(&name))} }
                        div { class: "flex gap-1.5 px-1.5 pb-1",
                            button {
                                r#type: "button",
                                class: "dxf-btn-danger dxf-btn-sm flex-1",
                                onclick: move |_| {
                                    gw_leave.send(ClientMessage::LeaveGuild { guild_id });
                                    close();
                                },
                                {crate::i18n::text("Leave", &[])}
                            }
                            button { r#type: "button", class: "dxf-btn-quiet dxf-btn-sm flex-1", onclick: move |_| close(), {crate::i18n::text("Cancel", &[])} }
                        }
                    }
                },
                Some(Confirm::Transfer) => rsx! {
                    div { class: "dxf-menu-group",
                        super::guilds::TransferPicker { guild_id, on_done: move |_| close() }
                    }
                },
                None => rsx! {
                    if invite || manage_channels {
                        div { class: "dxf-menu-group",
                            if invite {
                                MenuItem {
                                    label: crate::i18n::text("Invite people", &[]),
                                    icon: icons::USER_PLUS,
                                    tone: "dxf-accent",
                                    onclick: move |_| open_dialog(GuildDialog::Invite(guild_id)),
                                }
                            }
                            if manage_channels {
                                MenuItem {
                                    label: crate::i18n::text("Create channel", &[]),
                                    icon: icons::PLUS,
                                    onclick: move |_| {
                                        on_close.call(());
                                        if state.peek().selected_guild != Some(guild_id) || state.peek().dm_mode {
                                            let target = crate::channel_selection::pick_guild(&mut state.write(), guild_id);
                                            if let Some(cid) = target {
                                                crate::features::channels::select_text_channel(&mut state.clone(), &create_gateway, cid);
                                            }
                                        }
                                        let mut create = menus.create_channel;
                                        create.set(Some(guild_id));
                                    },
                                }
                            }
                        }
                    }
                    if manage_guild || manage_roles {
                        div { class: "dxf-menu-group",
                            if manage_guild {
                                MenuItem {
                                    label: crate::i18n::text("Guild settings", &[]),
                                    icon: icons::GEAR,
                                    onclick: move |_| open_dialog(GuildDialog::Settings(guild_id)),
                                }
                            }
                            if manage_roles {
                                MenuItem {
                                    label: crate::i18n::text("Roles", &[]),
                                    icon: icons::SHIELD,
                                    onclick: move |_| open_dialog(GuildDialog::Roles(guild_id)),
                                }
                            }
                            if manage_guild {
                                MenuItem {
                                    label: crate::i18n::text("Integrations", &[]),
                                    icon: icons::PUZZLE,
                                    onclick: move |_| open_dialog(GuildDialog::Integrations(guild_id)),
                                }
                                div { class: "dxf-label px-2.5 pt-2 pb-1", {crate::i18n::text("Guild accent", &[])} }
                                div { class: "dxf-swatches", role: "group", aria_label: crate::i18n::text("Guild accent", &[]),
                                    button {
                                        r#type: "button",
                                        class: "dxf-swatch dxf-swatch-icon",
                                        aria_label: crate::i18n::text("Theme default", &[]),
                                        title: crate::i18n::text("Theme default", &[]),
                                        aria_pressed: current_accent.is_none().to_string(),
                                        onclick: {
                                            let set_accent = set_accent.clone();
                                            move |_| set_accent(None)
                                        },
                                        span { class: "dxf-ico", dangerous_inner_html: icons::RESET }
                                    }
                                    for swatch in accent_swatches() {
                                        {
                                            let on = current_accent.as_deref().is_some_and(|a| a.eq_ignore_ascii_case(swatch));
                                            let set_accent = set_accent.clone();
                                            rsx! {
                                                button {
                                                    key: "{swatch}",
                                                    r#type: "button",
                                                    class: "dxf-swatch",
                                                    style: "--swatch: {swatch};",
                                                    aria_label: "{swatch}",
                                                    title: "{swatch}",
                                                    aria_pressed: on.to_string(),
                                                    onclick: move |_| set_accent(Some(swatch.to_string())),
                                                }
                                            }
                                        }
                                    }
                                    button {
                                        r#type: "button",
                                        class: "dxf-swatch dxf-swatch-icon",
                                        aria_label: crate::i18n::text("Custom colour…", &[]),
                                        title: crate::i18n::text("Custom colour…", &[]),
                                        onclick: move |_| open_dialog(GuildDialog::Accent(guild_id)),
                                        span { class: "dxf-ico", dangerous_inner_html: icons::PIPETTE }
                                    }
                                }
                            }
                        }
                    }
                    div { class: "dxf-menu-group",
                        MenuItem {
                            label: if muted { crate::i18n::text("Unmute guild", &[]) } else { crate::i18n::text("Mute guild", &[]) },
                            icon: if muted { icons::BELL } else { icons::BELL_OFF },
                            onclick: move |_| {
                                crate::rail::set_guild_muted(state, settings, guild_id, !muted);
                                close();
                            },
                        }
                        if can_be_default {
                            button {
                                r#type: "button",
                                role: "menuitem",
                                class: "dxf-menu-item dxf-only",
                                title: crate::i18n::text("Newcomers to this server join this guild and open it first", &[]),
                                onclick: move |_| {
                                    let next = (!is_default).then_some(guild_id);
                                    crate::rail::set_default_guild(state, &gw_default, next);
                                    close();
                                },
                                span { class: "dxf-ico dxf-ico-sm", dangerous_inner_html: icons::HOME }
                                span { class: "dxf-grow",
                                    if is_default { {crate::i18n::text("Unset server default", &[])} } else { {crate::i18n::text("Make server default", &[])} }
                                }
                                super::owner_badge::OnlyBadge { only: super::owner_badge::Only::ServerOwner }
                            }
                        }
                    }
                    if is_owner && !is_system {
                        div { class: "dxf-menu-group",
                            button {
                                r#type: "button",
                                role: "menuitem",
                                class: "dxf-menu-item dxf-warn dxf-only",
                                onclick: move |_| confirming.set(Some(Confirm::Transfer)),
                                span { class: "dxf-ico dxf-ico-sm", dangerous_inner_html: icons::CROWN }
                                span { class: "dxf-grow", {crate::i18n::text("Transfer ownership", &[])} }
                                super::owner_badge::OnlyBadge { only: super::owner_badge::Only::GuildOwner }
                            }
                        }
                    }
                    if can_delete {
                        div { class: "dxf-menu-group",
                            button {
                                r#type: "button",
                                role: "menuitem",
                                class: "dxf-menu-item dxf-danger dxf-only",
                                onclick: move |_| confirming.set(Some(Confirm::Delete)),
                                span { class: "dxf-ico dxf-ico-sm", dangerous_inner_html: icons::TRASH }
                                span { class: "dxf-grow", {crate::i18n::text("Delete guild", &[])} }
                                super::owner_badge::OnlyBadge { only: super::owner_badge::Only::GuildOwner }
                            }
                        }
                    } else if !is_owner && !is_system {
                        div { class: "dxf-menu-group",
                            MenuItem {
                                label: crate::i18n::text("Leave guild", &[]),
                                icon: icons::LOG_OUT,
                                tone: "dxf-danger",
                                onclick: move |_| confirming.set(Some(Confirm::Leave)),
                            }
                        }
                    }
                },
            }
        }
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn every_theme_accent_is_offered_once() {
        let swatches = super::accent_swatches();
        assert!(!swatches.is_empty());
        for theme in crate::themes::THEMES {
            assert_eq!(swatches.iter().filter(|s| **s == theme.swatch).count(), 1);
        }
    }
}
