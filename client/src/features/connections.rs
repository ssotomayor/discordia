//! Each mounted workspace owns its gateway. The account services always see
//! the foreground workspace through a separate signal handle.
use dioxus::prelude::*;

use super::server_rail::Switch;
use crate::known_servers::{KnownServer, server_key};
use crate::state::{AppState, GatewayTx, SessionParams};

#[derive(Clone)]
struct Connection {
    params: SessionParams,
    key: String,
    state: Signal<AppState>,
    gateway: Signal<Option<Runtime>>,
}

impl Connection {
    // These signals live in the pool's scope. Removing a row from the pool alone
    // leaves its runtime senders, history and image cache alive until sign-out.
    // Only release a retired server after the account has moved to its successor.
    fn release(mut self) {
        self.gateway.set(None);
        self.state.set(AppState::empty());
    }
}

#[derive(Clone, Copy)]
pub(super) struct ConnectionsState {
    account: Signal<AppState>,
    // Least recently used first, foreground last.
    servers: Signal<Vec<Connection>>,
    pub known: Signal<Vec<KnownServer>>,
    closing: Signal<bool>,
}

impl ConnectionsState {
    fn new(account: Signal<AppState>, params: SessionParams) -> Self {
        let first = Signal::new(AppState::empty());
        first.point_to(account).expect("mounted account");
        Self {
            account,
            servers: Signal::new(vec![Connection {
                key: server_key(&params.mode),
                params,
                state: first,
                gateway: Signal::new(None),
            }]),
            known: Signal::new(crate::known_servers::load()),
            closing: Signal::new(false),
        }
    }

    pub fn server(self, key: &str) -> Option<Signal<AppState>> {
        self.servers
            .read()
            .iter()
            .find(|c| c.key == key)
            .map(|c| c.state)
    }

    fn focus(self, mut from: Signal<AppState>, mut to: Signal<AppState>) {
        if from == to {
            return;
        }
        // The account handle and the connection handles are distinct. Redirect
        // just the former so network tasks can never write into another server.
        self.account.point_to(to).expect("mounted server state");
        from.write().foreground_server(&mut to.write());
    }

    fn destination(self, target: &Switch) -> Option<Connection> {
        if *self.closing.peek() {
            return None;
        }
        let key = target.server.key();
        let previous = self.servers.peek().last()?.clone();
        if key == previous.key {
            return None;
        }
        let next = if let Some(entry) = self.servers.peek().iter().find(|c| c.key == key) {
            entry.clone()
        } else {
            let scope = self.servers.origin_scope();
            Connection {
                params: SessionParams {
                    mode: target.server.mode.clone(),
                    identity: previous.params.identity.clone(),
                },
                key,
                state: Signal::new_in_scope(AppState::empty(), scope),
                gateway: Signal::new_in_scope(None, scope),
            }
        };
        Some(next)
    }

    pub(super) fn browse_during_call(mut self, target: &Switch) -> bool {
        if target.voice_invite.is_some()
            || matches!(
                target.server.mode,
                crate::state::SessionMode::SelfHost { .. }
            )
            || self.account.peek().voice.channel_id().is_none()
        {
            return false;
        }
        let Some(mut next) = self.destination(target) else {
            return false;
        };
        self.account
            .peek()
            .copy_server_settings(&mut next.state.write());
        next.state.write().app_foreground = false;
        // The call's secondary panel only shows guild chats. A regular server
        // switch must instead restore Home when that is where the user left it.
        let guild = target.guild.or_else(|| {
            let s = next.state.peek();
            s.dm_mode.then_some(s.selected_guild).flatten()
        });
        Self::select(&mut next, guild, None);
        let key = next.key.clone();
        if !self.servers.peek().iter().any(|c| c.key == key) {
            // Keeping the call last keeps its workspace and all media bridges mounted.
            let mut servers = self.servers.write();
            let index = servers.len() - 1;
            servers.insert(index, next);
        }
        self.account.write().browsing_server = Some(key);
        true
    }

    fn open(mut self, target: Switch, replacing: bool) -> Option<SessionParams> {
        let mut next = self.destination(&target)?;
        let mut previous = self.servers.peek().last()?.clone();
        previous.state.write().browsing_server = None;
        self.focus(previous.state, next.state);
        self.servers.write().retain(|c| c.key != next.key);
        if replacing {
            self.servers.write().retain(|c| c.key != previous.key);
            previous.release();
        }
        Self::select(&mut next, target.guild, target.voice_invite);
        let params = next.params.clone();
        self.servers.write().push(next);
        Some(params)
    }

    fn select(
        next: &mut Connection,
        guild: Option<crate::protocol::Id>,
        voice_invite: Option<crate::state::PendingVoiceInvite>,
    ) {
        if let Some(runtime) = next.gateway.peek().clone()
            && next.state.peek().status == crate::state::ConnectionStatus::Ready
        {
            let gateway = runtime.gateway_tx;
            if let Some(guild) = guild {
                let channel = crate::channel_selection::pick_guild(&mut next.state.write(), guild);
                if let Some(channel) = channel {
                    crate::channel_selection::open_text_channel(&mut next.state, &gateway, channel);
                }
            }
            if let Some(invite) = voice_invite
                && let Some(message) = next.state.write().follow_voice_invite(invite)
            {
                gateway.send(message);
            }
        } else {
            let mut s = next.state.write();
            s.open_guild_on_ready = guild;
            s.voice_invite_on_ready = voice_invite;
        }
    }

    fn ended(
        mut self,
        key: &str,
        reason: String,
        connect: EventHandler<SessionParams>,
        disconnect: EventHandler<String>,
    ) {
        if *self.closing.peek() {
            return;
        }
        let Some(index) = self.servers.peek().iter().position(|c| c.key == key) else {
            return;
        };
        let was_active = index + 1 == self.servers.peek().len();
        if was_active || self.account.peek().browsing_server.as_deref() == Some(key) {
            self.account.write().browsing_server = None;
        }
        let mut old = self.servers.write().remove(index);
        let next = self.servers.peek().last().cloned();
        let Some(next) = next else {
            old.gateway.set(None);
            disconnect.call(reason);
            return;
        };
        if was_active {
            self.focus(old.state, next.state);
        }
        old.release();
        if was_active {
            connect.call(next.params);
        }
        if !reason.is_empty() {
            self.account.write().error_toast = Some(reason);
        }
    }
}

#[derive(Clone)]
pub(super) struct Runtime {
    pub gateway_tx: GatewayTx,
    pub gateway_shutdown: crate::net::GatewayShutdown,
    pub voice_tx: tokio::sync::mpsc::UnboundedSender<crate::voice_cmd::VoiceCmd>,
    pub lost: Signal<Option<String>>,
}

#[component]
fn ConnectedServer(
    params: SessionParams,
    display_name: String,
    state: Signal<AppState>,
    mut slot: Signal<Option<Runtime>>,
    active: ReadSignal<bool>,
    on_connect: EventHandler<SessionParams>,
    on_disconnect: EventHandler<String>,
) -> Element {
    let mut pool = use_context::<ConnectionsState>();
    let mut lost = use_signal(|| None::<String>);
    provide_context(state);
    let runtime = use_context_provider(|| {
        let voice_tx = super::voice::spawn_voice_service(state);
        let (gateway_tx, gateway_shutdown) =
            crate::net::spawn_gateway(params.clone(), state, voice_tx.clone(), move |reason| {
                lost.set(Some(reason))
            });
        let runtime = Runtime {
            gateway_tx,
            gateway_shutdown,
            voice_tx,
            lost,
        };
        slot.set(Some(runtime.clone()));
        runtime
    });
    super::push::use_mention_push(state, runtime.gateway_tx.clone(), params.identity.clone());
    super::push::use_attention(state, runtime.gateway_tx.clone());
    let key = server_key(&params.mode);
    let background = key.clone();
    use_effect(move || {
        if !active()
            && let Some(reason) = lost()
        {
            pool.ended(&background, reason, on_connect, on_disconnect);
        }
    });
    let quitting = use_context::<crate::app::QuitRequest>();
    let sign_out = use_context::<super::account::SignOutAfterLeave>();
    let switch = move |target, replacing| {
        if let Some(params) = pool.open(target, replacing) {
            on_connect.call(params);
        }
    };
    rsx! {
        if active() {
            super::workspace::WorkspaceView {
                params,
                display_name,
                on_browse: move |target| switch(target, false),
                on_switch: move |target| switch(target, true),
                on_disconnect: move |reason: String| {
                    if quitting.requested() || *sign_out.0.peek() {
                        pool.closing.set(true);
                        let pending: Vec<_> = pool.servers.peek().iter()
                            .filter(|c| c.key != key)
                            .filter_map(|c| c.gateway.peek().as_ref().map(|r| r.gateway_shutdown.clone()))
                            .collect();
                        spawn(async move {
                            let shutdown = futures_util::future::join_all(pending.iter().map(|g| g.close()));
                            let _ = tokio::time::timeout(crate::session_effects::LEAVE_TIMEOUT, shutdown).await;
                            on_disconnect.call(reason);
                        });
                    } else {
                        pool.ended(&key, reason, on_connect, on_disconnect);
                    }
                },
            }
        }
    }
}

#[component]
pub(super) fn Connections(
    params: SessionParams,
    display_name: String,
    on_connect: EventHandler<SessionParams>,
    on_disconnect: EventHandler<String>,
) -> Element {
    let account = crate::state::use_app_state();
    let pool = use_context_provider(|| ConnectionsState::new(account, params.clone()));
    let mut background = use_context::<crate::app_badge::BackgroundBadge>().0;
    let unread = use_memo(move || {
        pool.servers
            .read()
            .iter()
            .rev()
            .skip(1)
            .map(|c| c.state.read().app_badge())
            .fold(crate::state::AppBadge::None, crate::app_badge::combine)
    });
    use_effect(move || background.set(unread()));
    use_drop(move || {
        if let Ok(mut badge) = background.try_write() {
            *badge = crate::state::AppBadge::None;
        }
    });
    let entries = pool.servers.read().clone();
    let active = entries.last().map(|entry| entry.state);
    rsx! {
        for entry in entries {
            ConnectedServer {
                key: "{crate::app::session_key(&entry.params)}",
                params: entry.params.clone(),
                state: entry.state,
                active: active == Some(entry.state),
                slot: entry.gateway,
                display_name: display_name.clone(),
                on_connect,
                on_disconnect,
            }
        }
    }
}

#[derive(Clone, Copy)]
pub(super) struct BrowsingChat(pub Signal<AppState>);

#[component]
pub(super) fn ChatPanel() -> Element {
    let owner = crate::state::use_app_state();
    let pool = try_use_context::<ConnectionsState>();
    let key = use_memo(move || owner.read().browsing_server.clone());
    if let (Some(pool), Some(key)) = (pool, key())
        && let Some(entry) = pool.servers.read().iter().find(|e| e.key == key).cloned()
    {
        return rsx! {
            ServerChat { key: "{key}", owner, state: entry.state, slot: entry.gateway, mode: entry.params.mode }
        };
    }
    rsx! { super::chat::ChatView {} }
}

#[component]
fn ServerChat(
    mut owner: Signal<AppState>,
    mut state: Signal<AppState>,
    slot: Signal<Option<Runtime>>,
    mode: crate::state::SessionMode,
) -> Element {
    use crate::protocol::{ChannelKind, Id};
    provide_context(mode.clone());
    let server = KnownServer::new(mode);
    let label = state
        .read()
        .server_info
        .name
        .clone()
        .filter(|n| !n.is_empty())
        .unwrap_or_else(|| server.label());
    provide_context(state);
    provide_context(BrowsingChat(owner));
    let polls = use_signal(|| None::<Id>);
    provide_context(super::polls::PollTarget(polls));
    let visible = use_memo(move || owner.read().app_foreground);
    use_effect(move || {
        if visible() {
            let selected = {
                let s = state.read();
                s.selected_channel
                    .filter(|id| s.channel_unread.contains(id))
            };
            if let Some(id) = selected {
                state.write().mark_channel_read(id);
            }
        }
    });
    let revision = use_memo(move || state.read().read_marks_revision);
    use_effect(move || {
        let _ = revision();
        owner.write().adopt_read_marks(&state.peek().read_marks());
    });
    let gateway = slot.read().as_ref().map(|r| r.gateway_tx.clone());
    let s = state.read();
    let guild = s.selected_guild;
    let selected = s.selected_channel;
    let mut channels = s
        .channels
        .iter()
        .filter(|c| Some(c.guild_id) == guild && c.kind == ChannelKind::Text)
        .collect::<Vec<_>>();
    channels.sort_by_key(|c| c.position);
    let ready = s.status == crate::state::ConnectionStatus::Ready;
    if let Some(tx) = gateway.as_ref() {
        provide_context(tx.clone());
    }
    let choose = gateway.clone();
    let field = "min-w-0 flex-1 text-xs rounded-lg bg-[var(--panel2)] text-[var(--text)] px-2 py-1";
    rsx! {
        div { class: "flex items-center gap-2 shrink-0 px-3 py-2 border-b border-[var(--border)]",
            button { class: "dxf-btn-quiet dxf-btn-sm", onclick: move |_| owner.write().browsing_server = None,
                "← " {crate::i18n::text("Back", &[])}
            }
            span { class: "truncate text-xs font-semibold text-[var(--accent)]", style: "max-width:25%", title: "{label}", "{label}" }
            if ready {
                select { class: field, aria_label: crate::i18n::text("Community", &[]),
                    onchange: move |event| {
                        if let (Ok(id), Some(tx)) = (event.value().parse::<Id>(), choose.as_ref()) {
                            let channel = crate::channel_selection::pick_guild(&mut state.write(), id);
                            if let Some(channel) = channel {
                                crate::channel_selection::open_text_channel(&mut state, tx, channel);
                            }
                        }
                    },
                    for g in &s.guilds {
                        option { key: "{g.id}", value: "{g.id}", selected: Some(g.id) == guild, "{g.name}" }
                    }
                }
                select { class: field, aria_label: crate::i18n::text("Channels", &[]),
                    onchange: move |event| {
                        if let (Ok(id), Some(tx)) = (event.value().parse::<Id>(), gateway.as_ref()) {
                            crate::channel_selection::open_text_channel(&mut state, tx, id);
                        }
                    },
                    for c in channels {
                        option { key: "{c.id}", value: "{c.id}", selected: Some(c.id) == selected,
                            disabled: s.entry_refusal(c).is_some(), "# {c.name}"
                        }
                    }
                }
            }
        }
        if ready && slot.read().is_some() {
            super::workspace::ErrorToast {}
            super::polls::PollDialog {}
            super::chat::ImageViewer {}
            super::guilds::RulesPromptDialog {}
            super::chat::ChatView {}
        } else {
            div { class: "p-4 text-sm text-[var(--text-muted)]", {crate::i18n::text("Connecting…", &[])} }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::protocol::{ClientMessage, Id};
    use crate::render_check::Checked;
    use crate::state::{ConnectionStatus, DmInfo, SessionMode};
    use std::time::Duration;

    async fn server() -> (KnownServer, discordia_server::ServerHandle) {
        let dir = std::env::temp_dir().join(format!("discordia-parallel-{}", Id::new_v4()));
        let config = discordia_server::ServerConfig {
            livekit: discordia_server::livekit::LiveKitConfig::from_env(&dir),
            operators: Default::default(),
            identities: Default::default(),
            launch: Default::default(),
            data_dir: dir,
            admission: Default::default(),
        };
        let handle = discordia_server::spawn("127.0.0.1:0".parse().unwrap(), 100, config)
            .await
            .unwrap();
        let server = KnownServer::new(SessionMode::Remote {
            server_url: format!("ws://{}", handle.addr),
        });
        (server, handle)
    }

    async fn until(dom: &mut VirtualDom, done: impl Fn() -> bool) {
        tokio::time::timeout(Duration::from_secs(20), async {
            while !dom.in_scope(ScopeId::ROOT, &done) {
                let _ = tokio::time::timeout(Duration::from_millis(20), dom.wait_for_work()).await;
                dom.render_checked();
            }
        })
        .await
        .expect("gateway did not reach the expected state");
    }

    fn start(mut entry: Connection) -> Runtime {
        let mut lost = Signal::new(None);
        let (voice_tx, _) = tokio::sync::mpsc::unbounded_channel();
        let (gateway_tx, gateway_shutdown) =
            crate::net::spawn_gateway(entry.params, entry.state, voice_tx.clone(), move |error| {
                lost.set(Some(error))
            });
        let runtime = Runtime {
            gateway_tx,
            gateway_shutdown,
            voice_tx,
            lost,
        };
        entry.gateway.set(Some(runtime.clone()));
        runtime
    }

    #[tokio::test]
    async fn switching_preserves_both_live_gateways_and_the_account_inbox() {
        crate::identity::test_config_dir();
        let (a, first) = server().await;
        let (b, second) = server().await;
        let mut dom = VirtualDom::new(|| {
            let mounted = use_context_provider(|| Signal::new(None::<ConnectionsState>));
            use_context_provider(crate::nostr::service::NostrTx::test_channel);
            use_context_provider(|| Signal::new(crate::settings::ClientSettings::default()));
            let Some(pool) = *mounted.read() else {
                return rsx! {};
            };
            provide_context(pool);
            provide_context(pool.account);
            provide_context(pool.servers.peek()[0].params.identity.clone());
            rsx! { ChatPanel {} }
        });
        dom.rebuild_checked();
        let dm = Id::new_v4();
        let (pool, mut one, first_gateway) = dom.in_scope(ScopeId::ROOT, || {
            let mut account = Signal::new(AppState::empty());
            account.write().dms.push(DmInfo {
                channel_id: dm,
                other_pubkey: "peer".into(),
            });
            account.write().messages.insert(dm, Vec::new());
            account.write().app_foreground = true;
            let pool = ConnectionsState::new(
                account,
                SessionParams {
                    mode: a.mode.clone(),
                    identity: crate::identity::Identity::create("Desktop").unwrap(),
                },
            );
            let entry = pool.servers.peek()[0].clone();
            (pool, entry.state, start(entry))
        });
        until(&mut dom, || one.peek().status == ConnectionStatus::Ready).await;
        let call = Id::new_v4();
        let (mut two, second_gateway) = dom.in_scope(ScopeId::ROOT, || {
            one.write()
                .voice
                .force(crate::state::CallState::Connected(call));
            assert!(pool.browse_during_call(&Switch::to(b.clone())));
            assert_eq!(one.peek().browsing_server, Some(b.key()));
            assert_eq!(pool.servers.peek().last().unwrap().key, a.key());
            assert_eq!(one.peek().voice.channel_id(), Some(call));
            assert!(one.peek().messages.contains_key(&dm));
            let entry = pool.servers.peek()[0].clone();
            (entry.state, start(entry))
        });
        until(&mut dom, || two.peek().status == ConnectionStatus::Ready).await;
        let mut mounted = dom.in_scope(
            ScopeId::APP,
            consume_context::<Signal<Option<ConnectionsState>>>,
        );
        mounted.set(Some(pool));
        dom.render_checked();
        second_gateway.gateway_tx.send(ClientMessage::CreateGuild {
            name: "Chat during call".into(),
            template: None,
        });
        until(&mut dom, || {
            two.peek()
                .guilds
                .iter()
                .any(|g| g.name == "Chat during call")
        })
        .await;
        let (target, channel_id) = dom.in_scope(ScopeId::ROOT, || {
            let mut target = Switch::to(b.clone());
            target.guild = two
                .peek()
                .guilds
                .iter()
                .find(|g| g.name == "Chat during call")
                .map(|g| g.id);
            assert!(pool.browse_during_call(&target));
            assert_eq!(pool.servers.peek().len(), 2);
            assert_eq!(one.peek().voice.channel_id(), Some(call));
            assert!(two.peek().voice.channel_id().is_none());
            assert_eq!(two.peek().selected_guild, target.guild);
            crate::rail::open_dm_home(&mut two.write(), false);
            assert!(two.peek().dm_mode);
            assert!(pool.browse_during_call(&Switch::to(b.clone())));
            assert!(!two.peek().dm_mode);
            assert_eq!(two.peek().selected_guild, target.guild);
            assert_eq!(two.peek().readies, 1);
            (target, two.peek().selected_channel.unwrap())
        });
        second_gateway.gateway_tx.send(ClientMessage::SendMessage {
            channel_id,
            content: "Only on the second server".into(),
            image: None,
            image_name: None,
            image_preview: None,
            reply_to: None,
        });
        until(&mut dom, || {
            two.peek().messages.get(&channel_id).is_some_and(|rows| {
                rows.iter()
                    .any(|m| m.content == "Only on the second server")
            })
        })
        .await;
        mounted.set(None);
        dom.render_checked();
        dom.in_scope(ScopeId::ROOT, || {
            assert!(!one.peek().messages.contains_key(&channel_id));
            assert_eq!(one.peek().voice.channel_id(), Some(call));
            let mut invite = target.clone();
            invite.voice_invite = Some(crate::state::PendingVoiceInvite {
                guild_id: target.guild.unwrap(),
                channel_id: Id::new_v4(),
                code: None,
                expires_at: None,
            });
            assert!(!pool.browse_during_call(&invite));
            one.write().voice.force_channel(None);
            assert!(!pool.browse_during_call(&target));
            pool.open(target, false).unwrap();
            assert!(pool.account.peek().messages.contains_key(&dm));
            assert!(!one.peek().app_foreground);
            assert!(!one.peek().messages.contains_key(&dm));
            let guild = two.peek().selected_guild.unwrap();
            crate::rail::open_dm_home(&mut two.write(), false);
            let home_channel = two.peek().selected_channel;
            pool.open(Switch::to(a.clone()), false).unwrap();
            pool.open(Switch::to(b.clone()), false).unwrap();
            assert!(two.peek().dm_mode);
            assert_eq!(two.peek().selected_channel, home_channel);
            assert_eq!(two.peek().selected_guild, Some(guild));
        });
        first_gateway.gateway_tx.send(ClientMessage::CreateGuild {
            name: "First only".into(),
            template: None,
        });
        until(&mut dom, || {
            one.peek().guilds.iter().any(|g| g.name == "First only")
        })
        .await;
        dom.in_scope(ScopeId::ROOT, || {
            assert!(
                pool.account
                    .peek()
                    .guilds
                    .iter()
                    .all(|g| g.name != "First only")
            );
            pool.open(Switch::to(a.clone()), false).unwrap();
            assert!(
                pool.account
                    .peek()
                    .guilds
                    .iter()
                    .any(|g| g.name == "First only")
            );
            assert!(pool.account.peek().messages.contains_key(&dm));
            assert!(one.peek().app_foreground);
            assert!(!two.peek().app_foreground);
            assert_eq!(pool.servers.peek().len(), 2);
            assert!(pool.server(&a.key()) == Some(one));
            assert!(pool.server(&b.key()) == Some(two));
        });
        second_gateway.gateway_tx.send(ClientMessage::CreateGuild {
            name: "Second only".into(),
            template: None,
        });
        until(&mut dom, || {
            two.peek().guilds.iter().any(|g| g.name == "Second only")
        })
        .await;
        dom.in_scope(ScopeId::ROOT, || {
            for state in [one, two] {
                assert_eq!(state.peek().readies, 1);
                assert_eq!(state.peek().status, ConnectionStatus::Ready);
            }
            let mut disconnected = Signal::new(false);
            let expected = b.key();
            let retired = pool
                .servers
                .peek()
                .iter()
                .find(|c| c.key == a.key())
                .unwrap()
                .clone();
            let bytes = std::sync::Arc::new("cached attachment".to_string());
            let weak = std::sync::Arc::downgrade(&bytes);
            one.write()
                .emoji_images
                .insert_shared("retired".into(), bytes);
            pool.ended(
                &a.key(),
                String::new(),
                EventHandler::new(move |params: SessionParams| {
                    assert_eq!(server_key(&params.mode), expected);
                }),
                EventHandler::new(move |_| disconnected.set(true)),
            );
            assert!(!disconnected());
            assert!(retired.gateway.peek().is_none());
            assert!(weak.upgrade().is_none());
            assert!(one.peek().messages.is_empty());
            assert_eq!(pool.servers.peek().len(), 1);
            assert!(pool.account.peek().messages.contains_key(&dm));
            assert!(
                pool.account
                    .peek()
                    .guilds
                    .iter()
                    .any(|g| g.name == "Second only")
            );
        });
        drop(dom);
        first.abort();
        second.abort();
    }
}
