use dioxus::prelude::*;
use dioxus_grid_layout::NoDrag;

use crate::protocol::{ClientMessage, Id};
use crate::state::{use_app_state, use_gateway};

const HEADER: &str =
    "h-7 px-2 flex items-center justify-center border-b border-[var(--border)] shrink-0";

const DRAG_THRESHOLD_PX: f64 = 4.0;

/// The dragged guild rides the pointer and lets it through, so the guild beneath
/// still hears `pointerenter` and becomes the drop target.
fn drag_style(gid: Id, dragging: Option<Id>, target: Option<Id>, offset: Option<f64>) -> String {
    match (dragging, offset) {
        (Some(moving), Some(dy)) if moving == gid => format!(
            "position:relative;z-index:30;pointer-events:none;transform:translateY({dy:.1}px) scale(1.08);filter:drop-shadow(0 6px 12px rgba(0,0,0,.35));"
        ),
        (Some(moving), Some(_)) if target == Some(gid) && moving != gid => {
            "outline-width:2px;outline-style:solid;outline-color:var(--accent);outline-offset:2px;border-radius:16px;".into()
        }
        _ => "outline-style:none;".into(),
    }
}

#[component]
pub fn GuildsSidebar() -> Element {
    let mut state = use_app_state();
    let gateway = use_gateway();
    let mut settings = use_context::<Signal<crate::settings::ClientSettings>>();
    let mut dragging = use_signal::<Option<Id>>(|| None);
    let mut drop_target = use_signal::<Option<Id>>(|| None);
    // Where the press began, and how far the guild has followed it since.
    let mut drag_from = use_signal(|| 0.0f64);
    let mut drag_offset = use_signal::<Option<f64>>(|| None);
    let order = settings.read().guild_order.clone();

    let snapshot = state.read();
    let guilds = crate::rail::rail_order(&snapshot, &order);
    let guild_ids: Vec<Id> = guilds.iter().map(|g| g.id).collect();
    let selected = snapshot.selected_guild;
    let dm_mode = snapshot.dm_mode;
    let unread_guilds: std::collections::HashSet<Id> = guilds
        .iter()
        .filter(|guild| snapshot.guild_has_unread(guild.id))
        .map(|guild| guild.id)
        .collect();
    let guild_mentions: std::collections::HashMap<Id, u32> = guilds
        .iter()
        .map(|guild| (guild.id, snapshot.guild_mention_count(guild.id)))
        .filter(|(_, count)| *count > 0)
        .collect();
    let is_operator = snapshot.is_operator;
    drop(snapshot);

    let rail = use_context::<super::server_rail::ServerRail>();
    let here = rail.current_server();

    let menus = use_context::<super::workspace_menus::WorkspaceMenus>();
    let others = crate::rail::other_servers(&rail.known.read(), Some(&here.key()));

    rsx! {
        nav {
            class: "dxf-guilds-panel panel-hover w-full h-full bg-[var(--panel)] border border-[var(--border)] rounded-xl flex flex-col overflow-hidden",
            aria_label: crate::i18n::text("Servers and guilds", &[]),
            // The strip is the panel's drag handle while rearranging, so it stays as a grip.
            div { class: "dxf-guilds-grip {HEADER}",
                span {
                    class: "block w-4 h-1",
                    style: "background-image: radial-gradient(var(--border-strong) 1px, transparent 1px); background-size: 4px 4px;",
                }
            }

            NoDrag {
            div {
                class: "dxf-guilds-list dxf-shell-rail flex-1",
                // Pointer drag, not HTML5 DnD: on Windows the wry file-drop
                // handler that attaches dropped files turns HTML5 DnD off.
                onpointermove: move |e: PointerEvent| {
                    if dragging().is_none() {
                        return;
                    }
                    let dy = e.client_coordinates().y - drag_from();
                    // A press that barely moved is a click, not a drag.
                    if drag_offset().is_some() || dy.abs() > DRAG_THRESHOLD_PX {
                        drag_offset.set(Some(dy));
                    }
                },
                onpointerup: move |_| {
                    drag_offset.set(None);
                    if let (Some(moved), Some(target)) = (dragging(), drop_target()) {
                        let mut next = settings.read().clone();
                        if let Some(order) =
                            crate::ui_size::moved_guilds(&guild_ids, &next.guild_order, moved, target)
                        {
                            next.guild_order = order;
                            crate::settings::save(&next);
                            settings.set(next);
                        }
                    }
                    dragging.set(None);
                    drop_target.set(None);
                },
                onpointerleave: move |_| {
                    dragging.set(None);
                    drop_target.set(None);
                    drag_offset.set(None);
                },
                onpointercancel: move |_| {
                    dragging.set(None);
                    drop_target.set(None);
                    drag_offset.set(None);
                },
                super::shell::MessagesTile {
                    pressed: dm_mode,
                    on_open: move |_| {
                        state.write().browsing_server = None;
                        let tab = try_consume_context::<Signal<super::workspace::MobileTab>>();
                        crate::rail::open_dm_home(&mut state.write(), tab.is_some());
                        if let Some(mut tab) = tab {
                            tab.set(super::workspace::MobileTab::Channels);
                        }
                    },
                }

                div { class: "dxf-capsule", role: "group", aria_label: here.label(),
                    super::workspace_menus::ServerChip {}
                    super::server_rail::GuildList {
                        server_key: here.key(),
                        label: here.label(),
                        total: guilds.len(),
                        current: true,
                        unread: !unread_guilds.is_empty(),
                        mentions: guild_mentions.values().copied().sum::<u32>(),

                for guild in guilds.iter().cloned() {
                    {
                        let has_menu = !guild.owner_pubkey.is_empty() || is_operator;
                        let gid = guild.id;
                        rsx! {
                            div {
                                key: "{gid}",
                                title: crate::i18n::text("Drag to reorder guilds", &[]),
                                style: drag_style(gid, dragging(), drop_target(), drag_offset()),
                                onpointerdown: move |e: PointerEvent| {
                                    // A touch scrolls the rail or taps; reordering is a mouse or pen gesture.
                                    if e.pointer_type() != "touch"
                                        && e.held_buttons()
                                            .contains(dioxus::html::input_data::MouseButton::Primary)
                                    {
                                        dragging.set(Some(gid));
                                        drop_target.set(Some(gid));
                                        drag_from.set(e.client_coordinates().y);
                                        drag_offset.set(None);
                                    }
                                },
                                onpointerenter: move |_| {
                                    if dragging().is_some() { drop_target.set(Some(gid)); }
                                },
                            GuildIcon {
                                id: guild.id,
                                label: guild.icon.clone().unwrap_or_else(|| initials(&guild.name)),
                                image: guild.icon_image.as_deref().and_then(|i| crate::image_assets::media_uri(&state.read(), i)),
                                name: guild.name.clone(),
                                selected: !dm_mode && selected == Some(guild.id),
                                unread: unread_guilds.contains(&guild.id),
                                mentions: guild_mentions.get(&guild.id).copied().unwrap_or(0),
                                has_menu,
                                on_select: {
                                    let gateway = gateway.clone();
                                    move |gid: Id| {
                                        state.write().browsing_server = None;
                                        let before = state.peek().selected_channel;
                                        let target = crate::channel_selection::pick_guild(
                                            &mut state.write(),
                                            gid,
                                        );
                                        let Some(cid) = target else { return };
                                        // On a phone a guild is picked to see its channels, not its chat.
                                        match try_consume_context::<super::workspace::RailPick>() {
                                            Some(super::workspace::RailPick(mut pick)) => {
                                                if before != Some(cid) {
                                                    pick.set(Some(cid));
                                                }
                                                crate::features::channels::open_text_channel(
                                                    &mut state.clone(),
                                                    &gateway,
                                                    cid,
                                                );
                                            }
                                            None => crate::features::channels::select_text_channel(
                                                &mut state.clone(),
                                                &gateway,
                                                cid,
                                            ),
                                        }
                                    }
                                },
                                on_menu: move |(gid, x, y): (Id, f64, f64)| {
                                    menus.open_guild(gid, super::shell::At { x, y });
                                },
                            }
                            }
                        }
                    }
                }

                    super::shell::RailTile {
                        label: "",
                        name: crate::i18n::text("Add a guild on this server", &[]),
                        tip: crate::i18n::text("New guild", &[]),
                        dashed: true,
                        on_click: move |_| state.write().guild_dialog = Some(crate::state::GuildDialog::AddGuild),
                        span { class: "dxf-ico", dangerous_inner_html: super::icons::PLUS }
                    }
                    }
                }

                for server in others {
                    super::server_rail::OtherServer { key: "{server.key()}", server }
                }

                div { class: "dxf-rail-spacer" }
                super::shell::AddServerTile {}
            }
            }
        }
    }
}

/// Red, not the accent: a theme can pick any accent, and this has to read as
/// "someone wants you" on every one of them.
#[component]
fn MentionBadge(count: u32) -> Element {
    rsx! {
        span {
            class: "dxf-pop absolute -top-1 -right-1 min-w-4 h-4 px-1 rounded-full text-[9px] font-bold flex items-center justify-center",
            style: "background-color: var(--danger); color: #fff; border: 2px solid var(--panel-solid); pointer-events: none; z-index: 1;",
            "{count}"
        }
    }
}

#[component]
fn GuildIcon(
    id: Id,
    label: String,
    image: Option<String>,
    name: String,
    selected: bool,
    unread: bool,
    mentions: u32,
    has_menu: bool,
    on_select: EventHandler<Id>,
    on_menu: EventHandler<(Id, f64, f64)>,
) -> Element {
    let cls = if selected {
        "border-[var(--accent)]"
    } else {
        "border-[var(--border)] hover:border-[var(--border-strong)]"
    };
    // Derived from the id, not the name: a rename should not repaint the tile
    // someone has learned to find by colour.
    let tint = crate::identity::signature_accent(&id.to_string());
    let tile = if image.is_some() {
        String::new()
    } else {
        format!("color: {tint}; background: color-mix(in srgb, {tint} 16%, transparent);")
    };

    let hint = if has_menu {
        " — right-click for options"
    } else {
        ""
    };
    let tip_id = super::shell::use_tip_id();

    rsx! {
        div { class: "relative group",
            if mentions > 0 {
                MentionBadge { count: mentions }
            } else if unread {
                span {
                    title: crate::i18n::text("Unread messages", &[]),
                    aria_label: crate::i18n::text("Unread messages", &[]),
                    style: "position:absolute;right:-2px;top:-2px;width:8px;height:8px;border-radius:50%;background:var(--accent);border:2px solid var(--panel-solid);pointer-events:none;z-index:1;",
                }
            }
            if selected {
                span {
                    class: "absolute",
                    style: "left:-8px; top:50%; transform:translateY(-50%); width:3px; height:22px; border-radius:0 3px 3px 0; background: var(--accent);",
                }
            }
            super::shell::RailTip { id: tip_id.clone(), "{name}" {crate::i18n::label(hint)} }
            button {
                class: "dxf-guild-icon w-11 h-11 rounded-2xl border flex items-center justify-center text-xs font-medium transition-colors overflow-hidden {cls}",
                aria_pressed: selected,
                style: "{tile}",
                // A guild's name is on the tile already, so its tip waits longer.
                onmouseenter: { let id = tip_id.clone(); move |_| super::shell::show_tip(&id, 2000) },
                onmouseleave: { let id = tip_id.clone(); move |_| super::shell::hide_tip(&id) },
                onpointerdown: { let id = tip_id.clone(); move |_| super::shell::hide_tip(&id) },
                onclick: move |_| on_select.call(id),
                oncontextmenu: move |e: MouseEvent| {
                    if has_menu {
                        e.prevent_default();
                        let c = e.client_coordinates();
                        on_menu.call((id, c.x, c.y));
                    }
                },
                if let Some(src) = image {
                    img { class: "w-full h-full object-cover", src: "{src}", alt: "{name}", draggable: false, "data-gif-hover": "true" }
                } else {
                    "{label}"
                }
            }
        }
    }
}

#[component]
pub(super) fn TransferPicker(guild_id: Id, on_done: EventHandler<()>) -> Element {
    let state = use_app_state();
    let gateway = use_gateway();
    let mut chosen = use_signal(|| None::<(String, String)>);

    let candidates: Vec<(String, String)> = {
        let s = state.read();
        let me = s
            .self_user
            .as_ref()
            .map(|u| u.pubkey.clone())
            .unwrap_or_default();
        s.members
            .iter()
            .filter(|m| m.guild_id == guild_id && !m.bot && m.user.pubkey != me)
            .map(|m| (m.user.pubkey.clone(), m.user.username.clone()))
            .collect()
    };

    rsx! {
        div { class: "px-3 py-1.5 text-xs text-[var(--text-muted)]",
            {crate::i18n::text("Hand this guild to… (you keep membership, they get the crown)", &[])}
        }
        if candidates.is_empty() {
            div { class: "px-3 pb-1.5 text-xs text-[var(--text-dim)]", {crate::i18n::text("No other members yet.", &[])} }
        }
        div { class: "max-h-40 overflow-y-auto",
            for (pk, name) in candidates {
                {
                    let selected = chosen().map(|(c, _)| c == pk).unwrap_or(false);
                    let pk2 = pk.clone();
                    let name2 = name.clone();
                    let row_cls = if selected { "text-[var(--warn)]" } else { "text-[var(--text)]" };
                    rsx! {
                        button {
                            key: "{pk}",
                            class: "w-full text-left px-3 py-1 rounded {row_cls} hover:bg-white/[0.04] transition-colors text-xs truncate",
                            onclick: move |_| chosen.set(Some((pk2.clone(), name2.clone()))),
                            "{name}"
                        }
                    }
                }
            }
        }
        if let Some((pk, name)) = chosen() {
            div { class: "flex gap-1 px-1 py-1 border-t border-[var(--border)] mt-1",
                button {
                    class: "dxf-btn-danger dxf-btn-sm flex-1",
                    onclick: {
                        let gw = gateway.clone();
                        move |_| {
                            gw.send(ClientMessage::TransferOwnership {
                                guild_id,
                                new_owner_pubkey: pk.clone(),
                            });
                            on_done.call(());
                        }
                    },
                    {crate::i18n::text("Transfer to {0}", std::slice::from_ref(&(name)))}
                }
                button {
                    class: "dxf-btn-quiet dxf-btn-sm",
                    onclick: move |_| on_done.call(()),
                    {crate::i18n::text("Cancel", &[])}
                }
            }
        }
    }
}

fn initials(name: &str) -> String {
    name.split_whitespace()
        .filter_map(|w| w.chars().next())
        .take(2)
        .collect::<String>()
        .to_uppercase()
}

/// The server re-challenges on `accept: false`, so declining sends nothing and
/// only drops the prompt — answering would loop.
#[component]
pub fn RulesPromptDialog() -> Element {
    let mut state = use_app_state();
    let gateway = use_gateway();
    let prompt = use_memo(move || state.read().rules_prompt.clone());

    let Some(p) = prompt() else {
        return rsx! { Fragment {} };
    };

    let title = match &p.guild_name {
        Some(name) => format!("Rules for {name}"),
        None => "Rules for this server".to_string(),
    };
    let has_rules = !p.rules.trim().is_empty();

    let accept = move |_| crate::rail::accept_rules(state, &gateway);
    let decline = move |_| state.write().rules_prompt = None;

    rsx! {
        div {
            class: "dxf-backdrop-in fixed inset-0 z-50 flex items-center justify-center bg-black/50",
            onclick: decline,
            div {
                class: "dxf-modal-in w-[26rem] max-h-[80vh] flex flex-col bg-[var(--panel-solid)] border border-[var(--border)] rounded-lg shadow-xl overflow-hidden",
                "data-dxf-steady": "true",
                onclick: move |e| e.stop_propagation(),
                div { class: "px-4 py-3 border-b border-[var(--border)]",
                    h3 { class: "text-sm font-medium text-[var(--accent-strong)]", "{title}" }
                }
                div { class: "flex-1 overflow-y-auto px-4 py-3",
                    if has_rules {
                        div {
                            class: "text-sm text-[var(--text-muted)] whitespace-pre-wrap break-words",
                            "{p.rules}"
                        }
                    } else {
                        div { class: "text-sm text-[var(--text-dim)] italic",
                            {crate::i18n::text("This server asks you to accept its rules, but the owner has not written any.", &[])}
                        }
                    }
                }
                div { class: "px-4 py-3 border-t border-[var(--border)] flex items-center justify-end gap-2",
                    button {
                        class: "dxf-btn-quiet",
                        onclick: decline,
                        {crate::i18n::text("Cancel", &[])}
                    }
                    button {
                        class: "dxf-cta",
                        onclick: accept,
                        {crate::i18n::text("Accept and join", &[])}
                    }
                }
            }
        }
    }
}
