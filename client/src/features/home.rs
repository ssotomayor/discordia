use dioxus::prelude::*;

use crate::features::add_server::{AddServer, AddView};
use crate::features::icons;
use crate::features::shell::{self, At};
use crate::identity::Identity;
use crate::known_servers::{self, KnownServer};
use crate::session::SavedSession;
use crate::state::{DmInfo, GatewayTx, SessionMode, SessionParams, use_app_state};

/// No server open: the rail, and Find a server as the one main panel (1a).
#[component]
pub fn HomeView(
    identity: Identity,
    error: Option<String>,
    last_session: Option<SavedSession>,
    on_connect: EventHandler<SessionParams>,
    on_rename: EventHandler<String>,
    on_sign_out: EventHandler<()>,
) -> Element {
    super::bookmarks::use_panel();
    let state = use_app_state();
    // Every panel asks for a gateway; there is none here. Safe only because
    // `chat.rs` routes by `dm_of` and no non-DM channel can exist on this screen.
    provide_context(use_hook(|| {
        let (tx, _rx) = tokio::sync::mpsc::unbounded_channel();
        GatewayTx(tx)
    }));
    let voice = use_hook(move || {
        crate::features::voice::VoiceTx(crate::features::voice::spawn_voice_service(state))
    });
    provide_context(voice.clone());
    use_hook(move || voice.send(crate::features::voice::VoiceCmd::ListDevices));

    let (social, open_social) = super::social_window::use_social_window(state);
    crate::state::use_dm_pane(state, move || *social.read());
    super::add_server::use_add_server();
    let mut known = use_signal(known_servers::load);
    let appearance = use_signal(|| false);

    let go_identity = identity.clone();
    let connect = move |mode: SessionMode| {
        on_connect.call(SessionParams {
            mode,
            identity: go_identity.clone(),
        })
    };
    let add_only = move |mode: SessionMode| {
        let mut list = known.write();
        known_servers::upsert(&mut list, mode, None);
        known_servers::save(&list);
    };
    let saved = crate::rail::other_servers(&known.read(), None);
    let first_run = saved.is_empty();
    let mac_top_pad = if cfg!(target_os = "macos") { "pt-1" } else { "" };

    rsx! {
        div { class: "h-full w-full min-w-0 flex flex-col gap-2 p-2 dxf-window {mac_top_pad}",
            super::bookmarks::BookmarksDialog {}
            if !social() { crate::features::chat::ImageViewer {} }
            if !social() { crate::features::dm_call::CallPanel {} }
            crate::features::workspace::ErrorToast {}
            crate::features::settings_dialog::SettingsDialog {}
            crate::features::agents::AgentsDialog {}
            if !social() { crate::features::profiles::ProfileCard {} }
            super::add_server::AddServerDialog {
                identity: identity.clone(),
                known,
                on_add: add_only,
                on_go: connect.clone(),
            }
            shell::TitleBar {
                shell::AppearanceToggle { open: appearance }
            }
            div { class: "flex-1 min-h-0 flex gap-2",
                nav {
                    class: "dxf-card-panel shrink-0",
                    style: "width: 76px;",
                    aria_label: crate::i18n::text("Servers and messages", &[]),
                    div { class: "dxf-shell-rail",
                        shell::MessagesTile { pressed: social(), on_open: move |_| open_social.call(()) }
                        for server in saved.iter().cloned() {
                            HomeServerTile {
                                key: "{server.key()}",
                                server,
                                identity: identity.clone(),
                                known,
                                on_go: connect.clone(),
                            }
                        }
                        shell::AddServerTile { hint: true }
                        div { class: "dxf-rail-spacer" }
                        shell::AccountFoot { identity: identity.clone(),
                            div { class: "dxf-menu-group p-1",
                                crate::features::connect::IdentityCard {
                                    identity: identity.clone(),
                                    on_rename,
                                    on_sign_out,
                                }
                            }
                        }
                    }
                }
                main { class: "dxf-card-panel flex-1 min-w-0 flex flex-col", style: "background-color: var(--bg);",
                    FindServer {
                        identity: identity.clone(),
                        first_run,
                        error,
                        last_session,
                        on_connect: connect,
                        on_add: add_only,
                        open_social,
                    }
                    div { class: "shrink-0 px-5 py-2 text-right text-xs text-[var(--text-dim)]",
                        {crate::version::VERSION}
                    }
                }
                if appearance() {
                    aside { class: "dxf-card-panel shrink-0 min-h-0", style: "width: clamp(260px, 30vw, 340px);",
                        crate::features::appearance::AppearanceDock { open: appearance }
                    }
                }
            }
        }
    }
}

/// A saved server while none is open: a click connects to it.
#[component]
fn HomeServerTile(
    server: KnownServer,
    identity: Identity,
    known: Signal<Vec<KnownServer>>,
    on_go: EventHandler<SessionMode>,
) -> Element {
    let mut menu = use_signal(|| None::<At>);
    let anchor = shell::use_anchor();
    let label = server.label();
    let tip = format!(
        "{label} · {} · {}",
        crate::i18n::text("Not connected", &[]),
        server.route()
    );
    let mode = server.mode.clone();
    let menu_mode = server.mode.clone();
    let key = server.key();
    let mut remove = move || {
        let mut list = known.write();
        let removed = known_servers::remove(&mut list, &key);
        known_servers::save(&list);
        for origin in known_servers::released_origins(&removed, &list, None) {
            super::push::forget_server(identity.clone(), origin);
        }
    };
    rsx! {
        shell::RailTile {
            label: crate::rail::chip_name(&label),
            name: crate::i18n::text("{0}, not connected", std::slice::from_ref(&label)),
            tip,
            tint: crate::identity::signature_accent(&server.key()),
            dot: "var(--text-dim)".to_string(),
            expanded: menu().is_some(),
            anchor,
            on_click: move |_| on_go.call(mode.clone()),
            on_menu: move |_| shell::open_at(anchor, menu, true),
            "{crate::rail::chip_name(&label)}"
        }
        if let Some(at) = menu() {
            shell::Menu {
                id: "dxf-saved-server-menu",
                at,
                label: label.clone(),
                on_close: move |_| menu.set(None),
                div { class: "dxf-menu-head",
                    div { class: "dxf-menu-title", "{label}" }
                    div { class: "dxf-menu-sub", {crate::i18n::text("Not connected", &[])} }
                }
                div { class: "dxf-menu-group",
                    shell::MenuItem {
                        label: crate::i18n::text("Connect", &[]),
                        icon: icons::ARROW_RIGHT,
                        onclick: move |_| {
                            menu.set(None);
                            on_go.call(menu_mode.clone());
                        },
                    }
                    shell::MenuItem {
                        label: crate::i18n::text("Remove from rail", &[]),
                        icon: icons::CLOSE,
                        tone: "dxf-danger",
                        onclick: move |_| {
                            menu.set(None);
                            remove();
                        },
                    }
                }
            }
        }
    }
}

/// Find a server (1a): the code field first, then the public list and hosting.
#[component]
fn FindServer(
    identity: Identity,
    first_run: bool,
    error: Option<String>,
    last_session: Option<SavedSession>,
    on_connect: EventHandler<SessionMode>,
    on_add: EventHandler<SessionMode>,
    open_social: EventHandler<()>,
) -> Element {
    let add = use_context::<AddServer>();
    let listed = add.listed_count();
    rsx! {
        div { class: "dxf-find dxf-no-drag",
            div { class: "dxf-find-inner",
                if first_run {
                    span { class: "dxf-pill",
                        span { class: "dxf-ico dxf-ico-sm", dangerous_inner_html: icons::CHECK_CIRCLE }
                        {crate::i18n::text("Identity ready · {0}", std::slice::from_ref(&identity.display_name))}
                    }
                }
                div {
                    h1 { class: "dxf-find-title", {crate::i18n::text("Find a server", &[])} }
                    p { class: "dxf-find-intro",
                        {crate::i18n::text("Servers are run by people, often on their own computer. Join one with a code a friend gave you, pick a public one, or host your own.", &[])}
                    }
                }
                if let Some(saved) = last_session {
                    {
                        let mode = saved.mode.clone();
                        rsx! {
                            button {
                                r#type: "button",
                                class: "dxf-route",
                                onclick: move |_| on_connect.call(mode.clone()),
                                span { class: "dxf-route-icon",
                                    span { class: "w-2 h-2 rounded-full", style: "background-color: var(--up);" }
                                }
                                span { class: "dxf-grow",
                                    span { class: "dxf-label block", {crate::i18n::text("Last session", &[])} }
                                    span { class: "dxf-route-title truncate", "{crate::session::label(&saved)}" }
                                }
                                span { class: "dxf-badge dxf-badge-accent", {crate::i18n::text("Reconnect →", &[])} }
                            }
                        }
                    }
                }
                if let Some(err) = error {
                    crate::features::connect::ConnectionErrorPanel { message: err }
                }
                super::add_server::CodeLookup {
                    on_add,
                    on_go: on_connect,
                    hint: crate::i18n::text("A code, a server name or a quic:// address. Press Enter to connect.", &[]),
                }
                div { class: "dxf-cards",
                    button {
                        r#type: "button",
                        class: "dxf-card",
                        onclick: move |_| add.open(AddView::Browse),
                        span { class: "dxf-card-top",
                            span { class: "dxf-route-icon", dangerous_inner_html: icons::GLOBE }
                            span { class: "dxf-ico", style: "color: var(--text-dim);", dangerous_inner_html: icons::ARROW_UP_RIGHT }
                        }
                        span {
                            span { class: "dxf-route-title", {crate::i18n::text("Browse public servers", &[])} }
                            span { class: "dxf-route-sub",
                                match listed {
                                    Some(n) => crate::i18n::text("{0} listed right now · list and globe", &[n.to_string()]),
                                    None => crate::i18n::text("Asking your rendezvous servers…", &[]),
                                }
                            }
                        }
                    }
                    button {
                        r#type: "button",
                        class: "dxf-card",
                        onclick: move |_| add.open(AddView::Host),
                        span { class: "dxf-card-top",
                            span { class: "dxf-route-icon", dangerous_inner_html: icons::SERVER }
                            span { class: "dxf-ico", style: "color: var(--text-dim);", dangerous_inner_html: icons::ARROW_UP_RIGHT }
                        }
                        span {
                            span { class: "dxf-route-title", {crate::i18n::text("Host your own", &[])} }
                            span { class: "dxf-route-sub", {crate::i18n::text("On this computer, or an always-on machine", &[])} }
                        }
                    }
                }
                div { class: "dxf-note",
                    span { class: "dxf-ico", style: "color: var(--accent);", dangerous_inner_html: icons::CHAT }
                    span { class: "dxf-grow", {crate::i18n::text("Messages don't need a server. Find friends by their npub in Messages.", &[])} }
                    button {
                        r#type: "button",
                        class: "dxf-btn-quiet dxf-btn-sm",
                        onclick: move |_| open_social.call(()),
                        {crate::i18n::text("Open Messages", &[])}
                    }
                }
            }
        }
    }
}

/// Conversations and the people in them — the half that needs no server, kept
/// out of the way until it is asked for.
#[component]
pub(super) fn SocialPanel(
    on_close: EventHandler<()>,
    #[props(default)] on_open: Option<EventHandler<()>>,
) -> Element {
    let mut state = use_app_state();
    let settings = use_context::<Signal<crate::settings::ClientSettings>>();
    let nostr = use_context::<crate::nostr::service::NostrTx>();
    let mut filter = use_signal(String::new);
    let mut tab = use_signal(|| Tab::Direct);
    // Deleting is not undoable, so the ✕ only arms; the second click acts.
    let mut confirming = use_signal(|| None::<crate::protocol::Id>);
    let mut dm_menu = use_signal(|| None::<super::dm_menu::DmMenu>);
    let mut cleared_for_none = use_signal(|| false);
    use_effect(move || {
        let channel = state.read().selected_channel;
        if channel.is_some() {
            cleared_for_none.set(false);
        } else if !*cleared_for_none.peek() {
            cleared_for_none.set(true);
            state.write().evict_inactive_dm_images(None);
        }
    });

    let snapshot = state.read();
    let selected = snapshot.selected_channel;
    let self_pk = snapshot
        .self_user
        .as_ref()
        .map(|u| u.pubkey.clone())
        .unwrap_or_default();
    let requests = snapshot.dm_request_count();
    let rows: Vec<Row> = snapshot
        .dms_by_recency(crate::state::DmStanding::Inbox)
        .into_iter()
        .map(|dm| {
            let last = snapshot.dm_last_message(dm.channel_id);
            Row {
                name: snapshot.display_name(&dm.other_pubkey),
                preview: last.map(|m| {
                    if let Some(entry) = snapshot.dm_call_history.get(&m.id) {
                        let outcome = entry.outcome(
                            chrono::Utc::now().timestamp(),
                            snapshot.clock_offset(&entry.record.caller),
                        );
                        return crate::i18n::text(
                            crate::nostr::call_history::Record {
                                outcome,
                                ..entry.record.clone()
                            }
                            .label(&self_pk),
                            &[],
                        );
                    }
                    let body = if m.content.trim().is_empty() && m.image.is_some() {
                        crate::i18n::text("📎 image", &[])
                    } else {
                        super::markup::plain(crate::dm_transfer::Invitation::display_text(
                            &m.content,
                        ))
                    };
                    if m.author.pubkey == self_pk {
                        crate::i18n::text("You: {0}", &[body])
                    } else {
                        body
                    }
                }),
                when: last.map(|m| m.created_at.format("%H:%M").to_string()),
                unread: snapshot.dm_unread(dm.channel_id),
                muted: snapshot.channel_muted(dm.channel_id),
                info: dm,
            }
        })
        .collect();
    let contacts: Vec<(String, String)> = snapshot
        .contacts
        .contacts
        .iter()
        .filter(|c| c.pubkey != self_pk)
        .map(|c| {
            let n = snapshot.display_name(&c.pubkey);
            (c.pubkey.clone(), n)
        })
        .collect();
    drop(snapshot);

    let needle = filter().trim().to_lowercase();
    let shown: Vec<Row> = rows
        .iter()
        .filter(|r| r.matches(&needle))
        .cloned()
        .collect();

    rsx! {
        div { class: "px-[18px] pt-5 pb-3.5 shrink-0",
            div { class: "flex items-center gap-2",
                h2 { class: "dxf-display flex-1 text-[17px] font-semibold tracking-tight text-[var(--text)]",
                    {crate::i18n::text("Social", &[])}
                }
                button {
                    class: "w-6 h-6 shrink-0 rounded-md flex items-center justify-center text-[13px] text-[var(--text-dim)] hover:text-[var(--text)] hover:bg-[var(--bg2)] transition-colors",
                    title: crate::i18n::text("Close", &[]),
                    onclick: move |_| on_close.call(()),
                    "✕"
                }
            }
            div { class: "mt-3 relative",
                span { class: "absolute left-3 top-1/2 -translate-y-1/2 text-[13px] text-[var(--text-dim)] pointer-events-none",
                    "⌕"
                }
                input {
                    class: "w-full bg-[var(--panel2)] border border-[var(--border)] focus:border-[var(--border-strong)] rounded-[10px] pl-[30px] pr-3 py-2.5 text-[13px] text-[var(--text)] outline-none transition-colors",
                    r#type: "text",
                    placeholder: crate::i18n::text("Search, or paste an npub…", &[]),
                    value: "{filter}",
                    oninput: move |e| {
                        confirming.set(None);
                        filter.set(e.value());
                    },
                    onkeydown: move |e| {
                        if e.key() != Key::Enter {
                            return;
                        }
                        // A typed name is not a failed key, so only a parse that
                        // succeeds does anything.
                        if let Ok(peer) = crate::identity::pubkey_from_input(filter().trim()) {
                            nostr.send(crate::nostr::service::NostrCmd::Open { peer });
                            filter.set(String::new());
                            if let Some(on_open) = on_open { on_open.call(()); }
                        }
                    },
                }
            }
            div { class: "mt-2.5 flex gap-1 p-[3px] rounded-[10px] bg-[var(--panel2)] border border-[var(--edge)]",
                Chip {
                    label: "Direct".to_string(),
                    on: tab() == Tab::Direct,
                    onclick: move |_| {
                        confirming.set(None);
                        tab.set(Tab::Direct);
                    },
                }
                Chip {
                    label: "Friends".to_string(),
                    on: tab() == Tab::Friends,
                    onclick: move |_| {
                        confirming.set(None);
                        tab.set(Tab::Friends);
                    },
                }
                Chip {
                    label: if requests > 0 { format!("Requests {requests}") } else { "Requests".to_string() },
                    on: tab() == Tab::Requests,
                    onclick: move |_| {
                        confirming.set(None);
                        tab.set(Tab::Requests);
                    },
                }
            }
        }

        div { class: "flex-1 overflow-y-auto px-2.5 pb-4 space-y-0.5 min-h-0",
            if tab() == Tab::Requests {
                super::dm_requests::RequestList { on_open }
            } else if tab() == Tab::Friends {
                if contacts.is_empty() {
                    div { class: "px-2.5 py-3 text-[12.5px] text-[var(--text-dim)] leading-relaxed",
                        {crate::i18n::text("No contacts yet.", &[])}
                    }
                }
                for (pk, name) in contacts.iter().cloned() {
                    {
                        let nostr = nostr.clone();
                        let peer = pk.clone();
                        rsx! {
                            button {
                                key: "ct-{pk}",
                                class: "w-full flex items-center gap-2.5 px-2.5 py-2.5 rounded-[10px] text-left hover:bg-[var(--bg2)] transition-colors",
                                onclick: move |_| {
                                    nostr.send(crate::nostr::service::NostrCmd::Open { peer: peer.clone() });
                                    if let Some(on_open) = on_open { on_open.call(()); }
                                },
                                crate::features::profiles::Avatar {
                                    pubkey: pk.clone(),
                                    name: name.clone(),
                                    size: "w-[34px] h-[34px]",
                                    text: "text-xs",
                                }
                                span { class: "flex-1 min-w-0 truncate text-[12.5px] text-[var(--text-muted)]", "{name}" }
                            }
                        }
                    }
                }
            } else {
                if shown.is_empty() {
                    div { class: "px-2.5 py-3 text-[12.5px] text-[var(--text-dim)] leading-relaxed text-pretty",
                        {crate::i18n::text("No conversations yet. Paste someone's npub above — no server needed.", &[])}
                    }
                }
                for row in shown.iter().cloned() {
                    {
                        let cid = row.info.channel_id;
                        let peer = row.info.other_pubkey.clone();
                        let active = selected == Some(cid);
                        let asking = confirming() == Some(cid);
                        let cls = if active {
                            "bg-[var(--panel2)]"
                        } else {
                            "hover:bg-[var(--bg2)]"
                        };
                        let del_cls = if asking {
                            "px-2 h-5 rounded-full border border-[var(--danger)] text-[10px] font-bold uppercase tracking-wide text-[var(--danger)]"
                        } else {
                            "w-5 h-5 rounded-full hidden group-hover:flex text-[11px] text-[var(--text-dim)] hover:text-[var(--danger)]"
                        };
                        let uname = row.name.clone();
                        rsx! {
                            div {
                                key: "{cid}",
                                class: "group w-full flex items-center gap-2.5 px-2.5 py-2.5 rounded-[10px] transition-colors {cls}",
                                oncontextmenu: move |e: MouseEvent| {
                                    e.prevent_default();
                                    dm_menu.set(Some(super::dm_menu::DmMenu::at(cid, &e)));
                                },
                                button {
                                    class: "flex-1 min-w-0 flex items-center gap-2.5 text-left",
                                    onclick: move |_| {
                                        confirming.set(None);
                                        let mut s = state.write();
                                        s.dm_mode = true;
                                        s.selected_channel = Some(cid);
                                        s.request_composer_focus(cid);
                                        s.mark_dm_read(cid);
                                        drop(s);
                                        if let Some(on_open) = on_open { on_open.call(()); }
                                    },
                                    span { class: "relative shrink-0",
                                        crate::features::profiles::Avatar {
                                            pubkey: row.info.other_pubkey.clone(),
                                            name: uname.clone(),
                                            size: "w-[34px] h-[34px]",
                                            text: "text-xs",
                                        }
                                    }
                                    span { class: "flex-1 min-w-0",
                                        span { class: "flex items-baseline gap-2",
                                            span {
                                                class: if row.muted { "truncate text-[12.5px] font-medium text-[var(--text)] opacity-60" } else { "truncate text-[12.5px] font-medium text-[var(--text)]" },
                                                title: row.muted.then(|| crate::i18n::text("Muted", &[])),
                                                "{uname}"
                                            }
                                            span { class: "flex-1" }
                                            if let Some(w) = row.when.clone() {
                                                span { class: "shrink-0 text-[11px] text-[var(--text-dim)]", "{w}" }
                                            }
                                        }
                                        if let Some(p) = row.preview.clone() {
                                            span { class: "block truncate mt-0.5 text-[12.5px] text-[var(--text-muted)]", "{p}" }
                                        }
                                    }
                                }
                                if row.unread > 0 && !asking {
                                    span { class: "shrink-0 min-w-5 h-5 px-1.5 rounded-full bg-[var(--accent)] text-[var(--on-accent)] text-[11.5px] font-bold flex items-center justify-center group-hover:hidden",
                                        "{row.unread}"
                                    }
                                }
                                button {
                                    class: "shrink-0 items-center justify-center transition-colors {del_cls}",
                                    title: crate::i18n::text("Delete this conversation on this machine. The relays keep their copy, and a new message reopens it.", &[]),
                                    onclick: move |_| {
                                        if !asking {
                                            confirming.set(Some(cid));
                                            return;
                                        }
                                        crate::state::forget_dm(state, settings, &peer);
                                        confirming.set(None);
                                    },
                                    if asking { {crate::i18n::text("Delete?", &[])} } else { "✕" }
                                }
                            }
                        }
                    }
                }
                if let Some(menu) = dm_menu() {
                    super::dm_menu::DmMenuPopover { menu, on_close: move |_| dm_menu.set(None) }
                }
            }
        }
    }
}

#[component]
pub(super) fn TalkPane() -> Element {
    let mut state = use_app_state();
    let mut cleared_for_none = use_signal(|| false);
    use_effect(move || {
        let channel = state.read().selected_channel;
        if channel.is_some() {
            cleared_for_none.set(false);
        } else if !*cleared_for_none.peek() {
            cleared_for_none.set(true);
            state.write().evict_inactive_dm_images(None);
        }
    });
    let snapshot = state.read();
    let selected = snapshot.selected_channel;
    let any_dms = !snapshot.dms.is_empty();
    drop(snapshot);

    rsx! {
        div { class: "flex-1 min-w-0 min-h-0 flex flex-col",
            if selected.is_some() {
                crate::features::chat::ChatView {}
            } else {
                div { class: "flex-1 flex flex-col items-center justify-center p-10",
                    div {
                        class: "w-14 h-14 rounded-2xl border border-[var(--edge-strong)] flex items-center justify-center",
                        style: "background: linear-gradient(150deg, color-mix(in srgb, var(--accent) 12%, var(--panel2)), var(--panel2));",
                        crate::app::DiscordiaLogo { class: "w-[22px] h-[22px]" }
                    }
                    if any_dms {
                        div { class: "mt-5 dxf-display text-xl font-semibold tracking-tight text-[var(--text)]",
                            {crate::i18n::text("Pick a conversation", &[])}
                        }
                        div { class: "mt-2 max-w-[400px] text-center text-[13.5px] text-[var(--text-muted)] leading-relaxed text-pretty",
                            {crate::i18n::text("Yours are on the left. They travel with your key, so they will still be here whichever server you go to next.", &[])}
                        }
                    } else {
                        div { class: "mt-5 dxf-display text-xl font-semibold tracking-tight text-[var(--text)]",
                            {crate::i18n::text("Your messages, before any server", &[])}
                        }
                        div { class: "mt-2 max-w-[400px] text-center text-[13.5px] text-[var(--text-muted)] leading-relaxed text-pretty",
                            {crate::i18n::text("They are signed by your key and carried by relays, so they belong to you rather than to whoever you are connected to. Paste someone's npub on the left to start one.", &[])}
                        }
                    }
                }
            }
        }
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Tab {
    Direct,
    Friends,
    Requests,
}

#[component]
fn Chip(label: String, on: bool, onclick: EventHandler<()>) -> Element {
    let cls = if on {
        "bg-[var(--accent-soft)] text-[var(--accent-strong)]"
    } else {
        "text-[var(--text-dim)] hover:text-[var(--text-muted)]"
    };
    rsx! {
        button {
            class: "flex-1 py-1.5 rounded-[7px] text-[12.5px] font-semibold transition-colors {cls}",
            onclick: move |_| onclick.call(()),
            "{label}"
        }
    }
}

/// One conversation as the panel draws it.
#[derive(Clone, PartialEq)]
struct Row {
    info: DmInfo,
    /// Resolved at build time from `display_name`, never stored on `DmInfo`:
    /// every source of a name arrives after the row is first drawn.
    name: String,
    /// Prefixed with "Tú:" when ours — how you tell "they replied" from "I
    /// said the last thing" without opening it.
    preview: Option<String>,
    when: Option<String>,
    unread: u32,
    muted: bool,
}

impl Row {
    /// An empty box asks for everything; anything else matches the name or the
    /// key, because both are ways people refer to somebody here.
    fn matches(&self, needle: &str) -> bool {
        if needle.is_empty() {
            return true;
        }
        self.name.to_lowercase().contains(needle)
            || self.info.other_pubkey.to_lowercase().contains(needle)
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn home_exposes_unread_count_in_the_accessible_name() {
        use crate::state::AppState;
        use dioxus::core::{AttributeValue, Mutation};
        use dioxus::prelude::*;
        let mut dom = VirtualDom::new(|| {
            let state = use_signal(|| {
                let mut state = AppState::empty();
                let id = crate::protocol::Id::new_v4();
                state.dms.push(crate::state::DmInfo {
                    channel_id: id,
                    other_pubkey: "peer".into(),
                });
                for _ in 0..3 {
                    state.change_dm_unread(id, crate::state::UnreadChange::Arrived);
                }
                state.choose_dm("peer", Some(crate::state::DmChoice::Accepted));
                state
            });
            provide_context(state);
            use_context_provider(|| Signal::new(crate::settings::ClientSettings::default()));
            rsx! { crate::features::shell::MessagesTile { pressed: false, on_open: |_| {} } }
        });
        let edits = dom.rebuild_to_vec().edits;
        assert!(edits.iter().any(|edit| matches!(edit,
            Mutation::SetAttribute { name: "aria-label", value: AttributeValue::Text(label), .. } if label.ends_with(" 3")
        )));
    }
    use super::*;
    use crate::protocol::Id;

    fn row(name: &str, pubkey: &str) -> Row {
        Row {
            info: DmInfo {
                channel_id: Id::nil(),
                other_pubkey: pubkey.into(),
            },
            name: name.into(),
            preview: None,
            when: None,
            unread: 0,
            muted: false,
        }
    }

    /// Typing nothing must not hide the list the field is meant to narrow.
    #[test]
    fn an_empty_search_keeps_everyone() {
        assert!(row("malvina", "ab12").matches(""));
    }

    /// The name is what somebody types when they are looking for a person.
    #[test]
    fn a_name_matches_case_insensitively() {
        assert!(row("Malvina", "ab12").matches("malv"));
        assert!(!row("Malvina", "ab12").matches("jotace"));
    }

    /// Pasting part of a key should find the conversation you already have
    /// with it, rather than looking like there is none.
    #[test]
    fn part_of_a_key_finds_the_conversation() {
        assert!(row("malvina", "ab12cd34").matches("cd34"));
    }
}
