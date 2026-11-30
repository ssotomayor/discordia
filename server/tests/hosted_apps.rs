//! An app run on its developer's machine, installed by key on a server that
//! never heard of it (#557). The relay is in-process; the host never dials out.

use std::collections::HashMap;
use std::net::SocketAddr;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use discordia_bot::hosted::{Caps, Config, Event, Forgot, Hosted, Outcome, Refusal, Server};
use discordia_bot::{Bot, BotIdentity};
use discordia_server::livekit::LiveKitConfig;
use discordia_server::protocol::{
    APP_MANIFEST_KIND, ActivityManifest, AppInstallNotice, AppManifest, ChannelKind, ClientMessage,
    Id, ServerMessage,
};
use futures_util::{SinkExt, StreamExt};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use tokio::sync::broadcast;
use tokio_tungstenite::tungstenite::Message;

const PAGE: &[u8] = b"<!doctype html><title>Duel</title><p>duel";

fn temp(what: &str) -> PathBuf {
    use std::sync::atomic::{AtomicU32, Ordering};
    static N: AtomicU32 = AtomicU32::new(0);
    std::env::temp_dir().join(format!(
        "discordia-hosted-{what}-{}-{}",
        std::process::id(),
        N.fetch_add(1, Ordering::Relaxed)
    ))
}

async fn next_timeout(bot: &mut Bot) -> ServerMessage {
    tokio::time::timeout(Duration::from_secs(5), bot.next_event())
        .await
        .expect("timed out waiting for a gateway event")
        .expect("connection closed unexpectedly")
}

/// Stores every event and answers `REQ` with what matches, then what arrives.
struct Relay {
    url: String,
    stored: Arc<Mutex<Vec<Value>>>,
}

impl Relay {
    async fn start() -> Relay {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let url = format!("ws://{}", listener.local_addr().unwrap());
        let stored: Arc<Mutex<Vec<Value>>> = Arc::default();
        let (live, _) = broadcast::channel::<Value>(256);
        let store = stored.clone();
        tokio::spawn(async move {
            while let Ok((stream, _)) = listener.accept().await {
                let store = store.clone();
                let live = live.clone();
                tokio::spawn(async move {
                    let Ok(ws) = tokio_tungstenite::accept_async(stream).await else {
                        return;
                    };
                    serve_relay(ws, store, live).await;
                });
            }
        });
        Relay { url, stored }
    }

    fn manifest_of(&self, author: &str) -> Option<Value> {
        self.stored
            .lock()
            .unwrap()
            .iter()
            .find(|e| e["kind"] == APP_MANIFEST_KIND && e["pubkey"] == author)
            .cloned()
    }

    async fn publish(&self, event_json: &str) {
        let (mut ws, _) = tokio_tungstenite::connect_async(&self.url).await.unwrap();
        let event: Value = serde_json::from_str(event_json).unwrap();
        ws.send(Message::Text(json!(["EVENT", event]).to_string()))
            .await
            .unwrap();
        while let Some(Ok(m)) = ws.next().await {
            if let Message::Text(t) = m
                && serde_json::from_str::<Value>(&t).unwrap()[0] == "OK"
            {
                return;
            }
        }
    }
}

async fn serve_relay(
    ws: tokio_tungstenite::WebSocketStream<tokio::net::TcpStream>,
    stored: Arc<Mutex<Vec<Value>>>,
    live: broadcast::Sender<Value>,
) {
    let (mut tx, mut rx) = ws.split();
    let mut subs: HashMap<String, Vec<Value>> = HashMap::new();
    let mut fresh = live.subscribe();
    loop {
        tokio::select! {
            m = rx.next() => {
                let Some(Ok(Message::Text(t))) = m else { return };
                let Ok(frame) = serde_json::from_str::<Value>(&t) else { continue };
                match frame[0].as_str() {
                    Some("EVENT") => {
                        let ev = frame[1].clone();
                        stored.lock().unwrap().push(ev.clone());
                        let _ = live.send(ev.clone());
                        let _ = tx.send(Message::Text(json!(["OK", ev["id"], true, ""]).to_string())).await;
                    }
                    Some("REQ") => {
                        let id = frame[1].as_str().unwrap_or_default().to_string();
                        let filters: Vec<Value> = frame.as_array().unwrap()[2..].to_vec();
                        let held: Vec<Value> = stored.lock().unwrap().iter().filter(|e| matches(&filters, e)).cloned().collect();
                        for ev in held {
                            let _ = tx.send(Message::Text(json!(["EVENT", id, ev]).to_string())).await;
                        }
                        let _ = tx.send(Message::Text(json!(["EOSE", id]).to_string())).await;
                        subs.insert(id, filters);
                    }
                    Some("CLOSE") => {
                        subs.remove(frame[1].as_str().unwrap_or_default());
                    }
                    _ => {}
                }
            }
            ev = fresh.recv() => {
                let Ok(ev) = ev else { continue };
                for (id, filters) in &subs {
                    if matches(filters, &ev) {
                        let _ = tx.send(Message::Text(json!(["EVENT", id, ev]).to_string())).await;
                    }
                }
            }
        }
    }
}

fn matches(filters: &[Value], ev: &Value) -> bool {
    filters.iter().any(|f| {
        let has = |list: &Value, v: &Value| list.as_array().is_none_or(|l| l.contains(v));
        let tagged = |name: &str, list: &Value| {
            list.as_array().is_none_or(|l| {
                ev["tags"]
                    .as_array()
                    .is_some_and(|tags| tags.iter().any(|t| t[0] == name && l.contains(&t[1])))
            })
        };
        has(&f["kinds"], &ev["kind"])
            && has(&f["authors"], &ev["pubkey"])
            && tagged("p", &f["#p"])
            && tagged("d", &f["#d"])
            && f["since"]
                .as_i64()
                .is_none_or(|s| ev["created_at"].as_i64() >= Some(s))
    })
}

struct Host {
    url: String,
    handle: Option<discordia_server::ServerHandle>,
    owner: Bot,
    owner_id: BotIdentity,
    guild_id: Id,
    text: Id,
}

async fn host() -> Host {
    let dir = temp("server");
    let config = discordia_server::ServerConfig {
        livekit: LiveKitConfig::from_env(&dir),
        operators: Default::default(),
        identities: Default::default(),
        launch: Default::default(),
        data_dir: dir,
        admission: Default::default(),
    };
    let preferred: SocketAddr = "127.0.0.1:0".parse().unwrap();
    let handle = discordia_server::spawn(preferred, 100, config)
        .await
        .expect("spawn server");
    let url = format!("ws://{}", handle.addr);
    admin_on(url, Some(handle)).await
}

async fn admin_on(url: String, handle: Option<discordia_server::ServerHandle>) -> Host {
    let owner_id = BotIdentity::generate();
    let mut owner = Bot::connect_as_user(&url, &owner_id, "Admin")
        .await
        .unwrap();
    while !matches!(next_timeout(&mut owner).await, ServerMessage::Ready { .. }) {}
    owner
        .send(&ClientMessage::CreateGuild {
            name: "Elsewhere".into(),
            template: None,
        })
        .await
        .unwrap();
    let (guild_id, text) = loop {
        if let ServerMessage::GuildJoined {
            guild, channels, ..
        } = next_timeout(&mut owner).await
        {
            let text = channels
                .iter()
                .find(|c| c.kind == ChannelKind::Text)
                .unwrap()
                .id;
            break (guild.id, text);
        }
    };
    Host {
        url,
        handle,
        owner,
        owner_id,
        guild_id,
        text,
    }
}

impl Host {
    fn origin(&self) -> String {
        self.handle.as_ref().unwrap().addr.to_string()
    }

    fn abort(self) {
        if let Some(h) = self.handle {
            h.abort();
        }
    }

    /// As the admin's client does: install from the manifest the relays hold,
    /// and only once the host lists the install, tell the app where it is.
    async fn install(&mut self, relay: &Relay, app: &str) {
        let event = loop {
            if let Some(ev) = relay.manifest_of(app) {
                break ev;
            }
            tokio::time::sleep(Duration::from_millis(20)).await;
        };
        let manifest: AppManifest =
            serde_json::from_str(event["content"].as_str().unwrap()).unwrap();
        self.owner
            .send(&ClientMessage::InstallBot {
                guild_id: self.guild_id,
                bot_pubkey: app.to_string(),
                name: String::new(),
                permissions: manifest.permissions,
                intents: manifest.intents,
                manifest: Some(event.to_string()),
            })
            .await
            .unwrap();
        self.confirmed(app).await;
    }

    async fn confirmed(&mut self, app: &str) {
        loop {
            match next_timeout(&mut self.owner).await {
                ServerMessage::GuildIntegrations { bots, .. }
                    if bots.iter().any(|b| b.bot_pubkey == app) =>
                {
                    return;
                }
                ServerMessage::Error { message } => panic!("install refused: {message}"),
                _ => {}
            }
        }
    }

    async fn tell(&self, relay: &Relay, app: &str, server: &str) {
        tell(&self.owner_id, relay, app, server, self.guild_id).await;
    }

    async fn uninstall(&mut self, app: &str) {
        self.owner
            .send(&ClientMessage::UninstallBot {
                guild_id: self.guild_id,
                bot_pubkey: app.to_string(),
            })
            .await
            .unwrap();
    }
}

async fn tell(admin: &BotIdentity, relay: &Relay, app: &str, server: &str, guild_id: Id) {
    let gift = admin
        .sign_install_notice(
            app,
            &AppInstallNotice {
                server: server.to_string(),
                guild_id,
            },
        )
        .unwrap();
    relay.publish(&gift).await;
}

fn manifest() -> AppManifest {
    AppManifest {
        name: "Duel".into(),
        description: "A two-player duel".into(),
        icon: "⚔️".into(),
        version: 1,
        permissions: vec![],
        intents: vec![],
        commands: vec![],
        activity: Some(ActivityManifest {
            sha256: hex::encode(Sha256::digest(PAGE)),
            capabilities: vec![],
            max_players: 2,
            url: None,
        }),
        agent: None,
    }
}

fn config(relay: &Relay, state: &Path) -> Config {
    let mut c = Config::new("Duel", state);
    c.relays = vec![relay.url.clone()];
    c.allow_private = true;
    c.bundle = Some(PAGE.to_vec());
    c
}

async fn until<T>(app: &mut Hosted, mut want: impl FnMut(&Event) -> Option<T>) -> T {
    tokio::time::timeout(Duration::from_secs(20), async {
        loop {
            let ev = app.next().await.expect("the app stopped");
            if let Some(v) = want(&ev) {
                return v;
            }
        }
    })
    .await
    .expect("timed out waiting for the app")
}

async fn outcome(app: &mut Hosted, address: &str) -> Outcome {
    until(app, |e| match e {
        Event::Notice {
            address: a,
            outcome,
            ..
        } if a == address => Some(outcome.clone()),
        _ => None,
    })
    .await
}

async fn connected(app: &mut Hosted) -> Server {
    until(app, |e| match e {
        Event::Connected { server, .. } => Some(server.clone()),
        _ => None,
    })
    .await
}

async fn forgotten(app: &mut Hosted) -> (Server, Forgot) {
    until(app, |e| match e {
        Event::Forgotten { server, why } => Some((server.clone(), why.clone())),
        _ => None,
    })
    .await
}

fn saved_servers(state: &Path) -> Vec<String> {
    let Ok(bytes) = std::fs::read(state) else {
        return Vec::new();
    };
    let v: Value = serde_json::from_slice(&bytes).unwrap();
    v["servers"]
        .as_array()
        .unwrap()
        .iter()
        .map(|s| s["address"].as_str().unwrap().to_string())
        .collect()
}

#[tokio::test]
async fn an_app_on_no_server_is_installed_by_key_connects_by_itself_and_its_activity_plays() {
    let relay = Relay::start().await;
    let state = temp("state").join("app.json");
    let id = BotIdentity::generate();
    let key = id.pubkey().to_string();
    let mut app = Hosted::start(id, manifest(), config(&relay, &state))
        .await
        .unwrap();

    let mut h = host().await;
    h.install(&relay, &key).await;
    let published = relay.manifest_of(&key).unwrap();
    let ev: discordia_nostr::event::Event = serde_json::from_value(published).unwrap();
    assert_eq!(
        discordia_nostr::app_notice::relays_of(&ev),
        std::slice::from_ref(&relay.url)
    );

    let began = std::time::Instant::now();
    h.tell(&relay, &key, &h.url).await;
    assert_eq!(outcome(&mut app, &h.url).await, Outcome::Dialing);
    let server = connected(&mut app).await;
    assert!(
        began.elapsed() < Duration::from_secs(5),
        "took {:?}",
        began.elapsed()
    );
    assert_eq!(server.origin(), h.origin());
    assert_eq!(saved_servers(&state), [h.url.clone()]);

    // The host asked for the bundle on Ready, and the app answered it.
    let activity = loop {
        h.owner
            .send(&ClientMessage::FetchGuildActivities {
                guild_id: h.guild_id,
            })
            .await
            .unwrap();
        let listed = loop {
            if let ServerMessage::GuildActivities { activities, .. } =
                next_timeout(&mut h.owner).await
            {
                break activities;
            }
        };
        if let Some(a) = listed.into_iter().find(|a| a.bot_pubkey == key) {
            break a;
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    };
    assert_eq!(activity.sha256, hex::encode(Sha256::digest(PAGE)));

    h.owner
        .send(&ClientMessage::ActivityStart {
            channel_id: h.text,
            app: key.clone(),
        })
        .await
        .unwrap();
    let instance = loop {
        match next_timeout(&mut h.owner).await {
            ServerMessage::ActivityStarted { instance } => break instance,
            ServerMessage::Error { message } => panic!("{message}"),
            _ => {}
        }
    };
    let heard = until(&mut app, |e| match e {
        Event::Message { message, .. } => match message.as_ref() {
            ServerMessage::ActivityInstances { instances, .. } => {
                instances.iter().find(|i| i.id == instance.id).map(|i| i.id)
            }
            _ => None,
        },
        _ => None,
    })
    .await;
    app.link()
        .activity_send(&server, heard, None, "{\"turn\":1}")
        .unwrap();
    loop {
        if let ServerMessage::ActivityEvent { from, data, .. } = next_timeout(&mut h.owner).await {
            assert_eq!(
                (from.as_str(), data.as_str()),
                (key.as_str(), "{\"turn\":1}")
            );
            break;
        }
    }
    h.abort();
}

#[tokio::test]
async fn a_notice_for_a_server_without_an_install_is_dropped_and_its_replay_waits_out_the_refusal()
{
    let relay = Relay::start().await;
    let state = temp("state").join("app.json");
    let id = BotIdentity::generate();
    let key = id.pubkey().to_string();
    let mut cfg = config(&relay, &state);
    cfg.refusal = Duration::from_secs(3);
    let mut app = Hosted::start(id, manifest(), cfg).await.unwrap();
    let mut h = host().await;

    let liar = BotIdentity::generate();
    tell(&liar, &relay, &key, &h.url, h.guild_id).await;
    assert_eq!(outcome(&mut app, &h.url).await, Outcome::Dialing);
    assert_eq!(forgotten(&mut app).await.1, Forgot::NoInstall);
    assert!(saved_servers(&state).is_empty());

    // Another notice, not a replay: the same words in the same second are one rumor.
    tell(&liar, &relay, &key, &h.url, Id::new_v4()).await;
    assert_eq!(outcome(&mut app, &h.url).await, Outcome::Deferred);
    assert!(
        app.link().servers().is_empty(),
        "a refused host is not redialed at once"
    );

    // The real admin installs meanwhile: the deferred notice is dialed when the window ends.
    h.install(&relay, &key).await;
    h.tell(&relay, &key, &h.url).await;
    assert_eq!(outcome(&mut app, &h.url).await, Outcome::Deferred);
    let server = connected(&mut app).await;
    assert_eq!(server.origin(), h.origin());
    h.abort();
}

#[tokio::test]
async fn an_uninstall_makes_the_app_leave_and_a_restart_redials_only_what_is_left() {
    let relay = Relay::start().await;
    let state = temp("state").join("app.json");
    let secret = BotIdentity::generate().secret_base58();
    let id = || BotIdentity::from_base58_secret(&secret).unwrap();
    let key = id().pubkey().to_string();
    let mut h = host().await;
    let mut app = Hosted::start(id(), manifest(), config(&relay, &state))
        .await
        .unwrap();
    h.install(&relay, &key).await;
    h.tell(&relay, &key, &h.url).await;
    connected(&mut app).await;

    // From the state file alone, with no notice.
    drop(app);
    let mut app = Hosted::start(id(), manifest(), config(&relay, &state))
        .await
        .unwrap();
    let server = connected(&mut app).await;
    assert_eq!(app.link().servers(), std::slice::from_ref(&server));

    h.uninstall(&key).await;
    assert_eq!(forgotten(&mut app).await, (server, Forgot::Uninstalled));
    assert!(app.link().servers().is_empty());
    assert!(saved_servers(&state).is_empty());
    drop(app);
    let mut app = Hosted::start(id(), manifest(), config(&relay, &state))
        .await
        .unwrap();
    let quiet = tokio::time::timeout(Duration::from_secs(2), connected(&mut app)).await;
    assert!(quiet.is_err(), "nothing is left to redial");
    h.abort();
}

#[tokio::test]
async fn the_caps_hold() {
    let relay = Relay::start().await;
    let state = temp("state").join("app.json");
    let id = BotIdentity::generate();
    let key = id.pubkey().to_string();
    let mut cfg = config(&relay, &state);
    cfg.caps = Caps {
        per_sender: 1,
        pending: 1,
        servers: 2,
    };
    let mut app = Hosted::start(id, manifest(), cfg).await.unwrap();
    let (mut a, mut b, mut c) = (host().await, host().await, host().await);
    for h in [&mut a, &mut b, &mut c] {
        h.install(&relay, &key).await;
    }

    a.tell(&relay, &key, &a.url).await;
    assert_eq!(outcome(&mut app, &a.url).await, Outcome::Dialing);
    connected(&mut app).await;
    // One admin, a second server.
    tell(&a.owner_id, &relay, &key, &b.url, b.guild_id).await;
    assert_eq!(
        outcome(&mut app, &b.url).await,
        Outcome::Refused(Refusal::PerSender)
    );

    b.tell(&relay, &key, &b.url).await;
    assert_eq!(outcome(&mut app, &b.url).await, Outcome::Dialing);
    connected(&mut app).await;
    c.tell(&relay, &key, &c.url).await;
    assert_eq!(
        outcome(&mut app, &c.url).await,
        Outcome::Refused(Refusal::Servers)
    );

    // Hosts that accept a socket and never answer hold their dials open.
    let mut cfg = config(&relay, &temp("state").join("app.json"));
    cfg.caps.pending = 1;
    let id = BotIdentity::generate();
    let key = id.pubkey().to_string();
    let mut app = Hosted::start(id, manifest(), cfg).await.unwrap();
    let mut silent = Vec::new();
    for _ in 0..2 {
        let l = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        silent.push(format!("ws://{}", l.local_addr().unwrap()));
        tokio::spawn(async move {
            let mut held = Vec::new();
            while let Ok((s, _)) = l.accept().await {
                held.push(s);
            }
        });
    }
    let (s1, s2) = (BotIdentity::generate(), BotIdentity::generate());
    tell(&s1, &relay, &key, &silent[0], a.guild_id).await;
    assert_eq!(outcome(&mut app, &silent[0]).await, Outcome::Dialing);
    tell(&s2, &relay, &key, &silent[1], a.guild_id).await;
    assert_eq!(
        outcome(&mut app, &silent[1]).await,
        Outcome::Refused(Refusal::Pending)
    );
    for h in [a, b, c] {
        h.abort();
    }
}

#[tokio::test]
async fn a_private_address_is_refused_unless_the_operator_opts_in() {
    let relay = Relay::start().await;
    let state = temp("state").join("app.json");
    let id = BotIdentity::generate();
    let key = id.pubkey().to_string();
    let mut cfg = config(&relay, &state);
    cfg.allow_private = false;
    let mut app = Hosted::start(id, manifest(), cfg).await.unwrap();
    let mut h = host().await;
    h.install(&relay, &key).await;

    let quic = format!(
        "quic://{}@192.168.1.20:4433;127.0.0.1:4433",
        iroh::SecretKey::generate().public()
    );
    for address in [
        h.url.clone(),
        "wss://10.0.0.7".into(),
        "wss://localhost:8443".into(),
        quic,
    ] {
        h.tell(&relay, &key, &address).await;
        assert!(
            matches!(
                outcome(&mut app, &address).await,
                Outcome::Refused(Refusal::Address(_))
            ),
            "{address} must be refused"
        );
    }
    assert!(app.link().servers().is_empty());
    h.abort();
}

#[tokio::test]
async fn an_app_reaches_a_host_by_its_quic_share_string() {
    use discordia_server::protocol;
    use discordia_server::quic::{self, Coordination};
    let endpoint = quic::bind_quic(None, &Coordination::None, quic::RANDOM_PORT)
        .await
        .expect("bind quic");
    let dir = temp("quic");
    let mut cfg = discordia_server::ServerConfig {
        livekit: LiveKitConfig::from_env(&dir),
        operators: Default::default(),
        identities: Default::default(),
        launch: Default::default(),
        data_dir: dir,
        admission: Default::default(),
    };
    cfg.identities
        .insert(protocol::quic_origin(&endpoint.id().to_string()));
    let addrs: Vec<String> = quic::dialable_addrs(&endpoint.bound_sockets())
        .iter()
        .map(ToString::to_string)
        .filter(|a| !a.starts_with('['))
        .collect();
    let (router, _monitor) = discordia_server::build_gateway(cfg).await.expect("router");
    let quic_handle =
        quic::serve_on_with(endpoint, router, Coordination::None).expect("serve quic");
    let share = protocol::format_quic_share(&quic_handle.endpoint_id.to_string(), &addrs);

    let relay = Relay::start().await;
    let id = BotIdentity::generate();
    let key = id.pubkey().to_string();
    let mut app = Hosted::start(
        id,
        manifest(),
        config(&relay, &temp("state").join("app.json")),
    )
    .await
    .unwrap();
    let mut h = admin_on(share.clone(), None).await;
    h.install(&relay, &key).await;
    h.tell(&relay, &key, &share).await;
    assert_eq!(outcome(&mut app, &share).await, Outcome::Dialing);
    let server = connected(&mut app).await;
    assert_eq!(
        server.origin(),
        protocol::quic_origin(&quic_handle.endpoint_id.to_string())
    );
}
