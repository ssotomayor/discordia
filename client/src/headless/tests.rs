use std::time::Duration;

use super::account::{Account, Config};
use crate::i18n::Language;
use crate::identity::Identity;
use crate::nostr::delivery::Delivery;
use crate::nostr::service::{NostrCmd, conversation_id};
use crate::settings::ClientSettings;
use crate::state::AppState;
use crate::store::Store;

const PATIENCE: Duration = Duration::from_secs(30);

/// Just enough of NIP-01 for the client: stores every event, answers `OK`, replays
/// a `REQ` then `EOSE`, and forwards new events to every matching subscription.
/// It refuses inbox lists: `Routes` keeps only `wss://` ones, so a loopback list would
/// route a DM nowhere, where none sends it to the sender's own relays.
mod relay {
    use std::collections::HashMap;
    use std::sync::{Arc, Mutex};

    use futures_util::{SinkExt, StreamExt};
    use serde_json::{Value, json};
    use tokio::sync::broadcast;
    use tokio_tungstenite::tungstenite::Message;

    type Events = Arc<Mutex<Vec<Value>>>;

    pub(super) async fn start() -> String {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let url = format!("ws://{}", listener.local_addr().unwrap());
        let events = Events::default();
        let (fresh, _) = broadcast::channel(1024);
        tokio::spawn(async move {
            while let Ok((tcp, _)) = listener.accept().await {
                tokio::spawn(connection(tcp, events.clone(), fresh.clone()));
            }
        });
        url
    }

    fn tagged(event: &Value, name: &str, wanted: &Value) -> bool {
        let wanted = wanted.as_array().cloned().unwrap_or_default();
        event["tags"]
            .as_array()
            .into_iter()
            .flatten()
            .any(|tag| tag[0].as_str() == Some(name) && wanted.iter().any(|value| *value == tag[1]))
    }

    fn matches(filter: &Value, event: &Value) -> bool {
        let listed = |key: &str, value: &Value| {
            filter
                .get(key)
                .is_none_or(|list| list.as_array().is_some_and(|list| list.contains(value)))
        };
        let at = event["created_at"].as_i64().unwrap_or_default();
        listed("ids", &event["id"])
            && listed("kinds", &event["kind"])
            && listed("authors", &event["pubkey"])
            && filter.get("#p").is_none_or(|p| tagged(event, "p", p))
            && filter.get("#d").is_none_or(|d| tagged(event, "d", d))
            && filter["since"].as_i64().is_none_or(|since| at >= since)
            && filter["until"].as_i64().is_none_or(|until| at <= until)
    }

    fn stored(events: &Events, filters: &[Value]) -> Vec<Value> {
        let held = events.lock().unwrap();
        let mut out: Vec<Value> = Vec::new();
        for filter in filters {
            let mut found: Vec<&Value> = held.iter().filter(|e| matches(filter, e)).collect();
            found.sort_by_key(|e| std::cmp::Reverse(e["created_at"].as_i64()));
            let limit = filter["limit"].as_u64().map_or(usize::MAX, |n| n as usize);
            for event in found.into_iter().take(limit) {
                if !out.iter().any(|seen| seen["id"] == event["id"]) {
                    out.push(event.clone());
                }
            }
        }
        out
    }

    async fn connection(
        tcp: tokio::net::TcpStream,
        events: Events,
        fresh: broadcast::Sender<Value>,
    ) {
        let Ok(socket) = tokio_tungstenite::accept_async(tcp).await else {
            return;
        };
        let (mut out, mut inbound) = socket.split();
        let mut live = fresh.subscribe();
        let mut subscriptions: HashMap<String, Vec<Value>> = HashMap::new();
        loop {
            let mut frames = Vec::new();
            tokio::select! {
                frame = inbound.next() => {
                    let Some(Ok(frame)) = frame else { break };
                    let Message::Text(text) = frame else { continue };
                    let Ok(Value::Array(parts)) = serde_json::from_str::<Value>(&text) else {
                        continue;
                    };
                    let name = parts.get(1).and_then(Value::as_str).unwrap_or_default().to_string();
                    match parts.first().and_then(Value::as_str) {
                        Some("EVENT") if parts[1]["kind"] == crate::nostr::nip17::KIND_DM_RELAYS => {
                            frames.push(json!(["OK", parts[1]["id"], false, "blocked: no inbox lists"]));
                        }
                        Some("EVENT") => {
                            let event = parts[1].clone();
                            frames.push(json!(["OK", event["id"], true, ""]));
                            events.lock().unwrap().push(event.clone());
                            let _ = fresh.send(event);
                        }
                        Some("REQ") => {
                            let filters = parts[2..].to_vec();
                            for event in stored(&events, &filters) {
                                frames.push(json!(["EVENT", name, event]));
                            }
                            frames.push(json!(["EOSE", name]));
                            subscriptions.insert(name, filters);
                        }
                        Some("CLOSE") => {
                            subscriptions.remove(&name);
                        }
                        _ => {}
                    }
                }
                event = live.recv() => {
                    let Ok(event) = event else { continue };
                    for (name, filters) in &subscriptions {
                        if filters.iter().any(|filter| matches(filter, &event)) {
                            frames.push(json!(["EVENT", name, event]));
                        }
                    }
                }
            }
            for frame in frames {
                if out.send(Message::Text(frame.to_string())).await.is_err() {
                    return;
                }
            }
        }
    }
}

fn config(relay: &str) -> Config {
    Config {
        settings: ClientSettings {
            dm_relays: vec![relay.to_string()],
            language: Language::English,
            ..Default::default()
        },
        push_relay: None,
    }
}

fn runtime() -> tokio::runtime::Runtime {
    tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap()
}

/// Wakes on every write to the store, so a test waits on the state itself, not a clock.
async fn until<T>(
    state: Store<AppState>,
    what: &str,
    mut found: impl FnMut(&AppState) -> Option<T>,
    show: impl Fn(&AppState) -> String,
) -> T {
    let mut changes = state.changes();
    let wait = async {
        loop {
            if let Some(value) = found(&state.read()) {
                return value;
            }
            changes
                .changed()
                .await
                .expect("the store's change counter outlives the account");
        }
    };
    match tokio::time::timeout(PATIENCE, wait).await {
        Ok(value) => value,
        Err(_) => panic!("timed out waiting for {what}: {}", show(&state.read())),
    }
}

fn conversation(s: &AppState, peer: &str) -> String {
    let held = s.messages.get(&conversation_id(peer));
    format!(
        "dms {}, held in conversation {:?}, delivery {:?}, toast {:?}",
        s.dms.len(),
        held.map(|m| m
            .iter()
            .map(|m| (m.author.pubkey.clone(), m.content.clone()))
            .collect::<Vec<_>>()),
        s.dm_delivery,
        s.error_toast,
    )
}

fn delivery_of(s: &AppState, peer: &str, text: &str) -> Option<Option<Delivery>> {
    let message = s
        .messages
        .get(&conversation_id(peer))?
        .iter()
        .find(|m| m.content == text)?;
    Some(s.dm_delivery.get(&message.id).copied())
}

#[test]
fn two_headless_accounts_exchange_a_dm_through_a_relay() {
    tokio::task::LocalSet::new().block_on(&runtime(), async {
        crate::identity::test_config_dir();
        let url = relay::start().await;
        let ana = Identity::create("Ana").unwrap();
        let ben = Identity::create("Ben").unwrap();
        let sender = Account::start(ana.clone(), config(&url));
        let recipient = Account::start(ben.clone(), config(&url));

        let text = format!("hello without Dioxus {}", uuid::Uuid::new_v4());
        sender.nostr().send(NostrCmd::Send {
            peer: ben.pubkey.clone(),
            text: text.clone(),
            reply_to: None,
            emoji: Vec::new(),
            replaces: None,
        });

        let seen = std::cell::RefCell::new(Vec::new());
        until(
            sender.state(),
            "the relay to accept the message",
            |s| {
                let mark = delivery_of(s, &ben.pubkey, &text).flatten();
                let mut marks = seen.borrow_mut();
                if marks.last() != Some(&mark) {
                    marks.push(mark);
                }
                (mark == Some(Delivery::Accepted)).then_some(())
            },
            |s| {
                format!(
                    "{} marks seen {:?}",
                    conversation(s, &ben.pubkey),
                    seen.borrow()
                )
            },
        )
        .await;
        let marks = seen.into_inner();
        let accepted = marks
            .iter()
            .position(|mark| *mark == Some(Delivery::Accepted))
            .unwrap();
        assert!(
            marks[..accepted].contains(&Some(Delivery::Pending)),
            "the row never showed the clock before the check: {marks:?}"
        );

        let author = until(
            recipient.state(),
            "the message at the recipient",
            |s| {
                s.messages
                    .get(&conversation_id(&ana.pubkey))?
                    .iter()
                    .find(|m| m.content == text)
                    .map(|m| m.author.pubkey.clone())
            },
            |s| conversation(s, &ana.pubkey),
        )
        .await;
        assert_eq!(author, ana.pubkey);

        assert_eq!(sender.stop().await, 0);
        assert_eq!(recipient.stop().await, 0);
    });
}

#[test]
fn reading_a_dm_reaches_settings_json_through_the_account_effects() {
    tokio::task::LocalSet::new().block_on(&runtime(), async {
        let dir = crate::identity::test_config_dir();
        let url = relay::start().await;
        let account = Account::start(Identity::create("Reader").unwrap(), config(&url));
        let peer = "ab".repeat(32);
        let channel = conversation_id(&peer);
        let sent_at = chrono::Utc::now().timestamp() - 60;
        let message: crate::protocol::Message = serde_json::from_value(serde_json::json!({
            "id": uuid::Uuid::new_v4(),
            "channel_id": channel,
            "author": {"pubkey": peer, "username": "peer"},
            "content": "unread",
            "created_at": chrono::DateTime::from_timestamp(sent_at, 0).unwrap(),
        }))
        .unwrap();
        let mut state = account.state();
        {
            let mut s = state.write();
            s.dms.push(crate::state::DmInfo {
                channel_id: channel,
                other_pubkey: peer.clone(),
            });
            s.messages.insert(channel, vec![message]);
        }
        state.write().mark_dm_read(channel);

        let settings = account.settings();
        let mut changes = settings.changes();
        let saved = async {
            loop {
                if settings
                    .read()
                    .dm_read_at
                    .iter()
                    .any(|(p, at)| *p == peer && *at == sent_at)
                {
                    break;
                }
                changes.changed().await.unwrap();
            }
        };
        tokio::time::timeout(PATIENCE, saved)
            .await
            .unwrap_or_else(|_| {
                panic!(
                    "the read mark never reached the settings: {:?}",
                    settings.read().dm_read_at
                )
            });
        let file = std::fs::read_to_string(dir.join("settings.json")).expect("settings.json");
        let on_disk = crate::settings::parse(&file).expect("settings.json parses");
        assert!(
            on_disk
                .dm_read_at
                .iter()
                .any(|(p, at)| *p == peer && *at == sent_at),
            "settings.json holds {:?}",
            on_disk.dm_read_at
        );
        assert_eq!(account.stop().await, 0);
    });
}

#[test]
fn stopping_an_account_ends_every_task_it_started() {
    tokio::task::LocalSet::new().block_on(&runtime(), async {
        crate::identity::test_config_dir();
        let url = relay::start().await;
        let account = Account::start(Identity::create("Leaver").unwrap(), config(&url));
        let nostr = account.nostr().clone();
        tokio::time::sleep(Duration::from_millis(200)).await;
        assert!(
            account.running_tasks() >= 3,
            "the Nostr service, the call actor and the effects should be running: {}",
            account.running_tasks()
        );
        assert!(nostr.try_send(NostrCmd::ReadMarksChanged { flush: false }));

        let before = crate::service_task::running();
        let owned = account.running_tasks();
        assert_eq!(account.stop().await, 0, "tasks outlived the account");
        assert_eq!(crate::service_task::running(), before - owned);
        assert!(
            !nostr.try_send(NostrCmd::ReadMarksChanged { flush: false }),
            "the Nostr service still takes commands after stop"
        );
    });
}

#[test]
fn a_session_reaches_ready_is_remembered_and_leaves_no_task_behind() {
    use super::session::{Session, Then};
    use crate::state::{ServerSession, SessionMode};
    tokio::task::LocalSet::new().block_on(&runtime(), async {
        crate::identity::test_config_dir();
        let url = relay::start().await;
        let (server_url, _server) = crate::headless_tests::start_server().await;
        let account = Account::start(Identity::create("Visitor").unwrap(), config(&url));
        let mode = SessionMode::Remote {
            server_url: server_url.clone(),
        };
        let session = Session::start(&account, mode.clone());
        assert_eq!(
            crate::session::load().unwrap().map(|s| (s.mode, s.live)),
            Some((mode.clone(), true))
        );
        let guild = until(
            account.state(),
            "Ready",
            |s| {
                (s.server_session() == ServerSession::Live)
                    .then(|| s.guilds.first().map(|g| g.id))
                    .flatten()
            },
            |s| format!("status {:?}, toast {:?}", s.status, s.error_toast),
        )
        .await;
        let known = crate::known_servers::server_key(&mode);
        let mut changes = account.state().changes();
        let saved = async {
            loop {
                if crate::known_servers::load()
                    .iter()
                    .any(|k| k.key() == known && k.guilds.iter().any(|g| g.id == guild))
                {
                    break;
                }
                changes.changed().await.unwrap();
            }
        };
        tokio::time::timeout(PATIENCE, saved)
            .await
            .expect("the server was never saved with its guilds");
        assert!(session.running_tasks() >= 2);

        let left = session
            .leave(Then::Home {
                fallback: None,
                reason: String::new(),
            })
            .await;
        assert_eq!(left.tasks, 0, "tasks outlived the session");
        assert!(left.back.is_none());
        assert_eq!(
            account.state().read().server_session(),
            ServerSession::Absent
        );
        assert!(account.state().read().guilds.is_empty());
        assert_eq!(crate::session::load().unwrap().map(|s| s.live), Some(false));
        assert_eq!(account.stop().await, 0);
    });
}
