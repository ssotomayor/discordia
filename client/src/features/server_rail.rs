use std::collections::HashMap;

use dioxus::prelude::*;
use futures_util::StreamExt;

use crate::known_servers::{self, KnownServer};
use crate::net::Reach;
use crate::protocol::Id;
use crate::state::{AppBadge, AppState, SessionMode, SessionParams, use_app_state};

use super::connections::ConnectionsState;
pub use crate::rail::{Probe, Switch};
use crate::rail::{Stage, cost_of, learn_name};

/// All live sessions share the saved list, while each rail owns its menus.
#[derive(Clone, Copy)]
pub struct ServerRail {
    pub known: Signal<Vec<KnownServer>>,
    pub reach: Signal<HashMap<String, Probe>>,
    pub switch: Signal<Option<Switch>>,
    current: Signal<SessionMode>,
    checks: Coroutine<KnownServer>,
    identity: Signal<crate::identity::Identity>,
    live_origin: Memo<Option<String>>,
}

impl ServerRail {
    pub fn current_key(&self) -> String {
        known_servers::server_key(&self.current.read())
    }

    /// Listed once it has been Ready; before that, only what was dialled.
    pub fn current_server(&self) -> KnownServer {
        let key = self.current_key();
        self.known
            .read()
            .iter()
            .find(|s| s.key() == key)
            .cloned()
            .unwrap_or_else(|| KnownServer::new(self.current.read().clone()))
    }

    pub fn check(&self, server: KnownServer) {
        self.checks.send(server);
    }

    pub fn remove(mut self, key: &str) {
        let released = {
            let mut list = self.known.write();
            let removed = known_servers::remove(&mut list, key);
            known_servers::save(&list);
            known_servers::released_origins(&removed, &list, self.live_origin.peek().as_deref())
        };
        self.reach.write().remove(key);
        for origin in released {
            super::push::forget_server(self.identity.peek().clone(), origin);
        }
    }

    /// A second click on a server already being asked is the same request.
    pub fn request_switch(mut self, server: KnownServer, guild: Option<Id>) {
        self.request_switch_with_invite(server, guild, None);
    }

    pub fn request_voice_invite(
        mut self,
        server: KnownServer,
        invite: crate::state::PendingVoiceInvite,
    ) {
        self.request_switch_with_invite(server, Some(invite.guild_id), Some(invite));
    }

    fn request_switch_with_invite(
        &mut self,
        server: KnownServer,
        guild: Option<Id>,
        voice_invite: Option<crate::state::PendingVoiceInvite>,
    ) {
        let busy = self.switch.peek().as_ref().is_some_and(|s| {
            s.server.key() == server.key() && s.guild == guild && s.voice_invite == voice_invite
        });
        if !busy {
            self.switch.set(Some(Switch {
                server,
                guild,
                voice_invite,
                stage: Stage::Checking,
            }));
        }
    }

    pub fn switching_to(&self) -> Option<String> {
        self.switch.read().as_ref().map(|s| s.server.key())
    }
}

pub fn use_server_rail(params: &SessionParams, state: Signal<AppState>) -> ServerRail {
    let mode = params.mode.clone();
    let pool = try_use_context::<ConnectionsState>();
    let mut known =
        use_hook(|| pool.map_or_else(|| Signal::new(known_servers::load()), |p| p.known));
    let mut reach = use_signal(HashMap::<String, Probe>::new);
    let switch = use_signal(|| None::<Switch>);
    let current = use_signal(|| mode.clone());
    let identity = use_signal(|| params.identity.clone());
    let origin = use_memo(move || state.read().server_origin.clone());

    let checks = use_coroutine(move |mut asks: UnboundedReceiver<KnownServer>| async move {
        let mut running = futures_util::stream::FuturesUnordered::new();
        loop {
            tokio::select! {
                ask = asks.next() => {
                    let Some(server) = ask else { break };
                    reach.write().insert(server.key(), Probe::Checking);
                    running.push(async move {
                        let answer = crate::net::probe(&server.mode).await;
                        (server.key(), answer)
                    });
                }
                Some((key, answer)) = running.next(), if !running.is_empty() => {
                    learn_name(known, &key, &answer);
                    reach.write().insert(key, Probe::Done(answer));
                }
            }
        }
    });

    let rail = ServerRail {
        known,
        reach,
        switch,
        current,
        checks,
        identity,
        live_origin: origin,
    };

    use_hook(move || {
        let here = known_servers::server_key(&current.peek());
        for server in known.peek().iter() {
            if pool.is_none_or(|p| p.server(&server.key()).is_none())
                && crate::rail::probe_at_start(server, &here)
            {
                rail.check(server.clone());
            }
        }
    });

    let seen = use_memo(move || crate::session_effects::seen_guilds(&state.read()));
    let named = use_memo(move || state.read().server_info.name.clone());
    use_effect(move || {
        let Some(guilds) = seen() else { return };
        let mut list = known.write();
        crate::session_effects::remember_live_server(&mut list, &mode, guilds, named(), origin());
    });

    rail
}

/// Where the rail stands on a server it is not on, for its tooltip.
struct Status {
    pulse: bool,
    text: String,
}

fn status_of(rail: &ServerRail, server: &KnownServer) -> Status {
    let said = |text: &str, pulse| Status {
        pulse,
        text: crate::i18n::message(text),
    };
    match rail.reach.read().get(&server.key()) {
        Some(Probe::Checking) => said("Checking…", true),
        Some(Probe::Done(Reach::Up { .. })) => said("Up — click to switch", false),
        Some(Probe::Done(Reach::Down(why))) => said(&format!("Not answering: {why}"), false),
        Some(Probe::Done(Reach::Local)) => {
            said("Yours — opening it starts it on this machine", false)
        }
        None => said("Not checked yet", false),
    }
}

#[component]
pub(super) fn GuildList(
    server_key: String,
    label: String,
    total: usize,
    current: bool,
    unread: bool,
    mentions: u32,
    children: Element,
) -> Element {
    let mut settings = use_context::<Signal<crate::settings::ClientSettings>>();
    let open = settings
        .read()
        .guild_lists_open
        .get(&server_key)
        .copied()
        .unwrap_or(current);
    let action = if open {
        crate::i18n::text("Collapse communities on {0}", &[label])
    } else {
        crate::i18n::text("Expand communities on {0}", &[label])
    };
    rsx! {
        button {
            class: "dxf-guild-toggle",
            r#type: "button",
            aria_expanded: open.to_string(),
            aria_label: "{action}",
            title: "{action}",
            onclick: move |_| {
                let mut next = settings.write();
                next.guild_lists_open.insert(server_key.clone(), !open);
                crate::settings::save_soon(&next);
            },
            span { aria_hidden: "true", class: "dxf-ico dxf-ico-sm",
                dangerous_inner_html: if open { super::icons::CHEVRON_DOWN } else { super::icons::CHEVRON_RIGHT }
            }
            span { "{total}" }
            if !open && (unread || mentions > 0) {
                span { class: "dxf-rail-count",
                    if mentions > 0 { "{mentions}" } else { "•" }
                }
            }
        }
        if open { {children} }
    }
}

fn guild_activity(badges: &[AppBadge]) -> (bool, u32) {
    match badges
        .iter()
        .copied()
        .fold(AppBadge::None, crate::app_badge::combine)
    {
        AppBadge::None => (false, 0),
        AppBadge::Unread => (true, 0),
        AppBadge::Count(n) => (true, n),
    }
}

fn badge_text(badge: AppBadge) -> Option<String> {
    match badge {
        AppBadge::Count(n) => Some(n.to_string()),
        AppBadge::Unread => Some("•".to_string()),
        AppBadge::None => None,
    }
}

/// A saved server other than the foreground one.
/// A click switches to it; its menu opens one of its guilds, checks it, or removes it.
#[component]
pub fn OtherServer(server: KnownServer) -> Element {
    let rail = use_context::<ServerRail>();
    let mut menu = use_signal(|| None::<super::shell::At>);
    let anchor = super::shell::use_anchor();
    let live = try_use_context::<ConnectionsState>().and_then(|p| p.server(&server.key()));
    let mut server = server;
    if let Some(state) = live
        && let Some(guilds) = crate::session_effects::seen_guilds(&state.read())
    {
        server.guilds = guilds;
    }
    let mut status = status_of(&rail, &server);
    let mut count = None;
    let mut badges = vec![AppBadge::None; server.guilds.len()];
    if let Some(state) = live {
        let s = state.read();
        status.pulse = s.status != crate::state::ConnectionStatus::Ready;
        status.text = if status.pulse {
            crate::i18n::text("Reconnecting…", &[])
        } else if s.voice.channel_id().is_some() {
            crate::i18n::text("In voice", &[])
        } else {
            crate::i18n::text("Connected", &[])
        };
        count = badge_text(s.app_badge());
        for (guild, badge) in server.guilds.iter().zip(&mut badges) {
            *badge = match s.guild_mention_count(guild.id) {
                0 if s.guild_has_unread(guild.id) => AppBadge::Unread,
                0 => AppBadge::None,
                n => AppBadge::Count(n),
            };
        }
    }
    let (unread, mentions) = guild_activity(&badges);
    let label = server.label();
    let pending = rail.switching_to() == Some(server.key());
    let down = matches!(
        rail.reach.read().get(&server.key()),
        Some(Probe::Done(Reach::Down(_)))
    );
    let dot = if live.is_some() {
        if status.pulse {
            "var(--warn)"
        } else {
            "var(--up)"
        }
    } else if down {
        "var(--danger)"
    } else {
        "var(--text-dim)"
    };
    let tip = format!("{label} · {} · {}", status.text, server.route());
    let image = server.guilds.iter().find_map(|g| g.icon_image.clone());
    let target = server.clone();
    let to_check = server.clone();
    let key = server.key();
    rsx! {
        div { class: "dxf-capsule dxf-other-server", role: "group", aria_label: "{label}",
        OtherGuildTile {
            mark: crate::rail::chip_name(&label),
            label: crate::rail::chip_name(&label),
            name: if live.is_some() { tip.clone() } else { crate::i18n::text("{0}, not connected", std::slice::from_ref(&label)) },
            count,
            image,
            tip: if pending { crate::i18n::text("Checking it is up…", &[]) } else { tip },
            tint: crate::identity::signature_accent(&server.key()),
            pending: pending || status.pulse,
            dot: dot.to_string(),
            anchor,
            expanded: menu().is_some(),
            on_click: move |_| rail.request_switch(target.clone(), None),
            on_menu: move |_| super::shell::open_at(anchor, menu, true),
        }
        if !server.guilds.is_empty() {
            GuildList { server_key: server.key(), label: label.clone(), total: server.guilds.len(), current: false,
                unread, mentions,
                for (guild, badge) in server.guilds.iter().zip(badges) {
                    {
                        let target = server.clone();
                        let id = guild.id;
                        let count = badge_text(badge);
                        rsx! {
                            OtherGuildTile {
                                key: "{id}",
                                mark: crate::rail::chip_name(&guild.name),
                                label: guild.name.clone(),
                                image: guild.icon_image.clone(),
                                tip: crate::i18n::text("Open {0}", std::slice::from_ref(&guild.name)),
                                tint: crate::identity::signature_accent(&id.to_string()),
                                pending,
                                count,
                                on_click: move |_| rail.request_switch(target.clone(), Some(id)),
                            }
                        }
                    }
                }
            }
        }
        }
        if let Some(at) = menu() {
            super::shell::Menu {
                id: "dxf-other-server-menu",
                at,
                label: label.clone(),
                on_close: move |_| menu.set(None),
                div { class: "dxf-menu-head",
                    div { class: "dxf-menu-title", "{label}" }
                    div { class: "dxf-menu-sub", "{status.text}" }
                }
                if !server.guilds.is_empty() {
                    div { class: "dxf-menu-group",
                        for guild in server.guilds.iter().cloned() {
                            {
                                let target = server.clone();
                                rsx! {
                                    super::shell::MenuItem {
                                        key: "{guild.id}",
                                        label: crate::i18n::text("Open {0}", std::slice::from_ref(&guild.name)),
                                        icon: super::icons::ARROW_RIGHT,
                                        onclick: move |_| {
                                            menu.set(None);
                                            rail.request_switch(target.clone(), Some(guild.id));
                                        },
                                    }
                                }
                            }
                        }
                    }
                }
                if live.is_none() {
                div { class: "dxf-menu-group",
                    super::shell::MenuItem {
                        label: crate::i18n::text("Check whether it is up", &[]),
                        icon: super::icons::REFRESH,
                        onclick: move |_| {
                            menu.set(None);
                            rail.check(to_check.clone());
                        },
                    }
                    super::shell::MenuItem {
                        label: crate::i18n::text("Remove from rail", &[]),
                        icon: super::icons::CLOSE,
                        tone: "dxf-danger",
                        onclick: move |_| {
                            menu.set(None);
                            rail.remove(&key);
                        },
                    }
                }
                }
            }
        }
    }
}

#[component]
fn OtherGuildTile(
    mark: String,
    image: Option<String>,
    tip: String,
    tint: String,
    pending: bool,
    on_click: EventHandler<()>,
    #[props(default)] label: String,
    #[props(default)] name: Option<String>,
    #[props(default)] count: Option<String>,
    #[props(default)] dot: Option<String>,
    #[props(default)] anchor: Option<Signal<Option<std::rc::Rc<MountedData>>>>,
    #[props(default)] expanded: Option<bool>,
    #[props(default)] on_menu: Option<EventHandler<MouseEvent>>,
) -> Element {
    let cached = use_resource(use_reactive((&image,), move |(image,)| async move {
        let image = image?;
        let root = crate::identity::config_dir();
        match tokio::task::spawn_blocking(move || cached_icon(&root, &image)).await {
            Ok(image) => image,
            Err(error) => {
                tracing::debug!(%error, "could not read the saved community icon");
                None
            }
        }
    }));
    let picture = cached.read().as_ref().and_then(|image| image.clone());
    rsx! {
        super::shell::RailTile {
            label,
            name: name.unwrap_or_else(|| tip.clone()),
            tip,
            tint: picture.is_none().then_some(tint),
            dot,
            count,
            pulse: pending,
            expanded,
            anchor,
            on_click: move |_| on_click.call(()),
            on_menu,
            if let Some(src) = picture {
                img { class: "w-full h-full object-cover rounded-[13px]", src: "{src}", alt: "", draggable: false, "data-gif-hover": "true" }
            } else {
                "{mark}"
            }
        }
    }
}

use crate::rail::cached_icon;

/// Drives a switch from the rail: ask the server, then ask the person if
/// something would be lost, then hand it to the workspace to leave.
#[component]
pub fn SwitchHost(on_go: EventHandler<Switch>, on_browse: EventHandler<Switch>) -> Element {
    let rail = use_context::<ServerRail>();
    let state = use_app_state();
    let mut switch = rail.switch;
    let pool = use_context::<ConnectionsState>();

    use_effect(move || {
        let Some(asked) = switch() else { return };
        if asked.stage != Stage::Checking {
            return;
        }
        spawn(async move {
            let key = asked.server.key();
            if pool.server(&key).is_some() {
                if switch.peek().as_ref() != Some(&asked) {
                    return;
                }
                let cost = crate::rail::cost_of(&state.peek());
                if pool.browse_during_call(&asked) {
                    switch.set(None);
                } else if cost.call.is_some() || cost.hosting.is_some() {
                    switch.set(Some(Switch {
                        stage: Stage::Confirm,
                        ..asked
                    }));
                } else {
                    switch.set(None);
                    on_browse.call(asked);
                }
                return;
            }
            let answer = crate::net::probe(&asked.server.mode).await;
            if switch.peek().as_ref() != Some(&asked) {
                return;
            }
            learn_name(rail.known, &key, &answer);
            let mut reach = rail.reach;
            reach.write().insert(key, Probe::Done(answer.clone()));
            match crate::rail::probed(state, &asked.server, &answer) {
                crate::rail::Verdict::Down => switch.set(None),
                crate::rail::Verdict::Confirm if pool.browse_during_call(&asked) => {
                    switch.set(None)
                }
                crate::rail::Verdict::Confirm => switch.set(Some(Switch {
                    stage: Stage::Confirm,
                    ..asked
                })),
                crate::rail::Verdict::Go => {
                    switch.set(None);
                    on_browse.call(asked);
                }
            }
        });
    });

    let Some(asked) = switch().filter(|s| s.stage == Stage::Confirm) else {
        return rsx! {};
    };
    let cost = cost_of(&state.read());
    let label = asked.server.label();
    let cancel = move |_| switch.set(None);
    let go = move |_| on_go.call(asked.clone());

    rsx! {
        div {
            class: "dxf-backdrop-in fixed inset-0 z-50 flex items-center justify-center bg-black/50",
            onclick: cancel,
            div {
                class: "dxf-modal-in w-[26rem] flex flex-col bg-[var(--panel-solid)] border border-[var(--border)] rounded-lg shadow-xl overflow-hidden",
                "data-dxf-steady": "true",
                onclick: move |e| e.stop_propagation(),
                div { class: "px-4 py-3 border-b border-[var(--border)]",
                    h3 { class: "text-sm font-medium text-[var(--warn)]", {crate::i18n::text("Switch to {0}?", std::slice::from_ref(&(label)))} }
                }
                div { class: "px-4 py-3 flex flex-col gap-2 text-sm text-[var(--text-muted)]",
                    if let Some(channel) = cost.call {
                        p { {crate::i18n::text("You'll leave the voice call in {0}, along with any screen share or camera.", std::slice::from_ref(&(channel)))} }
                    }
                    if let Some(others) = cost.hosting {
                        p {
                            {crate::i18n::text("This machine is the server you're on. Switching shuts it down", &[])}
                            match others {
                                0 => rsx! { {crate::i18n::text("; nobody else is connected right now.", &[])} },
                                1 => rsx! { {crate::i18n::text(", and the one other person connected is dropped.", &[])} },
                                n => rsx! { {crate::i18n::text(", and the {0} other people connected are dropped.", &[(n).to_string()])} },
                            }
                        }
                    }
                    p { class: "text-[var(--text-dim)]",
                        {crate::i18n::text("If {0} doesn't let you in, you come back here. Calls in DMs carry on either way.", std::slice::from_ref(&(label)))}
                    }
                }
                div { class: "px-4 py-3 border-t border-[var(--border)] flex items-center justify-end gap-2",
                    button {
                        class: "dxf-btn-quiet",
                        onclick: cancel,
                        {crate::i18n::text("Stay", &[])}
                    }
                    button {
                        class: "dxf-cta",
                        onclick: go,
                        {crate::i18n::text("Switch", &[])}
                    }
                }
            }
        }
    }
}

/// A server is added by what a friend would send: a code, a name, or an
/// address. Adding only lists it; going there is a click on the rail.
/// Adding a server from inside a session: listed and checked, or listed and switched to.
#[component]
pub fn AddServerDialog() -> Element {
    let rail = use_context::<ServerRail>();
    let mut known = rail.known;
    let identity = rail.identity.read().clone();
    let mut list = move |mode: SessionMode| {
        let server = KnownServer::new(mode.clone());
        {
            let mut list = known.write();
            known_servers::upsert(&mut list, mode, None);
            known_servers::save(&list);
        }
        server
    };
    rsx! {
        super::add_server::AddServerDialog {
            identity,
            known,
            on_add: move |mode| {
                let server = list(mode);
                rail.check(server);
            },
            on_go: move |mode: SessionMode| {
                if known_servers::server_key(&mode) == rail.current_key() {
                    return;
                }
                let server = list(mode);
                rail.request_switch(server, None);
            },
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::render_check::Checked;

    #[test]
    fn collapsed_background_list_combines_only_community_badges() {
        use AppBadge::{Count, None, Unread};
        assert_eq!(guild_activity(&[None, None]), (false, 0));
        assert_eq!(guild_activity(&[None, Unread]), (true, 0));
        assert_eq!(guild_activity(&[Count(2), Unread, Count(3)]), (true, 5));
    }

    #[test]
    fn community_lists_toggle_independently_and_survive_reload() {
        use dioxus::core::{AttributeValue, Mutation};
        use std::{any::Any, rc::Rc};
        let _root = crate::identity::test_config_dir();
        dioxus::html::set_event_converter(Box::new(dioxus::html::SerializedHtmlEventConverter));
        let mount = |shown: &str, hidden: &str| {
            let mut dom = VirtualDom::new(|| {
                use_context_provider(|| Signal::new(crate::settings::load_or_default()));
                rsx! {
                    GuildList { server_key: "a", label: "A", total: 3, current: true, unread: true, mentions: 7, "Alpha" }
                    GuildList { server_key: "b", label: "B", total: 2, current: false, unread: true, mentions: 5, "Beta" }
                }
            });
            let edits = dom.rebuild_to_vec().edits;
            for (count, visible) in [(shown, true), (hidden, false)] {
                assert_eq!(
                    edits.iter().any(|edit| matches!(edit,
                        Mutation::CreateTextNode { value, .. } if value == count
                    )),
                    visible
                );
            }
            let buttons = edits
                .into_iter()
                .filter_map(|edit| match edit {
                    Mutation::SetAttribute {
                        name: "aria-expanded",
                        value: AttributeValue::Text(value),
                        id,
                        ..
                    } => Some((id, value)),
                    _ => None,
                })
                .collect::<Vec<_>>();
            (dom, buttons)
        };
        let (mut dom, buttons) = mount("5", "7");
        assert_eq!(buttons.len(), 2);
        assert_eq!(buttons[0].1, "true");
        assert_eq!(buttons[1].1, "false");
        for (id, _) in buttons {
            let event: Rc<dyn Any> = Rc::new(dioxus::html::PlatformEventData::new(Box::new(
                dioxus::html::SerializedMouseData::default(),
            )));
            dom.runtime()
                .handle_event("click", Event::new(event, true), id);
            dom.render_checked();
        }
        let (_, saved) = mount("7", "5");
        assert_eq!(saved[0].1, "false");
        assert_eq!(saved[1].1, "true");
    }

    #[test]
    fn disconnected_community_photos_use_disk_cache_and_misses_have_no_image() {
        let root = crate::identity::test_config_dir();
        let address = format!("{}.png", "a".repeat(64));
        let reference = format!("media:{address}");
        let data = "data:image/png;base64,cached";
        assert_eq!(cached_icon(&root, &reference), None);
        crate::emoji::store_cached(&root, &address, data);
        assert_eq!(cached_icon(&root, &reference).as_deref(), Some(data));
        assert_eq!(cached_icon(&root, data).as_deref(), Some(data));
        assert_eq!(cached_icon(&root, "media:../../outside.png"), None);
        std::fs::remove_dir_all(root).unwrap();
    }

    #[tokio::test]
    async fn other_server_tile_renders_its_photo_after_loading() {
        use dioxus::core::{AttributeValue, Mutation};
        let root = crate::identity::test_config_dir();
        let address = format!("{}.png", "b".repeat(64));
        crate::emoji::store_cached(&root, &address, "data:image/png;base64,cached");
        let mut dom = VirtualDom::new_with_props(
            |image: String| {
                rsx! {
                    OtherGuildTile {
                        mark: "C", image: Some(image),
                        tip: "Community", tint: "orange", pending: false, on_click: |_| {}
                    }
                }
            },
            format!("media:{address}"),
        );
        dom.rebuild_checked();
        tokio::time::timeout(std::time::Duration::from_secs(2), async {
            loop {
                dom.wait_for_work().await;
                let edits = dom.render_checked().edits;
                if edits.iter().any(|edit| {
                    matches!(edit,
                        Mutation::SetAttribute { name: "src", value: AttributeValue::Text(src), .. }
                            if src == "data:image/png;base64,cached"
                    )
                }) {
                    break;
                }
            }
        })
        .await
        .unwrap();
        std::fs::remove_dir_all(root).unwrap();
    }
}
