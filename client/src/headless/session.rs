//! A server session, as `WorkspaceView` runs it, without Dioxus. Voice is not here
//! yet: the gateway's voice commands go nowhere, and leaving stops no media.

use std::time::Duration;

use tokio::sync::{mpsc, watch};

use super::account::{Account, Memo};
use crate::known_servers::KnownServer;
use crate::net::{GatewayShutdown, spawn_gateway};
use crate::nostr::service::NostrTx;
use crate::protocol::{ClientMessage, Id};
use crate::service_task::{self, Owner};
use crate::session_effects as effects;
use crate::settings::ClientSettings;
use crate::state::{AppState, GatewayTx, SessionMode, SessionParams};
use crate::store::Store;

const STOP_PATIENCE: Duration = Duration::from_secs(5);

/// What only the owner of the session can do: it ends the session to do it.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Request {
    /// The gateway ended the session, with its report.
    Lost(String),
    /// A mention tap names a guild on another saved server.
    Switch {
        server: KnownServer,
        guild: Option<Id>,
    },
}

pub(crate) struct Session {
    params: SessionParams,
    state: Store<AppState>,
    gateway: GatewayTx,
    shutdown: GatewayShutdown,
    requests: mpsc::UnboundedReceiver<Request>,
    owner: Owner,
}

/// Where leaving goes: `on_disconnect` or `on_switch`.
pub(crate) enum Then {
    Home {
        fallback: Option<Box<effects::Fallback>>,
        /// The gateway's report; empty for a leave someone asked for.
        reason: String,
    },
    /// The switch arms its own fallback once the old session is gone.
    Switch,
}

/// Where a session went once it was left.
pub(crate) struct Left {
    /// A switch that never got in goes back here (`session_effects::session_ended`).
    pub back: Option<SessionParams>,
    /// Tasks still alive after the session's patience ran out.
    pub tasks: usize,
}

impl Session {
    /// As `WorkspaceView` mounting under `account`. Must run inside its `LocalSet`.
    pub(crate) fn start(account: &Account, mode: SessionMode) -> Self {
        let params = SessionParams {
            mode,
            identity: account.identity().clone(),
        };
        let _ = crate::session::begin(&params.mode);
        let state = account.state();
        let owner = Owner::new();
        let (requests_tx, requests) = mpsc::unbounded_channel();
        let (gateway, shutdown) = service_task::owned_by(owner, || {
            // No voice engine here: its commands are dropped with the receiver.
            let (voice_tx, _) = mpsc::unbounded_channel();
            let lost = requests_tx.clone();
            let (gateway, shutdown) =
                spawn_gateway(params.clone(), state, voice_tx, move |reason| {
                    let _ = lost.send(Request::Lost(reason));
                });
            let watcher = Effects {
                params: params.clone(),
                state,
                settings: account.settings(),
                gateway: gateway.clone(),
                nostr: account.nostr().clone(),
                requests: requests_tx,
                mention_push: crate::push::gateway::start(
                    account.push_relay(),
                    params.identity.clone(),
                    gateway.clone(),
                ),
                attention: effects::Attention::new(state.peek().attending()),
                reporter: crate::route_reporting::Reporter::default(),
                known: crate::known_servers::load(),
                sent_presence: None,
                sent_name: None,
                profile_sent_at: state.peek().profile_synced_at,
                memos: Memos::default(),
            };
            service_task::spawn(watcher.run(state.changes(), account.settings().changes()));
            service_task::spawn(effects::expire_typing(state));
            (gateway, shutdown)
        });
        Self {
            params,
            state,
            gateway,
            shutdown,
            requests,
            owner,
        }
    }

    pub(crate) fn params(&self) -> &SessionParams {
        &self.params
    }

    pub(crate) fn gateway(&self) -> &GatewayTx {
        &self.gateway
    }

    /// What the session asks of its owner; taken once.
    pub(crate) fn take_requests(&mut self) -> mpsc::UnboundedReceiver<Request> {
        std::mem::replace(&mut self.requests, mpsc::unbounded_channel().1)
    }

    pub(crate) fn running_tasks(&self) -> usize {
        service_task::running_owned(self.owner)
    }

    /// The non-media half of `Leaving` (trap 17), then what `on_disconnect` does
    /// to the account, then the session's tasks end as its view would unmount.
    pub(crate) async fn leave(self, then: Then) -> Left {
        self.gateway.send(ClientMessage::LeaveVoice);
        if tokio::time::timeout(effects::LEAVE_TIMEOUT, self.shutdown.close())
            .await
            .is_err()
        {
            tracing::warn!("gateway teardown timed out; leaving anyway");
        }
        let back = match then {
            Then::Home { fallback, reason } => {
                let back = effects::session_ended(self.state, fallback.map(|b| *b), &reason);
                if back.is_none() {
                    let _ = crate::session::set_live(false);
                }
                back
            }
            Then::Switch => None,
        };
        service_task::cancel_owned(self.owner);
        let owner = self.owner;
        let gone = async {
            while service_task::running_owned(owner) > 0 {
                tokio::task::yield_now().await;
            }
        };
        let _ = tokio::time::timeout(STOP_PATIENCE, gone).await;
        Left {
            back,
            tasks: service_task::running_owned(owner),
        }
    }
}

#[derive(Default)]
struct Memos {
    routes: Memo<Option<crate::route_reporting::Snapshot>>,
    seen: Memo<Option<Vec<crate::known_servers::KnownGuild>>>,
    named: Memo<Option<String>>,
    origin: Memo<Option<String>>,
    mention_push: Memo<Option<crate::push::gateway::Live>>,
    attention: Memo<effects::AttentionInputs>,
    mention: Memo<Option<effects::MentionInputs>>,
    profile: Memo<i64>,
}

/// The effects `WorkspaceView` mounts that are logic, in its order, one pass per wake.
struct Effects {
    params: SessionParams,
    state: Store<AppState>,
    settings: Store<ClientSettings>,
    gateway: GatewayTx,
    nostr: NostrTx,
    requests: mpsc::UnboundedSender<Request>,
    mention_push: watch::Sender<Option<crate::push::gateway::Live>>,
    attention: effects::Attention,
    reporter: crate::route_reporting::Reporter,
    known: Vec<KnownServer>,
    sent_presence: Option<bool>,
    sent_name: Option<String>,
    profile_sent_at: i64,
    memos: Memos,
}

impl Effects {
    async fn run(mut self, mut state: watch::Receiver<u64>, mut settings: watch::Receiver<u64>) {
        loop {
            self.pass();
            let woke = tokio::select! {
                changed = state.changed() => changed,
                changed = settings.changed() => changed,
            };
            if woke.is_err() {
                break;
            }
            state.borrow_and_update();
            settings.borrow_and_update();
        }
    }

    fn pass(&mut self) {
        let (state, settings) = (self.state, self.settings);
        let memos = &mut self.memos;
        // Each value is read in its own statement: a held read across a write panics.
        let visible = settings.read().show_mobile_presence;
        if let Some(sent) =
            effects::sync_mobile_presence(state, visible, self.sent_presence, &self.gateway)
        {
            self.sent_presence = sent;
        }
        if let Some(sent) = effects::sync_username(
            state,
            &self.params.identity.display_name,
            self.sent_name.as_deref(),
            &self.gateway,
        ) {
            self.sent_name = sent;
        }
        let routes = crate::route_reporting::Snapshot::from_state(&state.read());
        if let Some(routes) = memos.routes.changed(routes)
            && let Some(report) = self.reporter.update(routes)
        {
            self.gateway.send(report);
        }
        let seen = effects::seen_guilds(&state.read());
        let named = state.read().server_info.name.clone();
        let origin = state.read().server_origin.clone();
        let fresh = [
            memos.seen.changed(seen.clone()).is_some(),
            memos.named.changed(named.clone()).is_some(),
            memos.origin.changed(origin.clone()).is_some(),
        ];
        if fresh.contains(&true)
            && let Some(guilds) = seen
        {
            effects::remember_live_server(
                &mut self.known,
                &self.params.mode,
                guilds,
                named,
                origin,
            );
        }
        let live = crate::push::gateway::live(&state.read());
        if let Some(live) = memos.mention_push.changed(live) {
            crate::push::replace(&self.mention_push, live);
        }
        let inputs = effects::attention_inputs(&state.read());
        if let Some(inputs) = memos.attention.changed(inputs) {
            self.attention.update(inputs, &self.gateway);
        }
        crate::features::pending_notice::send_due(state, Some(&self.nostr));
        let mention = effects::mention_inputs(&state.read());
        if let Some(Some(inputs)) = memos.mention.changed(mention) {
            match effects::route_mention(
                state,
                inputs,
                &self.params.identity.pubkey,
                false,
                &self.known,
            ) {
                effects::MentionStep::Open { guild, channel } => {
                    let target = crate::channel_selection::mention_target(
                        &mut self.state.write(),
                        guild,
                        channel,
                    );
                    if let Some(channel) = target {
                        crate::channel_selection::open_text_channel(
                            &mut self.state,
                            &self.gateway,
                            channel,
                        );
                    }
                }
                effects::MentionStep::Switch { server, guild } => {
                    let _ = self.requests.send(Request::Switch {
                        server,
                        guild: Some(guild),
                    });
                }
                effects::MentionStep::Nothing => {}
            }
        }
        let at = state.read().profile_synced_at;
        if memos.profile.changed(at).is_some() && at != self.profile_sent_at {
            self.profile_sent_at = at;
            effects::send_synced_profile(state, &self.params.identity.pubkey, &self.gateway);
        }
    }
}
