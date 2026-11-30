//! One app process serving every host that installed it (#557).
//!
//! An admin's client gift-wraps where it installed the app to the app's key;
//! `Hosted` reads those notices on the app's relays, dials, and keeps a host
//! only while the host's Ready shows an install of its key.

mod address;
mod dial;
mod store;

pub use address::{Target, Vetted, is_public, vet};

use std::collections::{HashMap, HashSet, VecDeque};
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use discordia_nostr::app_notice::{self, Opened};
use discordia_nostr::event::Event as NostrEvent;
use discordia_nostr::nip59;
use discordia_nostr::relay::{DEFAULT_RELAYS, Filter, RelayEvent, RelayPool};
use futures_util::{SinkExt, StreamExt};
use secp256k1::SecretKey;
use sha2::{Digest, Sha256};
use tokio::sync::{mpsc, oneshot};
use tokio::time::Instant;
use tokio_tungstenite::tungstenite::Message as WsMessage;

use crate::protocol::{AppManifest, ClientMessage, Id, ServerMessage};
use crate::{BotError, BotIdentity, FrameSink, FrameStream};

const SUB_NOTICES: &str = "app-notices";
const DIAL_TIMEOUT: Duration = Duration::from_secs(30);
const READY_TIMEOUT: Duration = Duration::from_secs(20);
const RETRY_MIN: Duration = Duration::from_secs(2);
const RETRY_MAX: Duration = Duration::from_secs(300);
const SEEN_CAP: usize = 4096;
const OUTBOX: usize = 256;
const EVENTS: usize = 1024;

/// Defaults an app's operator may change. A sender key costs nothing, so
/// `pending` and `servers` are the real bound; `per_sender` quiets one noisy key.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Caps {
    pub per_sender: usize,
    /// Notices being dialed and not yet proven by a Ready, plus those deferred.
    pub pending: usize,
    pub servers: usize,
}

impl Default for Caps {
    fn default() -> Self {
        Self {
            per_sender: 8,
            pending: 8,
            servers: 64,
        }
    }
}

#[derive(Debug, Clone)]
pub struct Config {
    pub username: String,
    /// Where notices are read and the manifest is published. The defaults are
    /// the client's, so an admin finds the app without configuring anything.
    pub relays: Vec<String>,
    pub state_file: PathBuf,
    pub caps: Caps,
    /// How long a host that showed no install is not dialed again. A notice
    /// for it meanwhile waits for the end of the window instead of being dropped.
    pub refusal: Duration,
    /// A saved host that has not answered for this long is forgotten.
    pub forget_after: Duration,
    /// Dial private, loopback and link-local addresses, and IP literals. For a
    /// LAN or a test; `ws://` still reaches only loopback.
    pub allow_private: bool,
    /// The activity bundle offered when a host asks for its hash.
    pub bundle: Option<Vec<u8>>,
}

impl Config {
    pub fn new(username: impl Into<String>, state_file: impl Into<PathBuf>) -> Self {
        Self {
            username: username.into(),
            relays: DEFAULT_RELAYS.iter().map(|r| r.to_string()).collect(),
            state_file: state_file.into(),
            caps: Caps::default(),
            refusal: Duration::from_secs(10 * 60),
            forget_after: Duration::from_secs(7 * 24 * 60 * 60),
            allow_private: false,
            bundle: None,
        }
    }
}

/// A host, named by the origin its logins are signed for.
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Server(String);

impl Server {
    pub fn origin(&self) -> &str {
        &self.0
    }
}

impl std::fmt::Display for Server {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

#[derive(Debug)]
pub enum Event {
    /// Ready showed an install; the manifest is registered.
    Connected {
        server: Server,
        ready: Box<ServerMessage>,
    },
    Message {
        server: Server,
        message: Box<ServerMessage>,
    },
    /// The connection dropped; it is dialed again.
    Disconnected {
        server: Server,
        why: String,
    },
    Forgotten {
        server: Server,
        why: Forgot,
    },
    Notice {
        address: String,
        sender: String,
        outcome: Outcome,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Forgot {
    Uninstalled,
    /// Connected and found no install: the notice lied, or came after an uninstall.
    NoInstall,
    Unreachable(String),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Outcome {
    Dialing,
    /// Already served or being dialed.
    Known,
    /// It refused this app lately; dialed when the refusal ends.
    Deferred,
    Refused(Refusal),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Refusal {
    Address(String),
    PerSender,
    Pending,
    Servers,
}

/// Talks to the hosts from anywhere in the app.
#[derive(Clone)]
pub struct Link {
    cmd: mpsc::UnboundedSender<Cmd>,
    outboxes: Outboxes,
}

type Outboxes = Arc<Mutex<HashMap<Server, mpsc::Sender<ClientMessage>>>>;

impl Link {
    pub fn send(&self, server: &Server, msg: ClientMessage) -> Result<(), BotError> {
        let tx = self
            .outboxes
            .lock()
            .expect("outboxes")
            .get(server)
            .cloned()
            .ok_or_else(|| BotError::Ws(format!("not connected to {server}")))?;
        tx.try_send(msg)
            .map_err(|e| BotError::Ws(format!("{server}: {e}")))
    }

    pub fn activity_send(
        &self,
        server: &Server,
        instance_id: Id,
        to: Option<&str>,
        data: &str,
    ) -> Result<(), BotError> {
        self.send(
            server,
            ClientMessage::ActivitySend {
                instance_id,
                to: to.map(str::to_string),
                data: data.to_string(),
            },
        )
    }

    /// The hosts connected right now.
    pub fn servers(&self) -> Vec<Server> {
        let mut out: Vec<Server> = self
            .outboxes
            .lock()
            .expect("outboxes")
            .keys()
            .cloned()
            .collect();
        out.sort();
        out
    }

    /// Publishes a new version and registers it on every host.
    pub fn set_manifest(&self, manifest: AppManifest) {
        let _ = self.cmd.send(Cmd::SetManifest(manifest));
    }
}

pub struct Hosted {
    link: Link,
    events: mpsc::Receiver<Event>,
}

impl Hosted {
    /// Publishes the manifest, redials the hosts in the state file and starts
    /// listening for notices.
    pub async fn start(
        identity: BotIdentity,
        manifest: AppManifest,
        config: Config,
    ) -> Result<Hosted, BotError> {
        let saved = store::load(&config.state_file).map_err(BotError::Url)?;
        let (cmd_tx, cmd_rx) = mpsc::unbounded_channel();
        let (events_tx, events_rx) = mpsc::channel(EVENTS);
        let outboxes: Outboxes = Arc::default();
        let (pool, relay_events) = RelayPool::connect(config.relays.clone());
        let secret = identity.secret_key();
        let pubkey = identity.pubkey().to_string();
        let bundle = config
            .bundle
            .clone()
            .map(|b| (hex::encode(Sha256::digest(&b)), Arc::new(b)));
        let mut sup = Supervisor {
            manifest_event: identity.sign_manifest_with_relays(&manifest, &config.relays),
            identity: Arc::new(identity),
            secret,
            manifest,
            bundle,
            pool,
            entries: HashMap::new(),
            refusals: HashMap::new(),
            deferred: HashMap::new(),
            seen: Seen::default(),
            outboxes: outboxes.clone(),
            events: events_tx,
            ctl: mpsc::unbounded_channel(),
            dirty: false,
            config,
        };
        sup.restore(saved);
        sup.publish_manifest();
        sup.pool.subscribe_resuming(
            SUB_NOTICES,
            vec![Filter {
                kinds: Some(vec![nip59::KIND_GIFT_WRAP]),
                p: Some(vec![pubkey]),
                since: Some(now() - app_notice::MAX_AGE - nip59::MAX_BACKDATE - 3600),
                ..Default::default()
            }],
            nip59::MAX_BACKDATE + 3600,
        );
        tokio::spawn(sup.run(cmd_rx, relay_events));
        Ok(Hosted {
            link: Link {
                cmd: cmd_tx,
                outboxes,
            },
            events: events_rx,
        })
    }

    pub async fn next(&mut self) -> Option<Event> {
        self.events.recv().await
    }

    pub fn link(&self) -> Link {
        self.link.clone()
    }
}

enum Cmd {
    SetManifest(AppManifest),
}

enum Ctl {
    /// Acknowledged once recorded and announced, so no frame reaches the app
    /// before `Connected` and `Link::servers` already lists it.
    Up {
        server: Server,
        outbox: mpsc::Sender<ClientMessage>,
        ready: Box<ServerMessage>,
        ack: oneshot::Sender<()>,
    },
    Ended {
        server: Server,
        end: End,
    },
}

enum End {
    /// Never reached a Ready.
    Failed(String),
    NoInstall,
    Uninstalled,
    Dropped(String),
    Stopped,
}

#[derive(Debug)]
enum Phase {
    /// `backoff` is the wait before the next attempt should this one fail.
    Dialing {
        backoff: Duration,
    },
    Up,
    Waiting {
        at: Instant,
        backoff: Duration,
    },
}

struct Entry {
    address: String,
    target: Target,
    sender: String,
    guild_id: Id,
    added_at: i64,
    last_connected: Option<i64>,
    /// False until a Ready proved the notice: such an entry is never written down.
    saved: bool,
    phase: Phase,
    outbox: Option<mpsc::Sender<ClientMessage>>,
}

#[derive(Default)]
struct Seen {
    order: VecDeque<String>,
    set: HashSet<String>,
}

impl Seen {
    fn insert(&mut self, id: String) -> bool {
        if !self.set.insert(id.clone()) {
            return false;
        }
        self.order.push_back(id);
        while self.order.len() > SEEN_CAP {
            if let Some(old) = self.order.pop_front() {
                self.set.remove(&old);
            }
        }
        true
    }
}

struct Supervisor {
    identity: Arc<BotIdentity>,
    secret: SecretKey,
    config: Config,
    manifest: AppManifest,
    manifest_event: String,
    bundle: Option<(String, Arc<Vec<u8>>)>,
    pool: RelayPool,
    entries: HashMap<Server, Entry>,
    refusals: HashMap<Server, i64>,
    deferred: HashMap<Server, Opened>,
    seen: Seen,
    outboxes: Outboxes,
    events: mpsc::Sender<Event>,
    ctl: (mpsc::UnboundedSender<Ctl>, mpsc::UnboundedReceiver<Ctl>),
    dirty: bool,
}

impl Supervisor {
    fn restore(&mut self, saved: store::Saved) {
        let now = now();
        for s in saved.servers {
            // Vetted again: the operator may have withdrawn `allow_private`.
            let Ok(v) = vet(&s.address, self.config.allow_private) else {
                self.dirty = true;
                continue;
            };
            self.entries.insert(
                Server(v.origin),
                Entry {
                    address: s.address,
                    target: v.target,
                    sender: s.sender,
                    guild_id: s.guild_id,
                    added_at: s.added_at,
                    last_connected: s.last_connected,
                    saved: true,
                    phase: Phase::Waiting {
                        at: Instant::now(),
                        backoff: RETRY_MIN,
                    },
                    outbox: None,
                },
            );
        }
        self.refusals = saved
            .refusals
            .into_iter()
            .filter(|(_, until)| *until > now)
            .map(|(o, until)| (Server(o), until))
            .collect();
        for id in saved.seen {
            self.seen.insert(id);
        }
    }

    fn persist(&mut self) {
        self.dirty = false;
        let mut servers: Vec<store::SavedServer> = self
            .entries
            .values()
            .filter(|e| e.saved)
            .map(|e| store::SavedServer {
                address: e.address.clone(),
                sender: e.sender.clone(),
                guild_id: e.guild_id,
                added_at: e.added_at,
                last_connected: e.last_connected,
            })
            .collect();
        servers.sort_by(|a, b| a.address.cmp(&b.address));
        let saved = store::Saved {
            servers,
            refusals: self
                .refusals
                .iter()
                .map(|(s, until)| (s.0.clone(), *until))
                .collect(),
            seen: self.seen.order.iter().cloned().collect(),
        };
        if let Err(e) = store::save(&self.config.state_file, &saved) {
            eprintln!(
                "[hosted] could not save {}: {e}",
                self.config.state_file.display()
            );
        }
    }

    fn publish_manifest(&self) {
        match serde_json::from_str::<NostrEvent>(&self.manifest_event) {
            Ok(event) => self.pool.publish(event),
            Err(e) => eprintln!("[hosted] manifest event unreadable: {e}"),
        }
    }

    async fn run(
        mut self,
        mut cmd: mpsc::UnboundedReceiver<Cmd>,
        mut relay: mpsc::UnboundedReceiver<RelayEvent>,
    ) {
        let mut tick = tokio::time::interval(Duration::from_secs(1));
        tick.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
        // A pool with no relays closes its channel at once; the saved hosts still need serving.
        let mut listening = true;
        loop {
            tokio::select! {
                c = cmd.recv() => match c {
                    Some(Cmd::SetManifest(m)) => self.set_manifest(m),
                    None => break,
                },
                ev = relay.recv(), if listening => match ev {
                    Some(RelayEvent::Event { event, .. }) => self.on_gift(&event).await,
                    Some(RelayEvent::Published { relay, accepted: false, message, .. }) => {
                        eprintln!("[hosted] {relay} refused the manifest: {message}");
                    }
                    Some(_) => {}
                    None => listening = false,
                },
                Some(ctl) = self.ctl.1.recv() => self.on_ctl(ctl).await,
                _ = tick.tick() => {
                    if self.events.is_closed() {
                        break;
                    }
                    self.on_tick().await;
                }
            }
        }
        self.outboxes.lock().expect("outboxes").clear();
        if self.dirty {
            self.persist();
        }
    }

    fn set_manifest(&mut self, manifest: AppManifest) {
        if manifest == self.manifest {
            return;
        }
        let changed = manifest.version != self.manifest.version;
        self.manifest_event = self
            .identity
            .sign_manifest_with_relays(&manifest, &self.config.relays);
        self.manifest = manifest;
        if changed {
            self.publish_manifest();
        }
        for e in self.entries.values() {
            if let Some(outbox) = &e.outbox {
                let _ = outbox.try_send(ClientMessage::RegisterManifest {
                    event: self.manifest_event.clone(),
                });
            }
        }
    }

    async fn on_gift(&mut self, gift: &NostrEvent) {
        if gift.kind != nip59::KIND_GIFT_WRAP {
            return;
        }
        let Ok(opened) = app_notice::open(&self.secret, gift, now()) else {
            return;
        };
        if !self.seen.insert(opened.id.clone()) {
            return;
        }
        self.dirty = true;
        self.on_notice(opened).await;
    }

    async fn on_notice(&mut self, opened: Opened) {
        let address = opened.notice.server.clone();
        let sender = opened.sender.clone();
        let outcome = self.admit(opened);
        self.emit(Event::Notice {
            address,
            sender,
            outcome,
        })
        .await;
    }

    fn admit(&mut self, opened: Opened) -> Outcome {
        let v = match vet(&opened.notice.server, self.config.allow_private) {
            Ok(v) => v,
            Err(e) => return Outcome::Refused(Refusal::Address(e)),
        };
        let server = Server(v.origin);
        if let Some(e) = self.entries.get_mut(&server) {
            // Someone just installed it: a host waiting out a backoff is tried now.
            if let Phase::Waiting { at, .. } = &mut e.phase {
                *at = Instant::now();
            }
            return Outcome::Known;
        }
        if self
            .refusals
            .get(&server)
            .is_some_and(|until| *until > now())
        {
            if self.deferred.contains_key(&server) || self.pending() < self.config.caps.pending {
                self.deferred.insert(server, opened);
                return Outcome::Deferred;
            }
            return Outcome::Refused(Refusal::Pending);
        }
        if self.entries.len() >= self.config.caps.servers {
            return Outcome::Refused(Refusal::Servers);
        }
        let by_sender = self
            .entries
            .values()
            .filter(|e| e.sender == opened.sender)
            .count();
        if by_sender >= self.config.caps.per_sender {
            return Outcome::Refused(Refusal::PerSender);
        }
        if self.pending() >= self.config.caps.pending {
            return Outcome::Refused(Refusal::Pending);
        }
        self.entries.insert(
            server.clone(),
            Entry {
                address: opened.notice.server,
                target: v.target,
                sender: opened.sender,
                guild_id: opened.notice.guild_id,
                added_at: now(),
                last_connected: None,
                saved: false,
                phase: Phase::Dialing { backoff: RETRY_MIN },
                outbox: None,
            },
        );
        self.dial(&server, RETRY_MIN);
        Outcome::Dialing
    }

    fn pending(&self) -> usize {
        self.entries.values().filter(|e| !e.saved).count() + self.deferred.len()
    }

    fn dial(&mut self, server: &Server, backoff: Duration) {
        let Some(e) = self.entries.get_mut(server) else {
            return;
        };
        e.phase = Phase::Dialing { backoff };
        let (outbox, out_rx) = mpsc::channel(OUTBOX);
        e.outbox = Some(outbox.clone());
        let conn = Conn {
            server: server.clone(),
            target: e.target.clone(),
            identity: self.identity.clone(),
            username: self.config.username.clone(),
            allow_private: self.config.allow_private,
            manifest_event: self.manifest_event.clone(),
            bundle: self.bundle.clone(),
            events: self.events.clone(),
            ctl: self.ctl.0.clone(),
            outbox,
        };
        tokio::spawn(conn.run(out_rx));
    }

    async fn on_ctl(&mut self, ctl: Ctl) {
        match ctl {
            Ctl::Up {
                server,
                outbox,
                ready,
                ack,
            } => {
                let Some(e) = self.entries.get_mut(&server) else {
                    return;
                };
                e.phase = Phase::Up;
                e.last_connected = Some(now());
                e.saved = true;
                self.refusals.remove(&server);
                self.outboxes
                    .lock()
                    .expect("outboxes")
                    .insert(server.clone(), outbox);
                self.persist();
                self.emit(Event::Connected { server, ready }).await;
                let _ = ack.send(());
            }
            Ctl::Ended { server, end } => self.on_end(server, end).await,
        }
    }

    async fn on_end(&mut self, server: Server, end: End) {
        self.outboxes.lock().expect("outboxes").remove(&server);
        let Some(e) = self.entries.get_mut(&server) else {
            return;
        };
        e.outbox = None;
        match end {
            End::Stopped => {}
            End::Uninstalled => {
                self.entries.remove(&server);
                self.persist();
                self.forgot(server, Forgot::Uninstalled).await;
            }
            End::NoInstall => {
                self.entries.remove(&server);
                self.refuse(&server);
                self.persist();
                self.forgot(server, Forgot::NoInstall).await;
            }
            End::Failed(why) if !e.saved => {
                self.entries.remove(&server);
                self.refuse(&server);
                self.persist();
                self.forgot(server, Forgot::Unreachable(why)).await;
            }
            End::Failed(why) => {
                let since = e.last_connected.unwrap_or(e.added_at);
                if now() - since > self.config.forget_after.as_secs() as i64 {
                    self.entries.remove(&server);
                    self.persist();
                    self.forgot(server, Forgot::Unreachable(why)).await;
                } else {
                    let backoff = match e.phase {
                        Phase::Dialing { backoff } => backoff,
                        _ => RETRY_MIN,
                    };
                    e.phase = Phase::Waiting {
                        at: Instant::now() + backoff,
                        backoff: (backoff * 2).min(RETRY_MAX),
                    };
                }
            }
            End::Dropped(why) => {
                e.phase = Phase::Waiting {
                    at: Instant::now() + RETRY_MIN,
                    backoff: RETRY_MIN * 2,
                };
                self.emit(Event::Disconnected { server, why }).await;
            }
        }
    }

    fn refuse(&mut self, server: &Server) {
        let until = now() + self.config.refusal.as_secs() as i64;
        self.refusals.insert(server.clone(), until);
    }

    async fn forgot(&mut self, server: Server, why: Forgot) {
        self.emit(Event::Forgotten { server, why }).await;
    }

    async fn on_tick(&mut self) {
        let now_s = now();
        let due: Vec<(Server, Duration)> = self
            .entries
            .iter()
            .filter_map(|(s, e)| match e.phase {
                Phase::Waiting { at, backoff } if at <= Instant::now() => {
                    Some((s.clone(), backoff))
                }
                _ => None,
            })
            .collect();
        for (server, backoff) in due {
            self.dial(&server, backoff);
        }
        let before = self.refusals.len();
        self.refusals.retain(|_, until| *until > now_s);
        if self.refusals.len() != before {
            self.dirty = true;
        }
        let ready: Vec<Server> = self
            .deferred
            .keys()
            .filter(|s| !self.refusals.contains_key(*s))
            .cloned()
            .collect();
        for server in ready {
            if let Some(opened) = self.deferred.remove(&server) {
                self.on_notice(opened).await;
            }
        }
        if self.dirty {
            self.persist();
        }
    }

    async fn emit(&self, event: Event) {
        let _ = self.events.send(event).await;
    }
}

struct Conn {
    server: Server,
    target: Target,
    identity: Arc<BotIdentity>,
    username: String,
    allow_private: bool,
    manifest_event: String,
    bundle: Option<(String, Arc<Vec<u8>>)>,
    events: mpsc::Sender<Event>,
    ctl: mpsc::UnboundedSender<Ctl>,
    outbox: mpsc::Sender<ClientMessage>,
}

impl Conn {
    async fn run(self, out_rx: mpsc::Receiver<ClientMessage>) {
        let end = self.serve(out_rx).await;
        let _ = self.ctl.send(Ctl::Ended {
            server: self.server.clone(),
            end,
        });
    }

    async fn serve(&self, mut out_rx: mpsc::Receiver<ClientMessage>) -> End {
        let dialed = tokio::time::timeout(
            DIAL_TIMEOUT,
            dial::connect(
                &self.target,
                &self.identity,
                &self.username,
                self.allow_private,
            ),
        )
        .await;
        let bot = match dialed {
            Ok(Ok(bot)) => bot,
            Ok(Err(e)) => return End::Failed(e.to_string()),
            Err(_) => return End::Failed("no answer".into()),
        };
        let (mut write, mut read, _link) = bot.into_parts();
        let ready = match tokio::time::timeout(READY_TIMEOUT, ready(&mut read)).await {
            Ok(Ok(ready)) => ready,
            Ok(Err(why)) => return End::Failed(why),
            Err(_) => return End::Failed("no Ready".into()),
        };
        let installed = matches!(&ready, ServerMessage::Ready { guilds, .. } if !guilds.is_empty());
        if !installed {
            return End::NoInstall;
        }
        let register = ClientMessage::RegisterManifest {
            event: self.manifest_event.clone(),
        };
        if let Err(e) = send(&mut write, &register).await {
            return End::Dropped(e);
        }
        let (ack, acked) = oneshot::channel();
        let up = Ctl::Up {
            server: self.server.clone(),
            outbox: self.outbox.clone(),
            ready: Box::new(ready),
            ack,
        };
        if self.ctl.send(up).is_err() || acked.await.is_err() {
            return End::Stopped;
        }
        loop {
            tokio::select! {
                frame = next_frame(&mut read) => {
                    let Some(message) = frame else {
                        return End::Dropped("the host closed the connection".into());
                    };
                    if let (ServerMessage::BundleWanted { sha256 }, Some((ours, bytes))) = (&message, &self.bundle)
                        && sha256 == ours
                        && let Err(e) = send(&mut write, &offer(bytes)).await
                    {
                        return End::Dropped(e);
                    }
                    let leave = matches!(&message, ServerMessage::AppUninstalled { remaining, .. } if remaining.is_empty());
                    let event = Event::Message { server: self.server.clone(), message: Box::new(message) };
                    if self.events.send(event).await.is_err() {
                        return End::Stopped;
                    }
                    if leave {
                        return End::Uninstalled;
                    }
                }
                out = out_rx.recv() => {
                    let Some(msg) = out else { return End::Stopped };
                    if let Err(e) = send(&mut write, &msg).await {
                        return End::Dropped(e);
                    }
                }
            }
        }
    }
}

fn offer(bundle: &[u8]) -> ClientMessage {
    use base64::Engine;
    ClientMessage::OfferActivityBundle {
        data_url: format!(
            "data:{};base64,{}",
            crate::protocol::BUNDLE_MIME,
            base64::engine::general_purpose::STANDARD.encode(bundle)
        ),
    }
}

async fn ready(read: &mut FrameStream) -> Result<ServerMessage, String> {
    loop {
        match next_frame(read).await {
            Some(ready @ ServerMessage::Ready { .. }) => return Ok(ready),
            Some(ServerMessage::Error { message }) => return Err(message),
            Some(_) => {}
            None => return Err("the host closed before Ready".into()),
        }
    }
}

/// A frame that does not parse is skipped: a newer host may speak variants
/// this SDK does not know.
async fn next_frame(read: &mut FrameStream) -> Option<ServerMessage> {
    loop {
        match read.next().await? {
            Ok(WsMessage::Text(t)) => {
                if let Ok(msg) = serde_json::from_str::<ServerMessage>(&t) {
                    return Some(msg);
                }
            }
            Ok(WsMessage::Close(_)) | Err(_) => return None,
            Ok(_) => {}
        }
    }
}

async fn send(write: &mut FrameSink, msg: &ClientMessage) -> Result<(), String> {
    let json = serde_json::to_string(msg).map_err(|e| e.to_string())?;
    write
        .send(WsMessage::Text(json))
        .await
        .map_err(|e| e.to_string())
}

fn now() -> i64 {
    crate::now_secs()
}
