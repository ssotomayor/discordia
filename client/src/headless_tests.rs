use std::cell::RefCell;
use std::net::SocketAddr;
use std::rc::Rc;
use std::time::Duration;

use tokio::sync::watch;

use crate::identity::Identity;
use crate::net::{GatewayShutdown, spawn_gateway};
use crate::protocol::{ChannelKind, ClientMessage, Id};
use crate::state::{AppState, GatewayTx, ServerSession, SessionMode, SessionParams};
use crate::store::{Store, StoreOwner};

const PATIENCE: Duration = Duration::from_secs(20);

pub(crate) async fn start_server() -> (String, discordia_server::ServerHandle) {
    start_server_with(Default::default()).await
}

/// `operators` own the server's system guild.
pub(crate) async fn start_server_with(
    operators: std::collections::HashSet<String>,
) -> (String, discordia_server::ServerHandle) {
    let dir = std::env::temp_dir().join(format!("discordia-headless-{}", uuid::Uuid::new_v4()));
    let cfg = discordia_server::ServerConfig {
        livekit: discordia_server::livekit::LiveKitConfig::from_env(&dir),
        operators,
        identities: Default::default(),
        launch: Default::default(),
        data_dir: dir,
        admission: Default::default(),
    };
    let preferred: SocketAddr = "127.0.0.1:0".parse().unwrap();
    let handle = discordia_server::spawn(preferred, 100, cfg)
        .await
        .expect("spawn server");
    (format!("ws://{}", handle.addr), handle)
}

struct Session {
    state: Store<AppState>,
    _owner: StoreOwner,
    gateway: GatewayTx,
    shutdown: GatewayShutdown,
    ended: Rc<RefCell<Option<String>>>,
    changes: watch::Receiver<u64>,
}

fn connect(server_url: String) -> Session {
    crate::identity::test_config_dir();
    let identity = Identity::create("Headless").expect("identity");
    let (state, owner) = Store::new(AppState::empty());
    let changes = state.changes();
    let (voice_tx, _voice_rx) = tokio::sync::mpsc::unbounded_channel();
    let ended = Rc::new(RefCell::new(None));
    let report = ended.clone();
    let (gateway, shutdown) = spawn_gateway(
        SessionParams {
            mode: SessionMode::Remote { server_url },
            identity,
        },
        state,
        voice_tx,
        move |reason| *report.borrow_mut() = Some(reason),
    );
    Session {
        state,
        _owner: owner,
        gateway,
        shutdown,
        ended,
        changes,
    }
}

impl Session {
    /// Wakes on every write the gateway makes, so a test waits on the store itself, not a clock.
    async fn until<T>(&mut self, what: &str, mut found: impl FnMut(&AppState) -> Option<T>) -> T {
        let state = self.state;
        let wait = async {
            loop {
                if let Some(value) = found(&state.read()) {
                    return value;
                }
                self.changes
                    .changed()
                    .await
                    .expect("the store's change counter outlives the session");
            }
        };
        match tokio::time::timeout(PATIENCE, wait).await {
            Ok(value) => value,
            Err(_) => {
                let s = state.read();
                panic!(
                    "timed out waiting for {what}: status {:?}, guilds {}, channels {}, toast {:?}, ended {:?}",
                    s.status,
                    s.guilds.len(),
                    s.channels.len(),
                    s.error_toast,
                    self.ended.borrow(),
                )
            }
        }
    }

    async fn ready_text_channel(&mut self) -> Id {
        self.until("Ready with a text channel", |s| {
            (s.server_session() == ServerSession::Live && !s.guilds.is_empty())
                .then(|| {
                    s.channels
                        .iter()
                        .find(|c| c.kind == ChannelKind::Text)
                        .map(|c| c.id)
                })
                .flatten()
        })
        .await
    }

    async fn close(self) {
        tokio::time::timeout(PATIENCE, self.shutdown.close())
            .await
            .expect("the gateway task did not end after shutdown");
        assert!(
            self.ended.borrow().is_some(),
            "the gateway task ended without reporting its end"
        );
        assert_eq!(self.state.read().server_session(), ServerSession::Absent);
    }
}

fn say(gateway: &GatewayTx, channel_id: Id, content: &str) {
    gateway.send(ClientMessage::SendMessage {
        image_name: None,
        channel_id,
        content: content.into(),
        image: None,
        image_preview: None,
        reply_to: None,
    });
}

fn holds(s: &AppState, channel: Id, content: &str) -> bool {
    s.messages
        .get(&channel)
        .is_some_and(|held| held.iter().any(|m| m.content == content))
}

#[test]
fn gateway_session_reaches_ready_and_round_trips_a_message() {
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap();
    tokio::task::LocalSet::new().block_on(&runtime, async {
        let (url, _server) = start_server().await;
        let mut session = connect(url);
        let channel = session.ready_text_channel().await;
        assert!(session.state.read().self_user.is_some());

        let content = format!("hello from no Dioxus {}", uuid::Uuid::new_v4());
        say(&session.gateway, channel, &content);
        session
            .until("our own message back from the server", |s| {
                holds(s, channel, &content).then_some(())
            })
            .await;
        session.close().await;
    });
}

#[test]
fn a_server_message_applied_by_the_gateway_bumps_the_change_counter() {
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap();
    tokio::task::LocalSet::new().block_on(&runtime, async {
        let (url, _server) = start_server().await;
        let mut session = connect(url);
        assert!(
            *session.changes.borrow() > 0,
            "publishing the dial is already a write"
        );
        let channel = session.ready_text_channel().await;

        let before = *session.changes.borrow_and_update();
        let content = format!("counted {}", uuid::Uuid::new_v4());
        say(&session.gateway, channel, &content);
        tokio::time::timeout(PATIENCE, session.changes.changed())
            .await
            .expect("no write reached the store after a message was sent")
            .unwrap();
        session
            .until("the message", |s| holds(s, channel, &content).then_some(()))
            .await;
        assert!(*session.changes.borrow() > before);
        session.close().await;
    });
}
