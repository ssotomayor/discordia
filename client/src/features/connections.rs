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

    fn open(mut self, target: Switch, replacing: bool) -> Option<SessionParams> {
        if *self.closing.peek() {
            return None;
        }
        let key = target.server.key();
        let previous = self.servers.peek().last()?.clone();
        let index = self.servers.peek().iter().position(|c| c.key == key);
        let mut next = if let Some(index) = index {
            self.servers.write().remove(index)
        } else {
            let scope = self.servers.origin_scope();
            Connection {
                params: SessionParams {
                    mode: target.server.mode,
                    identity: previous.params.identity.clone(),
                },
                key,
                state: Signal::new_in_scope(AppState::empty(), scope),
                gateway: Signal::new_in_scope(None, scope),
            }
        };
        self.focus(previous.state, next.state);
        if replacing {
            self.servers.write().retain(|c| c.key != previous.key);
        }
        if let Some(runtime) = next.gateway.peek().clone() {
            let gateway = runtime.gateway_tx;
            if let Some(guild) = target.guild {
                let channel = crate::channel_selection::pick_guild(&mut next.state.write(), guild);
                if let Some(channel) = channel {
                    crate::channel_selection::open_text_channel(&mut next.state, &gateway, channel);
                }
            }
            if let Some(invite) = target.voice_invite
                && let Some(message) = next.state.write().follow_voice_invite(invite)
            {
                gateway.send(message);
            }
        } else {
            let mut s = next.state.write();
            s.open_guild_on_ready = target.guild;
            s.voice_invite_on_ready = target.voice_invite;
        }
        let params = next.params.clone();
        self.servers.write().push(next);
        Some(params)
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
        let old = self.servers.write().remove(index);
        let next = self.servers.peek().last().cloned();
        let Some(next) = next else {
            disconnect.call(reason);
            return;
        };
        if was_active {
            self.focus(old.state, next.state);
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
        let mut dom = VirtualDom::new(|| rsx! {});
        dom.rebuild_checked();
        let dm = Id::new_v4();
        let (pool, one, first_gateway) = dom.in_scope(ScopeId::ROOT, || {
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
        let (two, second_gateway) = dom.in_scope(ScopeId::ROOT, || {
            pool.open(Switch::to(b.clone()), false).unwrap();
            let entry = pool.servers.peek()[1].clone();
            assert!(pool.account.peek().messages.contains_key(&dm));
            assert!(!one.peek().app_foreground);
            assert!(!one.peek().messages.contains_key(&dm));
            (entry.state, start(entry))
        });
        until(&mut dom, || two.peek().status == ConnectionStatus::Ready).await;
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
            pool.ended(
                &a.key(),
                String::new(),
                EventHandler::new(move |params: SessionParams| {
                    assert_eq!(server_key(&params.mode), expected);
                }),
                EventHandler::new(move |_| disconnected.set(true)),
            );
            assert!(!disconnected());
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
