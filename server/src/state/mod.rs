use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

use dashmap::{DashMap, DashSet};
use tokio::sync::mpsc;
use uuid::Uuid;

use crate::media::MediaStore;
use crate::protocol::{
    BotInstall, Channel, Guild, GuildEmoji, GuildSound, GuildVisibility, Id, Intent,
    MAX_EMOJIS_PER_GUILD, MAX_SOUNDS_PER_GUILD, Member, Message, Permission, Profile, ReplyRef,
    Role, ServerMessage, User, VoiceState, valid_shortcode,
};
use crate::store::Store;

mod apps;
mod blocklists;
mod chat_tools;
mod commands;
mod events;
mod instances;
mod polls;
mod voice_session;
pub use apps::ManifestOutcome;
pub use voice_session::{VoiceCall, VoiceJoin, VoiceSession};

/// A failed write is logged and ignored: the change survives the session but
/// not a restart, and is never a user-facing error.
fn persist(res: Result<(), sqlx::Error>, what: &str) {
    if let Err(e) = res {
        tracing::error!(error = %e, what, "write-through persist FAILED — state will regress on restart");
    }
}

pub(crate) fn durable<T>(res: Result<T, sqlx::Error>, what: &str) -> Result<T, String> {
    res.map_err(|e| {
        tracing::error!(error = %e, what, "durable write failed");
        "The server could not save this change. Please try again.".to_string()
    })
}

const CONN_QUEUE_CAP: usize = 1024;
/// Sockets, not people: a client at rest holds one. Past these, a new socket
/// is told so and closed before it costs a queue or a Schnorr verification.
pub const MAX_CONNECTIONS: usize = 4096;
pub const MAX_CONNECTIONS_PER_IP: u32 = 32;
pub const MAX_SESSIONS_PER_PUBKEY: usize = 8;
pub const MAX_GUILD_INSTALLS: usize = 50;
pub const MAX_GUILD_BANS: usize = 10_000;
pub use crate::protocol::MAX_CHANNELS_PER_GUILD;
pub const MAX_MESSAGE_REACTIONS: usize = 20;
pub const MAX_ROLES_PER_GUILD: usize = 50;
const CATALOG_FIRST_PAGE: u32 = 100;

/// Counted on the data URL a client sends, per pubkey, over a sliding day.
/// The disk quota is the real ceiling; this stops one member reaching it alone.
pub const UPLOAD_BUDGET_BYTES: u64 = 200 * 1024 * 1024;
const UPLOAD_WINDOW: std::time::Duration = std::time::Duration::from_secs(24 * 3600);

pub const MAX_IMAGE_LEN: usize = 3_000_000;

#[derive(Debug)]
pub enum ProfileWrite {
    Saved(Profile),
    Stale(Profile),
}

struct Conn {
    tx: mpsc::Sender<ServerMessage>,
    /// Set by `route` on a full queue. The slot stays held until the socket's
    /// own task ends, which `close` tells it to do.
    closing: bool,
    close: Arc<tokio::sync::Notify>,
    origin: Option<crate::admission::Origin>,
    ip: Option<std::net::IpAddr>,
    host: Option<String>,
    route: crate::connection_routes::RouteSource,
    progressive_image_uploads: bool,
    mobile: bool,
    /// `SetAttention`. True until told otherwise, so a client that never
    /// says is never pushed while it is connected.
    attended: bool,
}

/// Why a provisional picture left `Pending` without its original; logged only,
/// since every way out but the commit ends in the same `MessageDelete`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UploadCancel {
    RateLimited,
    InvalidImage,
    ChannelGone,
    NotMember,
    ReadOnly,
    Slowmode,
    Failed,
    SocketClosed,
    TimedOut,
}

enum UploadEnd<'a> {
    Committed(&'a Message),
    Cancelled(UploadCancel),
}

#[derive(Clone)]
struct PendingImageUpload {
    author: User,
    channel_id: Id,
    content: String,
    image_name: Option<String>,
    reply_to: Option<Id>,
    preview: String,
    created_at: chrono::DateTime<chrono::Utc>,
}

/// Inputs needed to persist an image message, including an optional preview.
pub struct ImageMessageInput {
    pub channel_id: Id,
    pub author: User,
    pub content: String,
    pub image: Option<String>,
    pub image_preview: Option<String>,
    pub image_name: Option<String>,
    pub reply_to: Option<Id>,
}

/// Inputs for the provisional message created before a progressive image upload completes.
pub struct BeginImageUploadInput {
    pub conn_id: u64,
    pub author: User,
    pub upload_id: Id,
    pub channel_id: Id,
    pub content: String,
    pub preview: String,
    pub image_name: Option<String>,
    pub reply_to: Option<Id>,
}

struct MessageToAppend {
    id: Id,
    created_at: chrono::DateTime<chrono::Utc>,
    channel_id: Id,
    author: User,
    content: String,
    image: Option<String>,
    image_metadata: Option<crate::protocol::ImageMetadata>,
    reply_to: Option<ReplyRef>,
}

pub(crate) struct SlowmodeReservation<'a> {
    state: &'a AppState,
    key: (Id, String),
    active: bool,
}

impl SlowmodeReservation<'_> {
    pub(crate) fn commit(mut self) {
        if self.active {
            self.state
                .last_post
                .insert(self.key.clone(), std::time::Instant::now());
            self.state.pending_slowmode.remove(&self.key);
            self.active = false;
        }
    }
}

impl Drop for SlowmodeReservation<'_> {
    fn drop(&mut self) {
        if self.active {
            self.state.pending_slowmode.remove(&self.key);
        }
    }
}

#[derive(Debug, Clone)]
pub struct Invite {
    pub code: String,
    pub guild_id: Id,
    pub expires_at_ms: Option<i64>,
    pub max_uses: Option<u32>,
    pub uses: u32,
    pub created_by: String,
}

const MEDIA_GRACE: std::time::Duration = std::time::Duration::from_secs(24 * 3600);

fn now_ms() -> i64 {
    chrono::Utc::now().timestamp_millis()
}

impl Invite {
    fn is_live(&self, now_ms: i64) -> bool {
        let unexpired = self.expires_at_ms.is_none_or(|at| now_ms < at);
        let unspent = self.max_uses.is_none_or(|max| self.uses < max);
        unexpired && unspent
    }
}

pub struct AppState {
    pub store: Store,
    pub media: MediaStore,
    pub guilds: DashMap<Id, Guild>,
    pub channels: DashMap<Id, Channel>,
    pub channels_by_guild: DashMap<Id, Vec<Id>>,
    pub members: DashMap<Id, DashMap<String, Member>>,
    pub users: DashMap<String, User>,
    pub profiles: DashMap<String, Profile>,
    /// Deliberately not in `profiles`: an activity is ephemeral, so it must not
    /// reach `store` and must not survive the socket that set it.
    pub activities: DashMap<String, crate::protocol::Activity>,
    pub(crate) voice_states: DashMap<String, VoiceState>,
    voice_sessions: std::sync::Mutex<voice_session::VoiceSessions>,
    pub bot_installs: DashMap<String, DashMap<Id, BotInstall>>,
    /// Memory only: a bot declares its commands on every connect.
    pub bot_commands: DashMap<String, Vec<crate::protocol::BotCommand>>,
    /// The newest manifest event each bot has handed this host, by version.
    pub app_manifests: DashMap<String, (u64, String)>,
    /// Agents the operator runs in this process, by key (#454).
    pub server_agents: DashMap<String, crate::agents::ServerAgent>,
    pub agent_host: std::sync::Arc<crate::agents::AgentHost>,
    pub apps_policy: std::sync::Mutex<crate::protocol::AppsPolicy>,
    pub server_settings: std::sync::Mutex<crate::server_settings::Settings>,
    pub publish_options: tokio::sync::watch::Sender<crate::rendezvous::PublishOptions>,
    /// Keys the operator approved or banned (#455).
    pub app_rules: DashMap<String, crate::server_apps::AppRule>,
    activity_instances: instances::Instances,
    /// The curators each guild follows, and the newest list each curator signed.
    followed_blocklists: DashMap<Id, Vec<String>>,
    app_blocklists: DashMap<String, crate::protocol::AppBlocklist>,
    /// Per caller and callee: when the minute started and calls made in it.
    app_calls: DashMap<(String, String), (std::time::Instant, u32)>,
    invocations: DashMap<Id, commands::Pending>,
    pub roles: DashMap<Id, Vec<Role>>,
    pub emojis: DashMap<Id, Vec<GuildEmoji>>,
    pub sounds: DashMap<Id, Vec<GuildSound>>,
    pub invites: DashMap<String, Invite>,
    pub invite_by_guild: DashMap<Id, String>,
    pub bans: DashMap<Id, std::collections::HashSet<String>>,
    pub last_post: DashMap<(Id, String), std::time::Instant>,
    pending_slowmode: DashSet<(Id, String)>,
    pub recent_joins: DashMap<Id, Vec<std::time::Instant>>,
    pub xp: DashMap<Id, DashMap<String, u64>>,
    /// Memory only, and deliberately: losing it across a restart grants one
    /// extra point, which is cheaper than a disk write per message.
    pub xp_cooldown: DashMap<Id, DashMap<String, std::time::Instant>>,
    pub operators: std::collections::HashSet<String>,
    default_guild: std::sync::Mutex<Option<Id>>,
    conns: DashMap<u64, Conn>,
    conns_by_origin: DashMap<crate::admission::Origin, usize>,
    relayed_conns: std::sync::atomic::AtomicUsize,
    limits: std::sync::OnceLock<crate::admission::Limits>,
    conn_ids_by_pubkey: DashMap<String, std::collections::HashSet<u64>>,
    pending_image_uploads: DashMap<(u64, Id), PendingImageUpload>,
    session_revisions: DashMap<String, u64>,
    next_conn_id: AtomicU64,
    upload_budget: DashMap<String, (std::time::Instant, u64)>,
    pub(crate) push: crate::push::Push,
    pub(crate) durable_writes: tokio::sync::Mutex<()>,
}

impl AppState {
    pub async fn load_or_seed(
        store: Store,
        media: MediaStore,
        operators: std::collections::HashSet<String>,
    ) -> Result<Self, sqlx::Error> {
        let state = Self {
            store,
            media,
            guilds: DashMap::new(),
            channels: DashMap::new(),
            channels_by_guild: DashMap::new(),
            members: DashMap::new(),
            users: DashMap::new(),
            profiles: DashMap::new(),
            activities: DashMap::new(),
            bot_installs: DashMap::new(),
            bot_commands: DashMap::new(),
            app_manifests: DashMap::new(),
            server_agents: DashMap::new(),
            agent_host: Default::default(),
            apps_policy: Default::default(),
            server_settings: Default::default(),
            publish_options: tokio::sync::watch::Sender::new(Default::default()),
            app_rules: DashMap::new(),
            activity_instances: Default::default(),
            followed_blocklists: DashMap::new(),
            app_blocklists: DashMap::new(),
            app_calls: DashMap::new(),
            invocations: DashMap::new(),
            roles: DashMap::new(),
            emojis: DashMap::new(),
            sounds: DashMap::new(),
            invites: DashMap::new(),
            invite_by_guild: DashMap::new(),
            bans: DashMap::new(),
            last_post: DashMap::new(),
            pending_slowmode: DashSet::new(),
            recent_joins: DashMap::new(),
            xp: DashMap::new(),
            xp_cooldown: DashMap::new(),
            voice_states: DashMap::new(),
            voice_sessions: std::sync::Mutex::new(Default::default()),
            operators,
            default_guild: std::sync::Mutex::new(None),
            conns: DashMap::new(),
            conns_by_origin: DashMap::new(),
            relayed_conns: Default::default(),
            limits: Default::default(),
            conn_ids_by_pubkey: DashMap::new(),
            pending_image_uploads: DashMap::new(),
            session_revisions: DashMap::new(),
            next_conn_id: AtomicU64::new(1),
            upload_budget: DashMap::new(),
            push: Default::default(),
            durable_writes: tokio::sync::Mutex::new(()),
        };

        let mut loaded = state.store.load_all().await?;
        crate::sanitize::loaded(&mut loaded);
        let fresh = loaded.guilds.is_empty();

        for u in loaded.users {
            state.users.insert(u.pubkey.clone(), u);
        }
        for p in loaded.profiles {
            state.profiles.insert(p.pubkey.clone(), p);
        }
        for (gid, pk, xp) in loaded.guild_xp {
            state.xp.entry(gid).or_default().insert(pk, xp);
        }
        for g in loaded.guilds {
            state.channels_by_guild.entry(g.id).or_default();
            state.guilds.insert(g.id, g);
        }
        for c in loaded.channels {
            state
                .channels_by_guild
                .entry(c.guild_id)
                .or_default()
                .push(c.id);
            state.channels.insert(c.id, c);
        }
        for (gid, pubkey, username, bot, role_ids) in loaded.members {
            state.members.entry(gid).or_default().insert(
                pubkey.clone(),
                Member {
                    user: User { pubkey, username },
                    guild_id: gid,
                    online: false,
                    mobile: false,
                    bot,
                    roles: role_ids,
                    xp: 0,
                    look: Default::default(),
                    agent: None,
                    reads: None,
                },
            );
        }
        for r in loaded.roles {
            state.roles.entry(r.guild_id).or_default().push(r);
        }
        for mut roles in state.roles.iter_mut() {
            roles.sort_by_key(|r| r.position);
        }
        for e in loaded.emojis {
            state.emojis.entry(e.guild_id).or_default().push(e);
        }
        for s in loaded.sounds {
            state.sounds.entry(s.guild_id).or_default().push(s);
        }
        for (gid, pk) in loaded.bans {
            state.bans.entry(gid).or_default().insert(pk);
        }
        for row in loaded.invites {
            let (code, gid) = (row.code.clone(), row.guild_id);
            state.invites.insert(
                code.clone(),
                Invite {
                    code: code.clone(),
                    guild_id: gid,
                    expires_at_ms: row.expires_at_ms,
                    max_uses: row.max_uses,
                    uses: row.uses,
                    created_by: row.created_by,
                },
            );
            state.invite_by_guild.insert(gid, code);
        }
        for i in loaded.bot_installs {
            // Rows from before activity-only apps went unseated.
            if let seat @ crate::store::Seat::Vacated(_) = state.seat_for(&i) {
                state.store.delete_member(i.guild_id, &i.bot_pubkey).await?;
                state.apply_seat(&i, seat);
            }
            // The members table keeps no look or agent: the install is its one copy.
            if let Some(g) = state.members.get(&i.guild_id)
                && let Some(mut m) = g.get_mut(&i.bot_pubkey)
                && m.bot
            {
                m.look = i.look.clone();
                m.agent = apps::install_agent(&i);
                m.reads = i.access.channels.clone();
            }
            state
                .bot_installs
                .entry(i.bot_pubkey.clone())
                .or_default()
                .insert(i.guild_id, i);
        }
        for (bot, version, event) in state.store.app_manifests().await? {
            state.app_manifests.insert(bot, (version, event));
        }
        if let Some(policy) = state.store.apps_policy().await?
            && let Ok(policy) = serde_json::from_str(&policy)
        {
            *state.apps_policy.lock().unwrap_or_else(|e| e.into_inner()) = policy;
        }
        for (pubkey, rule) in state.store.app_rules().await? {
            if let Some(rule) = crate::server_apps::AppRule::from_stored(&rule) {
                state.app_rules.insert(pubkey, rule);
            }
        }
        for (pubkey, spec, secret, api_key, version) in state.store.server_agents().await? {
            match serde_json::from_str(&spec) {
                Ok(spec) => {
                    state.server_agents.insert(
                        pubkey,
                        crate::agents::ServerAgent {
                            spec,
                            secret,
                            api_key,
                            version,
                        },
                    );
                }
                Err(e) => {
                    tracing::warn!(agent = %pubkey, error = %e, "server agent row unreadable")
                }
            }
        }
        for (guild_id, curator) in state.store.guild_blocklists().await? {
            state
                .followed_blocklists
                .entry(guild_id)
                .or_default()
                .push(curator);
        }
        for list in state.store.app_blocklists().await? {
            state.app_blocklists.insert(list.curator.clone(), list);
        }

        *state.default_guild_slot() = state.store.default_guild().await?;
        state.detach_inline_images().await;
        if fresh {
            state.seed_lobby().await?;
        }
        Ok(state)
    }

    async fn seed_lobby(&self) -> Result<(), sqlx::Error> {
        let lobby = Guild {
            id: Uuid::new_v4(),
            name: "Lobby".into(),
            icon: Some("LB".into()),
            owner_pubkey: String::new(),
            accent: None,
            visibility: GuildVisibility::Public,
            description: None,
            icon_image: None,
            banner: None,
            retention_days: None,
            join_gate: crate::protocol::JoinGate::Open,
            rules: None,
            panic_mode: false,
            leveling: Default::default(),
        };
        let general = Channel {
            divider: Default::default(),
            id: Uuid::new_v4(),
            guild_id: lobby.id,
            name: "general".into(),
            kind: crate::protocol::ChannelKind::Text,
            topic: None,
            read_only: false,
            user_limit: 0,
            slowmode_secs: 0,
            markdown: false,
            position: 0,
            access: None,
        };
        let voice = Channel {
            divider: Default::default(),
            id: Uuid::new_v4(),
            guild_id: lobby.id,
            name: "General Voice".into(),
            kind: crate::protocol::ChannelKind::Voice,
            topic: None,
            read_only: false,
            user_limit: 0,
            slowmode_secs: 0,
            markdown: false,
            position: 1,
            access: None,
        };
        self.store
            .create_guild(&lobby, &[general.clone(), voice.clone()], &[], None)
            .await?;
        self.channels_by_guild
            .insert(lobby.id, vec![general.id, voice.id]);
        for ch in [general, voice] {
            self.channels.insert(ch.id, ch);
        }
        self.guilds.insert(lobby.id, lobby);
        Ok(())
    }

    /// Set once, before the first socket; a state nobody configured has production's.
    pub fn set_limits(&self, limits: crate::admission::Limits) {
        let _ = self.limits.set(limits);
    }

    fn limits(&self) -> &crate::admission::Limits {
        self.limits.get_or_init(Default::default)
    }

    /// A socket charged to the address it came from.
    pub fn register_conn(
        &self,
        ip: Option<std::net::IpAddr>,
    ) -> Result<(u64, mpsc::Receiver<ServerMessage>), &'static str> {
        self.admit(ip, ip.map(crate::admission::Origin::ip))
            .map(|(id, rx, _)| (id, rx))
    }

    /// `ip` is the transport peer, for the voice address choice; `origin` is who
    /// the slot is charged to. The `Notify` fires when `route` gives up on it.
    #[allow(clippy::type_complexity)]
    pub fn admit(
        &self,
        ip: Option<std::net::IpAddr>,
        origin: Option<crate::admission::Origin>,
    ) -> Result<(u64, mpsc::Receiver<ServerMessage>, Arc<tokio::sync::Notify>), &'static str> {
        let limits = self.limits();
        if self.conns.len() >= MAX_CONNECTIONS {
            return Err("this server is full");
        }
        if let Some(origin) = &origin {
            let relayed = matches!(origin, crate::admission::Origin::Relayed(_));
            if relayed && self.relayed_conns.load(Ordering::Relaxed) >= limits.relayed_sockets {
                return Err("too many relayed connections");
            }
            let mut count = self.conns_by_origin.entry(origin.clone()).or_default();
            if *count >= limits.sockets_per_origin {
                return Err("too many connections from your address");
            }
            *count += 1;
            if relayed {
                self.relayed_conns.fetch_add(1, Ordering::Relaxed);
            }
        }
        let id = self.next_conn_id.fetch_add(1, Ordering::Relaxed);
        let (tx, rx) = mpsc::channel(CONN_QUEUE_CAP);
        let close = Arc::new(tokio::sync::Notify::new());
        self.conns.insert(
            id,
            Conn {
                tx,
                closing: false,
                close: close.clone(),
                origin,
                ip,
                host: None,
                route: crate::connection_routes::RouteSource::Socket(ip),
                progressive_image_uploads: false,
                mobile: false,
                attended: true,
            },
        );
        Ok((id, rx, close))
    }

    /// Whether `route` has given up on this socket; its task is told to end.
    pub fn is_closing(&self, conn_id: u64) -> bool {
        self.conns.get(&conn_id).is_some_and(|c| c.closing)
    }

    pub(crate) fn set_connection_host(&self, conn_id: u64, host: Option<String>) {
        if let Some(mut conn) = self.conns.get_mut(&conn_id) {
            conn.host = host;
        }
    }

    pub(crate) fn set_progressive_image_uploads(&self, conn_id: u64, enabled: bool) {
        if let Some(mut conn) = self.conns.get_mut(&conn_id) {
            conn.progressive_image_uploads = enabled;
        }
    }

    pub(crate) fn set_mobile(&self, conn_id: u64, mobile: bool) {
        if let Some(mut conn) = self.conns.get_mut(&conn_id) {
            conn.mobile = mobile;
        }
    }

    fn mobile_connected(&self, pubkey: &str) -> bool {
        let ids: Vec<u64> = self
            .conn_ids_by_pubkey
            .get(pubkey)
            .map(|set| set.iter().copied().collect())
            .unwrap_or_default();
        ids.into_iter().any(|id| {
            self.conns
                .get(&id)
                .is_some_and(|conn| !conn.closing && conn.mobile)
        })
    }

    pub(crate) fn set_attention(&self, conn_id: u64, attended: bool) {
        if let Some(mut conn) = self.conns.get_mut(&conn_id) {
            conn.attended = attended;
        }
    }

    pub(crate) fn attended(&self, pubkey: &str) -> bool {
        let ids: Vec<u64> = self
            .conn_ids_by_pubkey
            .get(pubkey)
            .map(|set| set.iter().copied().collect())
            .unwrap_or_default();
        ids.into_iter().any(|id| {
            self.conns
                .get(&id)
                .is_some_and(|conn| conn.attended && !conn.closing)
        })
    }

    pub(crate) fn supports_progressive_image_uploads(&self, conn_id: u64) -> bool {
        self.conns
            .get(&conn_id)
            .is_some_and(|conn| conn.progressive_image_uploads)
    }

    pub(crate) fn connection_voice_address(
        &self,
        conn_id: u64,
    ) -> (Option<String>, Option<std::net::IpAddr>) {
        self.conns
            .get(&conn_id)
            .map(|c| (c.host.clone(), c.ip))
            .unwrap_or_default()
    }

    pub fn identify_conn(&self, conn_id: u64, pubkey: &str) -> Result<(), String> {
        let mut set = self
            .conn_ids_by_pubkey
            .entry(pubkey.to_string())
            .or_default();
        if set.len() >= MAX_SESSIONS_PER_PUBKEY {
            return Err(format!(
                "this key already has {MAX_SESSIONS_PER_PUBKEY} open sessions"
            ));
        }
        set.insert(conn_id);
        self.bump_session_revision(pubkey);
        Ok(())
    }

    pub(crate) fn set_connection_route(
        &self,
        id: u64,
        route: crate::connection_routes::RouteSource,
    ) {
        if let Some(mut conn) = self.conns.get_mut(&id) {
            conn.route = route;
        }
    }

    pub fn connection_routes(&self) -> Vec<crate::connection_routes::HostConnection> {
        let sessions: Vec<_> = self
            .conn_ids_by_pubkey
            .iter()
            .map(|entry| {
                (
                    entry.key().clone(),
                    entry.value().iter().copied().collect::<Vec<_>>(),
                )
            })
            .collect();
        let mut result = Vec::new();
        for (pubkey, ids) in sessions {
            let name = self
                .users
                .get(&pubkey)
                .map(|user| user.username.clone())
                .unwrap_or_else(|| pubkey.clone());
            for id in ids {
                let source = self.conns.get(&id).map(|conn| conn.route.clone());
                if let Some(source) = source {
                    result.push(crate::connection_routes::HostConnection {
                        id,
                        pubkey: pubkey.clone(),
                        name: name.clone(),
                        route: source.current(),
                    });
                }
            }
        }
        result.sort_by(|a, b| a.name.cmp(&b.name).then(a.id.cmp(&b.id)));
        result
    }

    /// The only way out of `conns`, run by the socket's own task as it ends:
    /// a slot handed back while the task still ran was a socket nobody counted.
    fn drop_conn(&self, conn_id: u64) {
        if let Some((_, conn)) = self.conns.remove(&conn_id)
            && let Some(origin) = conn.origin
        {
            if matches!(origin, crate::admission::Origin::Relayed(_)) {
                self.relayed_conns.fetch_sub(1, Ordering::Relaxed);
            }
            self.conns_by_origin.remove_if_mut(&origin, |_, count| {
                *count = count.saturating_sub(1);
                *count == 0
            });
        }
    }

    /// Whether this key still holds an identified socket. A teardown reads it
    /// before saying someone went away: a second session closing is not that.
    pub fn has_sessions(&self, pubkey: &str) -> bool {
        self.conn_ids_by_pubkey
            .get(pubkey)
            .is_some_and(|set| !set.is_empty())
    }

    fn bump_session_revision(&self, pubkey: &str) {
        let revision = self.next_conn_id.fetch_add(1, Ordering::Relaxed);
        self.session_revisions.insert(pubkey.to_string(), revision);
    }

    pub fn session_revision(&self, pubkey: &str) -> u64 {
        self.session_revisions.get(pubkey).map(|r| *r).unwrap_or(0)
    }

    pub fn unregister_conn(&self, conn_id: u64, pubkey: Option<&str>) {
        self.drop_conn(conn_id);
        if let Some(pk) = pubkey {
            self.voice_owner_lost(pk, conn_id);
            self.bump_session_revision(pk);
            let now_empty = if let Some(mut set) = self.conn_ids_by_pubkey.get_mut(pk) {
                set.remove(&conn_id);
                set.is_empty()
            } else {
                false
            };
            if now_empty {
                self.conn_ids_by_pubkey
                    .remove_if(pk, |_, set| set.is_empty());
            }
        }
    }

    /// A full queue drops the socket, since a client that missed state has to
    /// re-snapshot anyway — except for typing and activity frames, which nobody
    /// needs replayed and which a hostile guild could use to knock members offline.
    fn route(&self, conn_id: u64, msg: &ServerMessage) {
        let tx = match self.conns.get(&conn_id) {
            Some(c) if !c.closing => c.tx.clone(),
            _ => return,
        };
        if tx.try_send(msg.clone()).is_err()
            && !matches!(
                msg,
                ServerMessage::TypingUpdate { .. } | ServerMessage::ActivityEvent { .. }
            )
            && let Some(mut conn) = self.conns.get_mut(&conn_id)
            && !conn.closing
        {
            tracing::warn!(conn_id, "outbound queue full — dropping the connection");
            conn.closing = true;
            conn.close.notify_one();
        }
    }

    pub fn broadcast(&self, msg: ServerMessage) {
        let ids: Vec<u64> = self.conns.iter().map(|e| *e.key()).collect();
        for id in ids {
            self.route(id, &msg);
        }
    }

    pub fn connected_pubkeys(&self) -> Vec<String> {
        self.conn_ids_by_pubkey
            .iter()
            .map(|e| e.key().clone())
            .collect()
    }

    /// What every upload is held to, in every guild.
    pub fn file_policy(&self) -> crate::protocol::FilePolicy {
        crate::server_settings::limits(self).file_policy()
    }

    pub fn deliver(&self, to: Vec<String>, msg: ServerMessage) {
        let mut ids: Vec<u64> = Vec::new();
        for pk in &to {
            if let Some(set) = self.conn_ids_by_pubkey.get(pk) {
                ids.extend(set.iter().copied());
            }
        }
        ids.sort_unstable();
        ids.dedup();
        for id in ids {
            self.route(id, &msg);
        }
    }

    pub fn deliver_progressive_images(&self, to: Vec<String>, msg: ServerMessage) {
        self.deliver_progressive(&to, None, &msg);
    }

    /// `also` is one more socket, counted once even when `to` already holds it.
    fn deliver_progressive(&self, to: &[String], also: Option<u64>, msg: &ServerMessage) {
        let mut ids: Vec<u64> = also.into_iter().collect();
        for pubkey in to {
            if let Some(sessions) = self.conn_ids_by_pubkey.get(pubkey) {
                ids.extend(sessions.iter().copied());
            }
        }
        ids.sort_unstable();
        ids.dedup();
        for id in ids {
            if self
                .conns
                .get(&id)
                .is_some_and(|conn| conn.progressive_image_uploads)
            {
                self.route(id, msg);
            }
        }
    }

    /// One socket, not a key: the answer to a request goes back to the
    /// connection that asked, not to every session the key holds.
    pub fn deliver_to_conn(&self, conn_id: u64, msg: &ServerMessage) {
        self.route(conn_id, msg);
    }

    pub async fn remember_user(&self, user: &User) -> Result<(), String> {
        let _write = self.durable_writes.lock().await;
        durable(self.store.upsert_user(user).await, "user")?;
        self.users.insert(user.pubkey.clone(), user.clone());
        Ok(())
    }

    /// `Stale` carries what is held instead, for the device that sent the old one.
    pub async fn set_profile(&self, profile: Profile) -> Result<ProfileWrite, String> {
        let _write = self.durable_writes.lock().await;
        if let Some(held) = self.newer_profile(&profile.pubkey, profile.updated_at) {
            return Ok(ProfileWrite::Stale(held));
        }
        durable(self.store.upsert_profile(&profile).await, "profile")?;
        self.profiles
            .insert(profile.pubkey.clone(), profile.clone());
        Ok(ProfileWrite::Saved(self.shown_profile(profile)))
    }

    /// Equal stamps are accepted: two unstamped copies are both 0.
    pub fn newer_profile(&self, pubkey: &str, updated_at: i64) -> Option<Profile> {
        let held = self.profiles.get(pubkey).map(|p| p.value().clone())?;
        (held.updated_at > updated_at).then(|| self.shown_profile(held))
    }

    fn shown_profile(&self, mut p: Profile) -> Profile {
        p.operator = !p.hide_operator && self.operators.contains(&p.pubkey);
        p
    }

    pub fn xp_of(&self, guild_id: Id, pubkey: &str) -> u64 {
        self.xp
            .get(&guild_id)
            .and_then(|g| g.get(pubkey).map(|v| *v))
            .unwrap_or(0)
    }

    pub fn stamp_xp(&self, mut member: Member) -> Member {
        member.xp = self.xp_of(member.guild_id, &member.user.pubkey);
        member.mobile = member.online && !member.bot && self.mobile_connected(&member.user.pubkey);
        member
    }

    /// One award per cooldown, not per message: without it experience is a
    /// message count, and the way to the top of it is to say nothing at length.
    /// A zero cooldown is a guild that asked for exactly that.
    fn xp_off_cooldown(&self, guild_id: Id, pubkey: &str, cooldown_secs: u32) -> bool {
        if cooldown_secs == 0 {
            return true;
        }
        let guild = self.xp_cooldown.entry(guild_id).or_default();
        mark_if_off_cooldown(
            &guild,
            pubkey,
            std::time::Duration::from_secs(cooldown_secs as u64),
        )
    }

    pub fn leveling_of(&self, guild_id: Id) -> crate::protocol::Leveling {
        self.guilds
            .get(&guild_id)
            .map(|g| g.leveling.clone())
            .unwrap_or_default()
    }

    /// `Some` on every point actually awarded, not only on a level change: the
    /// bar the client draws under a level is fed by this and nothing else.
    ///
    /// `channel_id` names where it was earned, so a guild that restricts which
    /// channels pay out can be honoured — voice minutes name theirs too.
    pub async fn award_xp(
        &self,
        guild_id: Id,
        channel_id: Option<Id>,
        pubkey: &str,
        action: crate::protocol::XpAction,
    ) -> Option<Member> {
        let _write = self.durable_writes.lock().await;
        let rules = self.leveling_of(guild_id);
        if !rules.enabled {
            return None;
        }
        let amount = rules.amount_for(action);
        if amount == 0 {
            return None;
        }
        // Before the guild's own list, which cannot opt a hidden channel back in:
        // an award goes to the whole guild, so it would tell who is inside (trap 30).
        if let Some(cid) = channel_id
            && (self.channel(cid).is_some_and(|c| c.is_hidden()) || !rules.channel_earns(cid))
        {
            return None;
        }
        // Voice is already once a minute by the shape of the sweep; charging it
        // a cooldown as well could only cancel awards the guild asked for.
        let cooldown = match action {
            crate::protocol::XpAction::VoiceMinute => 0,
            _ => rules.cooldown_secs,
        };
        if !self.xp_off_cooldown(guild_id, pubkey, cooldown) {
            return None;
        }
        let old_xp = self.xp_of(guild_id, pubkey);
        let new_xp = old_xp.saturating_add(amount as u64).min(i64::MAX as u64);
        durable(
            self.store.upsert_guild_xp(guild_id, pubkey, new_xp).await,
            "xp",
        )
        .ok()?;
        self.xp
            .entry(guild_id)
            .or_default()
            .insert(pubkey.to_string(), new_xp);
        let member = self
            .members
            .get(&guild_id)
            .and_then(|gm| gm.get(pubkey).map(|m| m.clone()))?;
        if rules.is_level_up(old_xp, new_xp) {
            self.post_level_up(guild_id, channel_id, &member.user, new_xp, &rules)
                .await;
        }
        Some(self.stamp_xp(member))
    }

    /// Runs under `award_xp`'s write lock, so the row is committed before
    /// anyone hears of it (trap 2). A lost notice costs nothing the XP needs.
    async fn post_level_up(
        &self,
        guild_id: Id,
        earned_in: Option<Id>,
        user: &User,
        xp: u64,
        rules: &crate::protocol::Leveling,
    ) {
        let wanted = match rules.level_up_post {
            crate::protocol::LevelUpPost::Off => return,
            crate::protocol::LevelUpPost::Earned => earned_in,
            crate::protocol::LevelUpPost::Channel(id) => Some(id),
        };
        let Some(channel) = wanted
            .and_then(|c| self.channel(c))
            .filter(|c| c.guild_id == guild_id && c.kind == crate::protocol::ChannelKind::Text)
            .or_else(|| self.first_text_channel(guild_id))
        else {
            return;
        };
        let guild_name = self
            .guilds
            .get(&guild_id)
            .map(|g| g.name.clone())
            .unwrap_or_default();
        let message = Message {
            poll: None,
            event_notice: None,
            level_up: Some(crate::protocol::LevelUpNotice {
                pubkey: user.pubkey.clone(),
                level: rules.level_at(xp),
            }),
            image_metadata: None,
            attachment: None,
            pinned: false,
            id: Uuid::new_v4(),
            channel_id: channel.id,
            author_bot: false,
            author: User {
                pubkey: String::new(),
                username: guild_name,
            },
            content: rules.level_up_text(&user.username, xp),
            image: None,
            reactions: Vec::new(),
            reply_to: None,
            created_at: chrono::Utc::now(),
            edited_at: None,
        };
        if durable(self.store.insert_message(&message).await, "level-up notice").is_err() {
            return;
        }
        self.deliver(
            self.guild_member_pubkeys(guild_id),
            ServerMessage::MessageCreate(message.clone()),
        );
        self.notify_offline_mentions(guild_id, &message);
    }

    /// The one way XP moves other than `award_xp`, and like it never for a bot.
    pub async fn adjust_xp(
        &self,
        guild_id: Id,
        target_pubkey: &str,
        change: crate::protocol::XpChange,
        by_pubkey: &str,
    ) -> Result<Member, String> {
        let _write = self.durable_writes.lock().await;
        self.require_acting(guild_id, by_pubkey, Permission::ManageXp)?;
        let member = self
            .members
            .get(&guild_id)
            .and_then(|gm| gm.get(target_pubkey).map(|m| m.clone()))
            .ok_or_else(|| "that user isn't a member of this guild".to_string())?;
        if member.bot {
            return Err("bots don't earn experience".into());
        }
        let xp = match change {
            crate::protocol::XpChange::Set(xp) => xp,
            crate::protocol::XpChange::Add(delta) => self
                .xp_of(guild_id, target_pubkey)
                .saturating_add_signed(delta),
        };
        durable(
            self.store
                .upsert_guild_xp(guild_id, target_pubkey, xp)
                .await,
            "xp",
        )?;
        self.xp
            .entry(guild_id)
            .or_default()
            .insert(target_pubkey.to_string(), xp);
        Ok(self.stamp_xp(member))
    }

    pub async fn set_guild_leveling(
        &self,
        guild_id: Id,
        leveling: crate::protocol::Leveling,
        by_pubkey: &str,
    ) -> Result<Guild, String> {
        let _write = self.durable_writes.lock().await;
        self.require_permission(guild_id, by_pubkey, Permission::ManageGuild)?;
        let mut leveling = leveling;
        leveling
            .channels
            .retain(|c| self.channel_guild(*c) == Some(guild_id));
        if let crate::protocol::LevelUpPost::Channel(id) = leveling.level_up_post
            && !self.channel(id).is_some_and(|c| {
                c.guild_id == guild_id && c.kind == crate::protocol::ChannelKind::Text
            })
        {
            leveling.level_up_post = crate::protocol::LevelUpPost::Off;
        }
        let leveling = crate::protocol::sanitize_leveling(leveling);
        let updated = {
            let mut guild = self
                .guilds
                .get(&guild_id)
                .map(|v| v.clone())
                .ok_or_else(|| "unknown guild".to_string())?;
            guild.leveling = leveling;
            guild.clone()
        };
        durable(self.store.upsert_guild(&updated).await, "guild leveling")?;
        self.guilds.insert(guild_id, updated.clone());
        Ok(updated)
    }

    /// One tick of voice experience for everyone currently in a voice channel,
    /// paired with the guild that has to be told about each.
    pub async fn award_voice_minute(&self) -> Vec<(Id, Member)> {
        let in_voice: Vec<(Id, Id, String)> = self
            .voice_states
            .iter()
            .filter_map(|v| {
                v.channel_id
                    .map(|cid| (v.guild_id, cid, v.user_pubkey.clone()))
            })
            .collect();
        let mut moved = Vec::new();
        for (guild_id, channel_id, pubkey) in in_voice {
            if let Some(member) = self
                .award_xp(
                    guild_id,
                    Some(channel_id),
                    &pubkey,
                    crate::protocol::XpAction::VoiceMinute,
                )
                .await
            {
                moved.push((guild_id, member));
            }
        }
        moved
    }

    /// Whether the toggle added, or why nothing changed. Serialised because it
    /// rewrites the whole list: concurrent toggles lost each other's reactions.
    pub async fn toggle_reaction(
        &self,
        channel_id: Id,
        message_id: Id,
        emoji: &str,
        pubkey: &str,
    ) -> Result<Option<bool>, String> {
        let _write = self.durable_writes.lock().await;
        match self
            .store
            .toggle_reaction(channel_id, message_id, emoji, pubkey, MAX_MESSAGE_REACTIONS)
            .await
        {
            Ok(crate::store::Toggle::Done { added }) => Ok(Some(added)),
            Ok(crate::store::Toggle::NoMessage) => Ok(None),
            Ok(crate::store::Toggle::Full) => Err(format!(
                "a message holds at most {MAX_MESSAGE_REACTIONS} different reactions"
            )),
            Err(e) => {
                tracing::error!(error = %e, "toggle_reaction store error");
                Ok(None)
            }
        }
    }

    pub fn is_owner(&self, guild_id: Id, pubkey: &str) -> bool {
        match self.guilds.get(&guild_id) {
            Some(g) if !g.owner_pubkey.is_empty() => g.owner_pubkey == pubkey,
            Some(_) => self.operators.contains(pubkey),
            None => false,
        }
    }

    pub fn effective_permissions(
        &self,
        guild_id: Id,
        pubkey: &str,
    ) -> std::collections::HashSet<Permission> {
        if self.is_owner(guild_id, pubkey) {
            return Permission::ALL.iter().copied().collect();
        }
        let Some(guild_members) = self.members.get(&guild_id) else {
            return Default::default();
        };
        let Some(member) = guild_members.get(pubkey) else {
            return Default::default();
        };
        let assigned = member.roles.clone();
        drop(member);
        drop(guild_members);
        let Some(roles) = self.roles.get(&guild_id) else {
            return Default::default();
        };
        assigned
            .iter()
            .filter_map(|rid| roles.iter().find(|r| r.id == *rid))
            .flat_map(|r| r.permissions.iter().copied())
            .collect()
    }

    pub fn has_permission(&self, guild_id: Id, pubkey: &str, perm: Permission) -> bool {
        self.effective_permissions(guild_id, pubkey).contains(&perm)
    }

    /// For the few commands a bot may also send: roles never apply to a bot,
    /// so what it may do is what its install was granted.
    pub fn acting_permissions(
        &self,
        guild_id: Id,
        pubkey: &str,
    ) -> std::collections::HashSet<Permission> {
        match self.bot_install(guild_id, pubkey) {
            Some(install) if !self.is_owner(guild_id, pubkey) => {
                install.permissions.into_iter().collect()
            }
            _ => self.effective_permissions(guild_id, pubkey),
        }
    }

    /// A bot is a way to act, so the powers over other members reach one only
    /// from someone who holds them; otherwise Manage guild could launder them.
    pub(crate) fn may_grant_to_bot(
        &self,
        guild_id: Id,
        by_pubkey: &str,
        perms: &[Permission],
    ) -> Result<(), String> {
        let mine = self.effective_permissions(guild_id, by_pubkey);
        match perms.iter().find(|p| {
            matches!(p, Permission::ManageRoles | Permission::ManageXp) && !mine.contains(p)
        }) {
            Some(p) => Err(format!(
                "you can't grant {} to an app — you don't hold it yourself",
                serde_variant_name(*p)
            )),
            None => Ok(()),
        }
    }

    fn require_acting(&self, guild_id: Id, pubkey: &str, perm: Permission) -> Result<(), String> {
        if !self.guilds.contains_key(&guild_id) {
            return Err("unknown guild".into());
        }
        if self.acting_permissions(guild_id, pubkey).contains(&perm) {
            Ok(())
        } else {
            Err(format!(
                "you need the {} permission to do that here",
                serde_variant_name(perm)
            ))
        }
    }

    pub fn require_permission(
        &self,
        guild_id: Id,
        pubkey: &str,
        perm: Permission,
    ) -> Result<(), String> {
        if !self.guilds.contains_key(&guild_id) {
            return Err("unknown guild".into());
        }
        if self.has_permission(guild_id, pubkey, perm) {
            Ok(())
        } else {
            Err(format!(
                "you need the {} permission to do that here",
                serde_variant_name(perm)
            ))
        }
    }

    pub async fn set_guild_accent(
        &self,
        guild_id: Id,
        accent: Option<String>,
        by_pubkey: &str,
    ) -> Result<Guild, String> {
        let _write = self.durable_writes.lock().await;
        self.require_permission(guild_id, by_pubkey, Permission::ManageGuild)?;
        let updated = {
            let mut guild = self
                .guilds
                .get(&guild_id)
                .map(|v| v.clone())
                .ok_or_else(|| "unknown guild".to_string())?;
            guild.accent = accent.as_deref().and_then(canonical_hex_color);
            guild.clone()
        };
        durable(self.store.upsert_guild(&updated).await, "guild accent")?;
        self.guilds.insert(guild_id, updated.clone());
        Ok(updated)
    }

    pub fn update_screen_share(&self, user_pubkey: &str, sharing: bool) -> Option<VoiceState> {
        let mut entry = self.voice_states.get_mut(user_pubkey)?;
        if entry.screen_sharing == sharing {
            return None;
        }
        entry.screen_sharing = sharing;
        Some(entry.clone())
    }

    pub fn screen_sharers_in(&self, channel_id: Id) -> Vec<String> {
        let mut list: Vec<String> = self
            .voice_states
            .iter()
            .filter(|v| v.screen_sharing && v.channel_id == Some(channel_id))
            .map(|v| v.user_pubkey.clone())
            .collect();
        list.sort();
        list
    }

    pub fn update_screen_watching(&self, pubkey: &str, sharers: Vec<String>) -> Option<VoiceState> {
        let channel = self.voice_states.get(pubkey)?.channel_id?;
        let active = self.screen_sharers_in(channel);
        let mut sharers: Vec<_> = sharers
            .into_iter()
            .filter(|key| key != pubkey && active.contains(key))
            .collect();
        sharers.sort();
        sharers.dedup();
        let mut entry = self.voice_states.get_mut(pubkey)?;
        if entry.channel_id != Some(channel) || entry.screen_watching == sharers {
            return None;
        }
        entry.screen_watching = sharers;
        Some(entry.clone())
    }

    pub fn clear_screen_watchers(&self, sharer: &str) -> Vec<VoiceState> {
        let mut changed = Vec::new();
        for mut entry in self.voice_states.iter_mut() {
            let previous = entry.screen_watching.len();
            entry.screen_watching.retain(|key| key != sharer);
            if entry.screen_watching.len() != previous {
                changed.push(entry.clone());
            }
        }
        changed
    }

    pub fn update_camera_watching(&self, pubkey: &str, cameras: Vec<String>) -> Option<VoiceState> {
        let channel = self.voice_states.get(pubkey)?.channel_id?;
        let active: Vec<_> = self
            .voice_states
            .iter()
            .filter(|state| state.camera_on && state.channel_id == Some(channel))
            .map(|state| state.user_pubkey.clone())
            .collect();
        let mut cameras: Vec<_> = cameras
            .into_iter()
            .filter(|key| key != pubkey && active.contains(key))
            .collect();
        cameras.sort();
        cameras.dedup();
        let mut entry = self.voice_states.get_mut(pubkey)?;
        if entry.channel_id != Some(channel) || entry.camera_watching == cameras {
            return None;
        }
        entry.camera_watching = cameras;
        Some(entry.clone())
    }

    pub fn clear_camera_watchers(&self, camera: &str) -> Vec<VoiceState> {
        let mut changed = Vec::new();
        for mut entry in self.voice_states.iter_mut() {
            let previous = entry.camera_watching.len();
            entry.camera_watching.retain(|key| key != camera);
            if entry.camera_watching.len() != previous {
                changed.push(entry.clone());
            }
        }
        changed
    }

    pub fn voice_states_in(&self, guild_id: Id) -> Vec<VoiceState> {
        self.voice_states
            .iter()
            .filter(|v| v.guild_id == guild_id)
            .map(|v| v.value().clone())
            .collect()
    }

    pub fn profiles_of(&self, keys: &std::collections::HashSet<&str>) -> Vec<Profile> {
        keys.iter()
            .filter_map(|pk| match self.profiles.get(*pk).map(|p| p.clone()) {
                Some(p) => Some(self.shown_profile(p)),
                // An operator who never edited a profile still wears the badge; one
                // who never connected is not named, so a configured key stays private.
                None if self.operators.contains(*pk) && self.users.contains_key(*pk) => {
                    Some(self.shown_profile(Profile {
                        pubkey: pk.to_string(),
                        ..Default::default()
                    }))
                }
                None => None,
            })
            .collect()
    }

    /// Everyone who shares a guild with this key, themselves included. The
    /// audience for anything that is nobody else's business.
    pub fn peers_of(&self, pubkey: &str) -> Vec<String> {
        let mut peers: Vec<String> = self
            .members
            .iter()
            .filter(|e| e.value().contains_key(pubkey))
            .flat_map(|e| {
                e.value()
                    .iter()
                    .map(|m| m.key().clone())
                    .collect::<Vec<_>>()
            })
            .collect();
        peers.sort_unstable();
        peers.dedup();
        peers
    }

    pub fn set_activity(
        &self,
        pubkey: &str,
        activity: Option<crate::protocol::Activity>,
    ) -> crate::protocol::UserActivity {
        let activity = activity.and_then(crate::protocol::sanitize_activity);
        match &activity {
            Some(a) => {
                self.activities.insert(pubkey.to_string(), a.clone());
            }
            None => {
                self.activities.remove(pubkey);
            }
        }
        crate::protocol::UserActivity {
            pubkey: pubkey.to_string(),
            activity,
        }
    }

    /// `true` when there was one to clear, so a disconnect only tells the guild
    /// about a player who was actually playing.
    pub fn clear_activity(&self, pubkey: &str) -> bool {
        self.activities.remove(pubkey).is_some()
    }

    fn activities_of(&self, pubkeys: &[String]) -> Vec<crate::protocol::UserActivity> {
        pubkeys
            .iter()
            .filter_map(|pk| {
                self.activities
                    .get(pk)
                    .map(|a| crate::protocol::UserActivity {
                        pubkey: pk.clone(),
                        activity: Some(a.clone()),
                    })
            })
            .collect()
    }

    pub fn resolve_user(&self, pubkey: &str) -> User {
        self.users
            .get(pubkey)
            .map(|u| u.clone())
            .unwrap_or_else(|| User {
                pubkey: pubkey.to_string(),
                username: pubkey.chars().take(6).collect(),
            })
    }

    pub async fn create_guild(
        &self,
        name: &str,
        template: Option<&str>,
        creator: &User,
    ) -> Result<(Guild, Vec<Channel>, Member, Vec<Role>), String> {
        let _write = self.durable_writes.lock().await;
        let limits = crate::server_settings::limits(self);
        if limits.guild_creation == crate::protocol::GuildCreation::Operators
            && !self.operators.contains(&creator.pubkey)
        {
            return Err("only this server's operator creates guilds here".into());
        }
        let owned = self
            .guilds
            .iter()
            .filter(|g| g.owner_pubkey == creator.pubkey)
            .count();
        let cap = limits.max_guilds_per_owner as usize;
        if owned >= cap {
            return Err(format!("you already own {cap} guilds on this server"));
        }
        if let Some(total) = limits.max_guilds
            && self.guilds.len() >= total as usize
        {
            return Err(format!("this server already holds {total} guilds"));
        }
        let spec = GuildTemplate::resolve(template);
        let gid = Uuid::new_v4();
        let guild = Guild {
            id: gid,
            name: name.to_string(),
            icon: Some(guild_initials(name)),
            owner_pubkey: creator.pubkey.clone(),
            accent: None,
            visibility: spec.visibility,
            description: None,
            icon_image: None,
            banner: None,
            retention_days: None,
            join_gate: spec.join_gate,
            rules: None,
            panic_mode: false,
            leveling: Default::default(),
        };

        let mut channels = Vec::new();
        for (pos, (cname, kind, read_only)) in spec.channels.iter().enumerate() {
            channels.push(Channel {
                divider: Default::default(),
                id: Uuid::new_v4(),
                guild_id: gid,
                name: (*cname).into(),
                kind: *kind,
                topic: None,
                read_only: *read_only,
                user_limit: 0,
                slowmode_secs: 0,
                markdown: false,
                position: pos as u32,
                access: None,
            });
        }
        let mut roles = Vec::new();
        for (pos, (rname, perms)) in spec.roles.iter().enumerate() {
            roles.push(Role {
                id: Uuid::new_v4(),
                guild_id: gid,
                name: (*rname).into(),
                color: None,
                permissions: perms.to_vec(),
                position: pos as u32,
            });
        }

        let member = Member {
            user: creator.clone(),
            guild_id: gid,
            online: true,
            mobile: false,
            bot: false,
            roles: Vec::new(),
            xp: 0,
            look: Default::default(),
            agent: None,
            reads: None,
        };
        durable(
            self.store
                .create_guild(&guild, &channels, &roles, Some(&member))
                .await,
            "guild create",
        )?;
        self.guilds.insert(gid, guild.clone());
        self.channels_by_guild
            .insert(gid, channels.iter().map(|c| c.id).collect());
        for ch in &channels {
            self.channels.insert(ch.id, ch.clone());
        }
        if !roles.is_empty() {
            self.roles.insert(gid, roles.clone());
        }

        self.members
            .entry(gid)
            .or_default()
            .insert(creator.pubkey.clone(), member.clone());

        Ok((guild, channels, member, roles))
    }

    fn default_guild_slot(&self) -> std::sync::MutexGuard<'_, Option<Id>> {
        self.default_guild
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    pub fn default_guild(&self) -> Option<Id> {
        *self.default_guild_slot()
    }

    pub async fn set_default_guild(
        &self,
        guild_id: Option<Id>,
        by_pubkey: &str,
    ) -> Result<(), String> {
        if !self.operators.contains(by_pubkey) {
            return Err("only a server operator can choose the default guild".into());
        }
        let _write = self.durable_writes.lock().await;
        if let Some(gid) = guild_id {
            let visibility = self.guilds.get(&gid).map(|g| g.visibility);
            match visibility {
                None => return Err("unknown guild".into()),
                Some(crate::protocol::GuildVisibility::Private) => {
                    return Err("only a public guild can be the default".into());
                }
                Some(crate::protocol::GuildVisibility::Public) => {}
            }
        } else if !self.guilds.iter().any(|g| g.owner_pubkey.is_empty()) {
            return Err(
                "no system guild is left for newcomers; choose another default instead of none"
                    .into(),
            );
        }
        durable(
            self.store.set_default_guild(guild_id).await,
            "default guild",
        )?;
        *self.default_guild_slot() = guild_id;
        Ok(())
    }

    /// Once per person per default guild, so leaving it or being kicked sticks.
    /// Returns a gated guild, whose challenge the connection must send itself.
    pub async fn offer_default_guild(&self, user: &User) -> Result<Option<Id>, String> {
        let Some(gid) = self.default_guild() else {
            return Ok(None);
        };
        let guild = self
            .guilds
            .get(&gid)
            .map(|g| (g.visibility, g.join_gate, g.panic_mode));
        // A lockdown defers the offer rather than spending it.
        let Some((crate::protocol::GuildVisibility::Public, gate, false)) = guild else {
            return Ok(None);
        };
        if self.is_banned(gid, &user.pubkey) {
            return Ok(None);
        }
        let _write = self.durable_writes.lock().await;
        if durable(
            self.store.default_guild_offered(gid, &user.pubkey).await,
            "default guild offer",
        )? {
            return Ok(None);
        }
        let member = self.is_guild_member(gid, &user.pubkey);
        if !member && gate == crate::protocol::JoinGate::Open {
            self.save_member(gid, user, None).await?;
        }
        durable(
            self.store
                .record_default_guild_offer(gid, &user.pubkey)
                .await,
            "default guild offer",
        )?;
        Ok((!member && gate != crate::protocol::JoinGate::Open).then_some(gid))
    }

    pub async fn snapshot_for(&self, user: &User) -> Result<ServerMessage, String> {
        if self.default_guild().is_none() {
            let system_guilds: Vec<Id> = self
                .guilds
                .iter()
                .filter(|g| g.owner_pubkey.is_empty())
                .map(|g| g.id)
                .collect();
            for gid in system_guilds {
                self.join_system_guild(gid, user).await?;
            }
        }

        let my_guild_ids: Vec<Id> = self
            .members
            .iter()
            .filter(|e| e.value().contains_key(&user.pubkey))
            .map(|e| *e.key())
            .collect();
        for gid in &my_guild_ids {
            if let Some(guild_members) = self.members.get(gid)
                && let Some(mut m) = guild_members.get_mut(&user.pubkey)
            {
                m.online = true;
            }
        }

        let guilds: Vec<Guild> = my_guild_ids
            .iter()
            .filter_map(|id| self.guilds.get(id).map(|g| g.clone()))
            .collect();
        let mut channels: Vec<Channel> = self
            .channels
            .iter()
            .filter(|c| my_guild_ids.contains(&c.guild_id))
            .map(|c| c.clone())
            .collect();
        channels.retain(|c| self.can_see_channel(&user.pubkey, c));
        let mut members: Vec<Member> = Vec::new();
        for gid in &my_guild_ids {
            if let Some(guild_members) = self.members.get(gid) {
                for m in guild_members.iter() {
                    members.push(self.stamp_xp(m.value().clone()));
                }
            }
        }
        let voice_states: Vec<VoiceState> = self
            .voice_states
            .iter()
            .filter(|v| my_guild_ids.contains(&v.guild_id))
            .map(|v| v.value().clone())
            .collect::<Vec<_>>()
            .into_iter()
            .filter_map(|v| self.voice_state_seen_by(&user.pubkey, v))
            .collect();

        let (catalog, catalog_total) = self.guild_catalog_page(0, CATALOG_FIRST_PAGE);
        let roles = self.roles_for_guilds(&my_guild_ids);
        let emojis = self.emojis_for_guilds(&my_guild_ids);
        let sounds = self.sounds_for_guilds(&my_guild_ids);
        let seen: Vec<String> = members.iter().map(|m| m.user.pubkey.clone()).collect();
        // Every key that ever set a profile would otherwise ride in every Ready.
        let known: std::collections::HashSet<&str> = seen
            .iter()
            .map(String::as_str)
            .chain([user.pubkey.as_str()])
            .collect();
        let profiles = self.profiles_of(&known);
        let activities = self.activities_of(&seen);
        let bot_commands = self.commands_for_guilds(&my_guild_ids);
        let latest_messages = self.latest_messages(&channels).await;

        Ok(ServerMessage::Ready {
            chat_tools: true,
            polls: true,
            events: true,
            image_previews: true,
            progressive_image_uploads: true,
            media_token_refresh: true,
            mobile_presence_updates: true,
            user: user.clone(),
            guilds,
            channels,
            members,
            voice_states,
            catalog,
            catalog_total: Some(catalog_total),
            profiles,
            roles,
            emojis,
            sounds,
            activities,
            bot_commands,
            operator: self.operators.contains(&user.pubkey),
            default_guild: self.default_guild(),
            server: crate::server_settings::info(self),
            latest_messages,
        })
    }

    pub fn roles_for_guilds(&self, guild_ids: &[Id]) -> Vec<crate::protocol::Role> {
        guild_ids
            .iter()
            .flat_map(|gid| self.guild_roles(*gid))
            .collect()
    }

    pub fn guild_roles(&self, guild_id: Id) -> Vec<crate::protocol::Role> {
        self.roles
            .get(&guild_id)
            .map(|r| r.clone())
            .unwrap_or_default()
    }

    fn authorize_role_touch(
        &self,
        guild_id: Id,
        by_pubkey: &str,
        role_perms: &[&[Permission]],
    ) -> Result<(), String> {
        self.require_acting(guild_id, by_pubkey, Permission::ManageRoles)?;
        if self.is_owner(guild_id, by_pubkey) {
            return Ok(());
        }
        let mine = self.acting_permissions(guild_id, by_pubkey);
        for perms in role_perms {
            if perms
                .iter()
                .any(|p| matches!(p, Permission::ManageRoles | Permission::ManageGuild))
            {
                return Err("roles carrying manage_roles or manage_guild are owner-only".into());
            }
            // An older or imported role may still carry an app-only permission, which
            // does nothing on a role and must not stop a moderator handing it out.
            if let Some(missing) = perms.iter().find(|p| p.on_roles() && !mine.contains(p)) {
                return Err(format!(
                    "you can't grant {} — you don't hold it yourself",
                    serde_variant_name(*missing)
                ));
            }
        }
        Ok(())
    }

    fn sanitize_role(
        name: &str,
        color: Option<String>,
    ) -> Result<(String, Option<String>), String> {
        let name = crate::protocol::sanitize_name("role", name, 32)?;
        let color = color.as_deref().and_then(canonical_hex_color);
        Ok((name, color))
    }

    pub async fn create_role(
        &self,
        guild_id: Id,
        name: &str,
        color: Option<String>,
        permissions: Vec<Permission>,
        by_pubkey: &str,
    ) -> Result<Role, String> {
        let _write = self.durable_writes.lock().await;
        let permissions = role_permissions(permissions);
        self.authorize_role_touch(guild_id, by_pubkey, &[&permissions])?;
        let (name, color) = Self::sanitize_role(name, color)?;
        let role = {
            let roles = self.guild_roles(guild_id);
            if roles.len() >= MAX_ROLES_PER_GUILD {
                return Err("role limit reached for this guild".into());
            }
            // Past the highest, not the count: after a deletion the count is
            // a position some role still holds.
            let position = roles.iter().map(|r| r.position + 1).max().unwrap_or(0);
            Role {
                id: Uuid::new_v4(),
                guild_id,
                name,
                color,
                permissions,
                position,
            }
        };
        durable(self.store.upsert_role(&role).await, "role create")?;
        self.roles.entry(guild_id).or_default().push(role.clone());
        Ok(role)
    }

    pub async fn update_role(
        &self,
        guild_id: Id,
        role_id: Id,
        name: &str,
        color: Option<String>,
        permissions: Vec<Permission>,
        by_pubkey: &str,
    ) -> Result<Role, String> {
        let _write = self.durable_writes.lock().await;
        let permissions = role_permissions(permissions);
        let current = self
            .roles
            .get(&guild_id)
            .and_then(|r| {
                r.iter()
                    .find(|r| r.id == role_id)
                    .map(|r| r.permissions.clone())
            })
            .ok_or_else(|| "unknown role".to_string())?;
        self.authorize_role_touch(guild_id, by_pubkey, &[&current, &permissions])?;
        let (name, color) = Self::sanitize_role(name, color)?;
        let updated = {
            let roles = self.roles.get(&guild_id).ok_or("unknown role")?;
            let mut role = roles
                .iter()
                .find(|r| r.id == role_id)
                .cloned()
                .ok_or("unknown role")?;
            role.name = name;
            role.color = color;
            role.permissions = permissions;
            role.clone()
        };
        durable(self.store.upsert_role(&updated).await, "role update")?;
        if let Some(mut roles) = self.roles.get_mut(&guild_id)
            && let Some(role) = roles.iter_mut().find(|r| r.id == role_id)
        {
            *role = updated.clone();
        }
        Ok(updated)
    }

    /// A position only decides display order, so moving a role grants nothing
    /// and needs no more than Manage roles, even for an owner-only role.
    pub async fn reorder_roles(
        &self,
        guild_id: Id,
        order: &[Id],
        by_pubkey: &str,
    ) -> Result<Vec<Role>, String> {
        let _write = self.durable_writes.lock().await;
        self.require_permission(guild_id, by_pubkey, Permission::ManageRoles)?;
        let changed = {
            let mut roles = self
                .roles
                .get(&guild_id)
                .map(|r| r.clone())
                .ok_or("this guild has no roles")?;
            let mut wanted: Vec<Id> = order.to_vec();
            wanted.sort_unstable();
            wanted.dedup();
            let mut have: Vec<Id> = roles.iter().map(|r| r.id).collect();
            have.sort_unstable();
            if wanted != have || order.len() != have.len() {
                return Err("the role list changed — reopen it and try again".into());
            }
            let mut changed = Vec::new();
            for role in roles.iter_mut() {
                let position = order.iter().position(|id| *id == role.id).unwrap_or(0) as u32;
                if role.position != position {
                    role.position = position;
                    changed.push(role.clone());
                }
            }
            changed
        };
        durable(self.store.reorder_roles(&changed).await, "role position")?;
        if let Some(mut roles) = self.roles.get_mut(&guild_id) {
            for updated in changed {
                if let Some(role) = roles.iter_mut().find(|r| r.id == updated.id) {
                    role.position = updated.position;
                }
            }
            roles.sort_by_key(|r| r.position);
        }
        Ok(self.guild_roles(guild_id))
    }

    pub fn emojis_of(&self, guild_id: Id) -> Vec<GuildEmoji> {
        self.emojis
            .get(&guild_id)
            .map(|e| e.clone())
            .unwrap_or_default()
    }

    pub fn emojis_for_guilds(&self, guild_ids: &[Id]) -> Vec<GuildEmoji> {
        guild_ids.iter().flat_map(|g| self.emojis_of(*g)).collect()
    }

    pub async fn create_emoji(
        &self,
        guild_id: Id,
        shortcode: &str,
        image: String,
        by_pubkey: &str,
    ) -> Result<GuildEmoji, String> {
        let _write = self.durable_writes.lock().await;
        self.require_permission(guild_id, by_pubkey, Permission::ManageEmojis)?;
        let shortcode = shortcode.trim().trim_matches(':').to_ascii_lowercase();
        if !valid_shortcode(&shortcode) {
            return Err("shortcode must be 2-32 chars of a-z, 0-9 or _".into());
        }
        let emoji = {
            let list = self
                .emojis
                .get(&guild_id)
                .map(|l| l.clone())
                .unwrap_or_default();
            if list.len() >= MAX_EMOJIS_PER_GUILD {
                return Err(format!(
                    "emoji limit reached ({MAX_EMOJIS_PER_GUILD} per guild)"
                ));
            }
            if list.iter().any(|e| e.shortcode == shortcode) {
                return Err(format!(":{shortcode}: already exists in this guild"));
            }
            GuildEmoji {
                id: Uuid::new_v4(),
                guild_id,
                shortcode,
                image,
                added_by: by_pubkey.to_string(),
                created_ms: chrono::Utc::now().timestamp_millis(),
            }
        };
        durable(self.store.upsert_emoji(&emoji).await, "emoji create")?;
        self.emojis.entry(guild_id).or_default().push(emoji.clone());
        Ok(emoji)
    }

    pub async fn rename_emoji(
        &self,
        guild_id: Id,
        emoji_id: Id,
        shortcode: &str,
        by_pubkey: &str,
    ) -> Result<GuildEmoji, String> {
        let _write = self.durable_writes.lock().await;
        self.require_permission(guild_id, by_pubkey, Permission::ManageEmojis)?;
        let shortcode = shortcode.trim().trim_matches(':').to_ascii_lowercase();
        if !valid_shortcode(&shortcode) {
            return Err("shortcode must be 2-32 chars of a-z, 0-9 or _".into());
        }
        let updated = {
            let list = self
                .emojis
                .get(&guild_id)
                .map(|v| v.clone())
                .ok_or("unknown emoji")?;
            if list
                .iter()
                .any(|e| e.shortcode == shortcode && e.id != emoji_id)
            {
                return Err(format!(":{shortcode}: already exists in this guild"));
            }
            let mut e = list
                .iter()
                .find(|e| e.id == emoji_id)
                .cloned()
                .ok_or("unknown emoji")?;
            e.shortcode = shortcode;
            e.clone()
        };
        durable(self.store.upsert_emoji(&updated).await, "emoji rename")?;
        if let Some(mut list) = self.emojis.get_mut(&guild_id)
            && let Some(item) = list.iter_mut().find(|item| item.id == updated.id)
        {
            *item = updated.clone();
        }
        Ok(updated)
    }

    pub async fn delete_emoji(
        &self,
        guild_id: Id,
        emoji_id: Id,
        by_pubkey: &str,
    ) -> Result<(), String> {
        let _write = self.durable_writes.lock().await;
        self.require_permission(guild_id, by_pubkey, Permission::ManageEmojis)?;
        let existed = self
            .emojis
            .get(&guild_id)
            .is_some_and(|list| list.iter().any(|item| item.id == emoji_id));
        if !existed {
            return Err("unknown emoji".into());
        }
        durable(self.store.delete_emoji(emoji_id).await, "emoji delete")?;
        if let Some(mut list) = self.emojis.get_mut(&guild_id) {
            list.retain(|item| item.id != emoji_id);
        }
        Ok(())
    }

    pub fn sounds_of(&self, guild_id: Id) -> Vec<GuildSound> {
        self.sounds
            .get(&guild_id)
            .map(|s| s.clone())
            .unwrap_or_default()
    }

    pub fn sounds_for_guilds(&self, guild_ids: &[Id]) -> Vec<GuildSound> {
        guild_ids.iter().flat_map(|g| self.sounds_of(*g)).collect()
    }

    pub fn sound_in_guild(&self, guild_id: Id, sound_id: Id) -> bool {
        self.sounds
            .get(&guild_id)
            .is_some_and(|list| list.iter().any(|s| s.id == sound_id))
    }

    /// A custom emoji must be this guild's: another guild's picture is not
    /// in what its members fetch.
    fn sound_emoji(&self, guild_id: Id, raw: Option<&str>) -> Result<Option<String>, String> {
        let Some(raw) = raw.filter(|r| !r.trim().is_empty()) else {
            return Ok(None);
        };
        let emoji = crate::protocol::sound_emoji(raw).ok_or("that is not an emoji")?;
        if let Some(code) = emoji.strip_prefix(':').and_then(|e| e.strip_suffix(':'))
            && !self.emojis_of(guild_id).iter().any(|e| e.shortcode == code)
        {
            return Err("that emoji is not in this guild".into());
        }
        Ok(Some(emoji))
    }

    /// `audio` is already stored; the gateway checks the permission before
    /// storing it too, so a refused upload never reaches the disk.
    pub async fn create_sound(
        &self,
        guild_id: Id,
        name: &str,
        audio: String,
        emoji: Option<&str>,
        by_pubkey: &str,
    ) -> Result<GuildSound, String> {
        let _write = self.durable_writes.lock().await;
        self.require_permission(guild_id, by_pubkey, Permission::ManageGuild)?;
        let name = crate::protocol::sound_name(name)?;
        let emoji = self.sound_emoji(guild_id, emoji)?;
        let sound = {
            let list = self
                .sounds
                .get(&guild_id)
                .map(|l| l.clone())
                .unwrap_or_default();
            if list.len() >= MAX_SOUNDS_PER_GUILD {
                return Err(format!(
                    "sound limit reached ({MAX_SOUNDS_PER_GUILD} per guild)"
                ));
            }
            if list.iter().any(|s| s.name.eq_ignore_ascii_case(&name)) {
                return Err(format!("a sound called \"{name}\" already exists"));
            }
            GuildSound {
                id: Uuid::new_v4(),
                guild_id,
                name,
                audio,
                added_by: by_pubkey.to_string(),
                created_ms: chrono::Utc::now().timestamp_millis(),
                emoji,
            }
        };
        durable(self.store.upsert_sound(&sound).await, "sound create")?;
        self.sounds.entry(guild_id).or_default().push(sound.clone());
        Ok(sound)
    }

    pub async fn rename_sound(
        &self,
        guild_id: Id,
        sound_id: Id,
        name: &str,
        emoji: Option<&str>,
        by_pubkey: &str,
    ) -> Result<GuildSound, String> {
        let _write = self.durable_writes.lock().await;
        self.require_permission(guild_id, by_pubkey, Permission::ManageGuild)?;
        let name = crate::protocol::sound_name(name)?;
        let emoji = self.sound_emoji(guild_id, emoji)?;
        let updated = {
            let list = self
                .sounds
                .get(&guild_id)
                .map(|v| v.clone())
                .ok_or("unknown sound")?;
            if list
                .iter()
                .any(|s| s.name.eq_ignore_ascii_case(&name) && s.id != sound_id)
            {
                return Err(format!("a sound called \"{name}\" already exists"));
            }
            let mut s = list
                .iter()
                .find(|s| s.id == sound_id)
                .cloned()
                .ok_or("unknown sound")?;
            s.name = name;
            s.emoji = emoji;
            s.clone()
        };
        durable(self.store.upsert_sound(&updated).await, "sound rename")?;
        if let Some(mut list) = self.sounds.get_mut(&guild_id)
            && let Some(item) = list.iter_mut().find(|item| item.id == updated.id)
        {
            *item = updated.clone();
        }
        Ok(updated)
    }

    pub async fn delete_sound(
        &self,
        guild_id: Id,
        sound_id: Id,
        by_pubkey: &str,
    ) -> Result<(), String> {
        let _write = self.durable_writes.lock().await;
        self.require_permission(guild_id, by_pubkey, Permission::ManageGuild)?;
        let existed = self
            .sounds
            .get(&guild_id)
            .is_some_and(|list| list.iter().any(|item| item.id == sound_id));
        if !existed {
            return Err("unknown sound".into());
        }
        durable(self.store.delete_sound(sound_id).await, "sound delete")?;
        if let Some(mut list) = self.sounds.get_mut(&guild_id) {
            list.retain(|item| item.id != sound_id);
        }
        Ok(())
    }

    pub async fn delete_role(
        &self,
        guild_id: Id,
        role_id: Id,
        by_pubkey: &str,
    ) -> Result<Vec<Member>, String> {
        let _write = self.durable_writes.lock().await;
        let current = self
            .roles
            .get(&guild_id)
            .and_then(|r| {
                r.iter()
                    .find(|r| r.id == role_id)
                    .map(|r| r.permissions.clone())
            })
            .ok_or_else(|| "unknown role".to_string())?;
        self.authorize_role_touch(guild_id, by_pubkey, &[&current])?;
        let mut changed = Vec::new();
        if let Some(guild_members) = self.members.get(&guild_id) {
            for member in guild_members.iter() {
                let mut m = member.clone();
                if m.roles.contains(&role_id) {
                    m.roles.retain(|r| *r != role_id);
                    changed.push(self.stamp_xp(m.clone()));
                }
            }
        }
        durable(
            self.store
                .delete_role_and_assignments(role_id, &changed)
                .await,
            "role delete",
        )?;
        if let Some(mut roles) = self.roles.get_mut(&guild_id) {
            roles.retain(|r| r.id != role_id);
        }
        if let Some(members) = self.members.get(&guild_id) {
            for updated in &changed {
                if let Some(mut member) = members.get_mut(&updated.user.pubkey) {
                    member.roles = updated.roles.clone();
                }
            }
        }
        Ok(changed)
    }

    pub async fn set_member_role(
        &self,
        guild_id: Id,
        role_id: Id,
        target_pubkey: &str,
        assign: bool,
        by_pubkey: &str,
    ) -> Result<Member, String> {
        let _write = self.durable_writes.lock().await;
        let role_perms = self
            .roles
            .get(&guild_id)
            .and_then(|r| {
                r.iter()
                    .find(|r| r.id == role_id)
                    .map(|r| r.permissions.clone())
            })
            .ok_or_else(|| "unknown role".to_string())?;
        self.authorize_role_touch(guild_id, by_pubkey, &[&role_perms])?;
        let updated = {
            let guild_members = self
                .members
                .get(&guild_id)
                .ok_or_else(|| "unknown guild".to_string())?;
            let mut member = guild_members
                .get(target_pubkey)
                .map(|m| m.clone())
                .ok_or_else(|| "that user isn't a member of this guild".to_string())?;
            if member.bot {
                return Err("roles don't apply to bots — edit the install's grants instead".into());
            }
            if assign {
                if !member.roles.contains(&role_id) {
                    member.roles.push(role_id);
                }
            } else {
                member.roles.retain(|r| *r != role_id);
            }
            member.clone()
        };
        durable(self.store.upsert_member(&updated).await, "member role")?;
        if let Some(members) = self.members.get(&guild_id)
            && let Some(mut member) = members.get_mut(target_pubkey)
        {
            member.roles = updated.roles.clone();
        }
        Ok(self.stamp_xp(updated))
    }

    pub async fn add_member(&self, guild_id: Id, user: &User) -> Result<Member, String> {
        let _write = self.durable_writes.lock().await;
        self.save_member(guild_id, user, None).await
    }

    /// Every login re-runs this, so it holds a newcomer to what joining would:
    /// a ban keeps them out, and a gate, lockdown or invite waits for them to ask.
    async fn join_system_guild(&self, guild_id: Id, user: &User) -> Result<(), String> {
        let _write = self.durable_writes.lock().await;
        if self.is_banned(guild_id, &user.pubkey) {
            return Ok(());
        }
        let open = self.guilds.get(&guild_id).is_some_and(|g| {
            g.visibility == GuildVisibility::Public
                && g.join_gate == crate::protocol::JoinGate::Open
                && !g.panic_mode
        });
        if !open && !self.is_guild_member(guild_id, &user.pubkey) {
            return Ok(());
        }
        self.save_member(guild_id, user, None).await.map(|_| ())
    }

    async fn save_member(
        &self,
        guild_id: Id,
        user: &User,
        invite: Option<&str>,
    ) -> Result<Member, String> {
        let mut member = self
            .members
            .get(&guild_id)
            .and_then(|members| members.get(&user.pubkey).map(|m| m.clone()))
            .unwrap_or_else(|| Member {
                user: user.clone(),
                guild_id,
                online: true,
                mobile: false,
                bot: false,
                roles: Vec::new(),
                xp: 0,
                look: Default::default(),
                agent: None,
                reads: None,
            });
        member.online = true;
        durable(self.store.admit_member(&member, invite).await, "member add")?;
        self.members
            .entry(guild_id)
            .or_default()
            .insert(user.pubkey.clone(), member.clone());
        if let Some(code) = invite
            && let Some(mut entry) = self.invites.get_mut(code)
        {
            entry.uses += 1;
        }
        Ok(self.stamp_xp(member))
    }

    pub fn guild_member_pubkeys(&self, guild_id: Id) -> Vec<String> {
        self.members
            .get(&guild_id)
            .map(|m| m.iter().map(|e| e.key().clone()).collect())
            .unwrap_or_default()
    }

    pub fn is_guild_member(&self, guild_id: Id, pubkey: &str) -> bool {
        self.members
            .get(&guild_id)
            .map(|m| m.contains_key(pubkey))
            .unwrap_or(false)
    }

    pub fn channel_guild(&self, channel_id: Id) -> Option<Id> {
        self.channels.get(&channel_id).map(|c| c.guild_id)
    }

    pub fn guild_catalog(&self) -> Vec<crate::protocol::GuildSummary> {
        self.guilds
            .iter()
            .filter(|g| matches!(g.visibility, crate::protocol::GuildVisibility::Public))
            .map(|g| crate::protocol::GuildSummary {
                id: g.id,
                name: g.name.clone(),
                icon: g.icon.clone(),
                member_count: self.members.get(&g.id).map(|m| m.len() as u32).unwrap_or(0),
            })
            .collect()
    }

    pub fn guild_catalog_page(
        &self,
        offset: u32,
        limit: u32,
    ) -> (Vec<crate::protocol::GuildSummary>, u32) {
        let limit = if limit == 0 {
            CATALOG_FIRST_PAGE
        } else {
            limit.min(500)
        };
        let mut all = self.guild_catalog();
        all.sort_by(|a, b| {
            b.member_count
                .cmp(&a.member_count)
                .then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
        });
        let total = all.len() as u32;
        let page = all
            .into_iter()
            .skip(offset as usize)
            .take(limit as usize)
            .collect();
        (page, total)
    }

    pub fn is_banned(&self, guild_id: Id, pubkey: &str) -> bool {
        self.bans
            .get(&guild_id)
            .map(|b| b.contains(pubkey))
            .unwrap_or(false)
    }

    pub async fn join_guild(
        &self,
        guild_id: Id,
        user: &User,
    ) -> Result<(Guild, Vec<Channel>, Vec<Member>, Vec<Role>), String> {
        let _write = self.durable_writes.lock().await;
        let guild = self
            .guilds
            .get(&guild_id)
            .map(|g| g.clone())
            .ok_or_else(|| "unknown guild".to_string())?;
        if self.is_banned(guild_id, &user.pubkey) {
            return Err("you are banned from this guild".into());
        }
        if matches!(guild.visibility, crate::protocol::GuildVisibility::Private)
            && !self.is_guild_member(guild_id, &user.pubkey)
        {
            return Err("this guild is invite-only".into());
        }
        self.save_member(guild_id, user, None).await?;
        Ok(self.admit_member(guild, user).await)
    }

    pub async fn join_by_invite(
        &self,
        code: &str,
        user: &User,
    ) -> Result<(Guild, Vec<Channel>, Vec<Member>, Vec<Role>), String> {
        let _write = self.durable_writes.lock().await;
        let code = code.trim();
        let guild_id = {
            let entry = self
                .invites
                .get(code)
                .ok_or_else(|| "unknown or expired invite code".to_string())?;
            if !entry.is_live(now_ms()) {
                return Err("unknown or expired invite code".into());
            }
            entry.guild_id
        };
        let guild = self
            .guilds
            .get(&guild_id)
            .map(|g| g.clone())
            .ok_or_else(|| "unknown or expired invite code".to_string())?;
        if self.is_banned(guild_id, &user.pubkey) {
            return Err("you are banned from this guild".into());
        }
        self.save_member(guild_id, user, Some(code)).await?;
        Ok(self.admit_member(guild, user).await)
    }

    async fn admit_member(
        &self,
        guild: Guild,
        _user: &User,
    ) -> (Guild, Vec<Channel>, Vec<Member>, Vec<Role>) {
        let guild_id = guild.id;
        let channels: Vec<Channel> = self
            .channels
            .iter()
            .filter(|c| c.guild_id == guild_id)
            .map(|c| c.clone())
            .collect();
        let members: Vec<Member> = self
            .members
            .get(&guild_id)
            .map(|m| m.iter().map(|e| self.stamp_xp(e.value().clone())).collect())
            .unwrap_or_default();
        let roles = self.guild_roles(guild_id);
        (guild, channels, members, roles)
    }

    pub async fn set_guild_visibility(
        &self,
        guild_id: Id,
        visibility: crate::protocol::GuildVisibility,
        by_pubkey: &str,
    ) -> Result<Guild, String> {
        let _write = self.durable_writes.lock().await;
        self.require_permission(guild_id, by_pubkey, Permission::ManageGuild)?;
        let updated = {
            let mut guild = self
                .guilds
                .get(&guild_id)
                .map(|v| v.clone())
                .ok_or_else(|| "unknown guild".to_string())?;
            guild.visibility = visibility;
            guild.clone()
        };
        durable(self.store.upsert_guild(&updated).await, "guild visibility")?;
        self.guilds.insert(guild_id, updated.clone());
        Ok(updated)
    }

    pub async fn get_or_create_invite(
        &self,
        guild_id: Id,
        rotate: bool,
        expires_in_secs: Option<u64>,
        max_uses: Option<u32>,
        by_pubkey: &str,
    ) -> Result<Invite, String> {
        let _write = self.durable_writes.lock().await;
        if self
            .require_permission(guild_id, by_pubkey, Permission::CreateInvite)
            .is_err()
        {
            self.require_permission(guild_id, by_pubkey, Permission::ManageGuild)?;
        }
        if !rotate
            && let Some(existing) = self.invite_by_guild.get(&guild_id)
            && let Some(invite) = self.invites.get(existing.value())
            && invite.is_live(now_ms())
        {
            return Ok(invite.clone());
        }
        let code = loop {
            let candidate = random_invite_code();
            if !self.invites.contains_key(&candidate) {
                break candidate;
            }
        };
        let invite = Invite {
            code: code.clone(),
            guild_id,
            expires_at_ms: expires_in_secs.map(|s| now_ms() + (s as i64) * 1000),
            max_uses,
            uses: 0,
            created_by: by_pubkey.to_string(),
        };
        durable(
            self.store
                .set_invite(
                    guild_id,
                    &code,
                    invite.expires_at_ms,
                    invite.max_uses,
                    by_pubkey,
                )
                .await,
            "invite",
        )?;
        if let Some((_, old)) = self.invite_by_guild.remove(&guild_id) {
            self.invites.remove(&old);
        }
        self.invites.insert(code.clone(), invite.clone());
        self.invite_by_guild.insert(guild_id, code.clone());

        Ok(invite)
    }

    fn validate_moderation_target(
        &self,
        guild_id: Id,
        target_pubkey: &str,
        by_pubkey: &str,
    ) -> Result<(), String> {
        if target_pubkey == by_pubkey {
            return Err("you can't moderate yourself (leave the guild instead)".into());
        }
        if self.is_owner(guild_id, target_pubkey) {
            return Err("the owner is beyond a moderator's reach".into());
        }
        let target_is_bot = self
            .members
            .get(&guild_id)
            .and_then(|m| m.get(target_pubkey).map(|t| t.bot))
            .unwrap_or(false)
            || self.bot_install(guild_id, target_pubkey).is_some();
        if target_is_bot {
            return Err("bots are removed by uninstalling them, not kick/ban".into());
        }
        if !self.is_owner(guild_id, by_pubkey) {
            let target_perms = self.effective_permissions(guild_id, target_pubkey);
            let protected = [
                Permission::KickMembers,
                Permission::BanMembers,
                Permission::ManageRoles,
                Permission::ManageGuild,
            ];
            if protected.iter().any(|p| target_perms.contains(p)) {
                return Err("only the owner can moderate another moderator".into());
            }
        }
        Ok(())
    }

    fn remove_membership(&self, guild_id: Id, target_pubkey: &str) -> Option<VoiceState> {
        if let Some(gm) = self.members.get(&guild_id) {
            gm.remove(target_pubkey);
        }
        self.end_call_in(guild_id, target_pubkey)
            .map(|ended| ended.cleared)
    }

    /// Every removal of a member row ends here, so no key outside a guild
    /// stays in its call or keeps getting its media keys (traps 29, 30).
    pub(crate) fn end_call_in(
        &self,
        guild_id: Id,
        pubkey: &str,
    ) -> Option<crate::store::EndedCall> {
        self.end_voice(pubkey, |v| v.guild_id == guild_id)
    }

    pub async fn kick_member(
        &self,
        guild_id: Id,
        target_pubkey: &str,
        by_pubkey: &str,
    ) -> Result<Option<VoiceState>, String> {
        let _write = self.durable_writes.lock().await;
        self.require_permission(guild_id, by_pubkey, Permission::KickMembers)?;
        self.validate_moderation_target(guild_id, target_pubkey, by_pubkey)?;
        if !self.is_guild_member(guild_id, target_pubkey) {
            return Err("that user isn't a member of this guild".into());
        }
        durable(
            self.store.delete_member(guild_id, target_pubkey).await,
            "member kick",
        )?;
        let cleared = self.remove_membership(guild_id, target_pubkey);
        Ok(cleared)
    }

    pub fn disconnect_from_voice(
        &self,
        guild_id: Id,
        target_pubkey: &str,
        by_pubkey: &str,
    ) -> Result<VoiceState, String> {
        self.require_permission(guild_id, by_pubkey, Permission::DisconnectMembers)?;
        if target_pubkey == by_pubkey {
            return Err("leave the call instead".into());
        }
        self.validate_moderation_target(guild_id, target_pubkey, by_pubkey)?;
        let room = self
            .voice_states
            .get(target_pubkey)
            .filter(|v| v.guild_id == guild_id)
            .and_then(|v| v.channel_id);
        // Someone in a room the moderator can't see is, to them, not in voice:
        // the same answer, or the error would say who is inside.
        let visible = room
            .and_then(|c| self.channel(c))
            .is_some_and(|c| self.can_see_channel(by_pubkey, &c));
        if !visible {
            return Err("they aren't in a voice channel here".into());
        }
        self.end_voice(target_pubkey, |v| {
            v.guild_id == guild_id && v.channel_id == room
        })
        .map(|ended| ended.cleared)
        .ok_or_else(|| "they aren't in a voice channel here".into())
    }

    pub fn move_voice_member(
        &self,
        target_pubkey: &str,
        by_pubkey: &str,
        from_channel_id: Id,
        channel_id: Id,
    ) -> Result<(VoiceState, voice_session::VoiceJoin), String> {
        let destination = self.channel(channel_id).ok_or("not a voice channel")?;
        let guild_id = destination.guild_id;
        self.require_permission(guild_id, by_pubkey, Permission::MoveMembers)?;
        self.validate_moderation_target(guild_id, target_pubkey, by_pubkey)?;
        if destination.kind != crate::protocol::ChannelKind::Voice
            || from_channel_id == channel_id
            || !self.is_guild_member(guild_id, target_pubkey)
            || !self.can_see_channel(by_pubkey, &destination)
            || !self.can_see_channel(target_pubkey, &destination)
        {
            return Err("not an accessible voice destination".into());
        }
        let source = self
            .channel(from_channel_id)
            .ok_or("unknown source channel")?;
        if source.guild_id != guild_id || !self.can_see_channel(by_pubkey, &source) {
            return Err("voice moves must stay in the same guild".into());
        }
        self.move_voice_session(target_pubkey, guild_id, from_channel_id, channel_id)
    }

    pub async fn ban_member(
        &self,
        guild_id: Id,
        target_pubkey: &str,
        by_pubkey: &str,
    ) -> Result<Option<VoiceState>, String> {
        // Identify admits only this spelling, so any other would ban nobody.
        if !crate::protocol::is_canonical_pubkey(target_pubkey) {
            return Err("a ban names a key as 64 lowercase hex characters".into());
        }
        let _write = self.durable_writes.lock().await;
        self.require_permission(guild_id, by_pubkey, Permission::BanMembers)?;
        self.validate_moderation_target(guild_id, target_pubkey, by_pubkey)?;
        let full = self
            .bans
            .get(&guild_id)
            .is_some_and(|b| b.len() >= MAX_GUILD_BANS && !b.contains(target_pubkey));
        if full {
            return Err(format!("a guild bans at most {MAX_GUILD_BANS} keys"));
        }
        durable(
            self.store.ban_member(guild_id, target_pubkey).await,
            "member ban",
        )?;
        self.bans
            .entry(guild_id)
            .or_default()
            .insert(target_pubkey.to_string());
        let cleared = self.remove_membership(guild_id, target_pubkey);
        Ok(cleared)
    }

    pub async fn unban_member(
        &self,
        guild_id: Id,
        target_pubkey: &str,
        by_pubkey: &str,
    ) -> Result<(), String> {
        let _write = self.durable_writes.lock().await;
        self.require_permission(guild_id, by_pubkey, Permission::BanMembers)?;
        let removed = self
            .bans
            .get(&guild_id)
            .map(|b| b.contains(target_pubkey))
            .unwrap_or(false);
        if removed {
            durable(
                self.store.delete_ban(guild_id, target_pubkey).await,
                "unban",
            )?;
            if let Some(mut bans) = self.bans.get_mut(&guild_id) {
                bans.remove(target_pubkey);
            }
            Ok(())
        } else {
            Err("that user isn't banned here".into())
        }
    }

    pub fn ban_list(
        &self,
        guild_id: Id,
        by_pubkey: &str,
        after: Option<&str>,
        limit: Option<u16>,
    ) -> Result<(Vec<User>, Option<String>), String> {
        self.require_permission(guild_id, by_pubkey, Permission::BanMembers)?;
        let limit = usize::from(limit.unwrap_or(100).clamp(1, 200));
        let Some(bans) = self.bans.get(&guild_id) else {
            return Ok((Vec::new(), None));
        };
        let mut keys: Vec<_> = bans
            .iter()
            .filter(|pk| after.is_none_or(|cursor| pk.as_str() > cursor))
            .collect();
        let more = keys.len() > limit;
        if more {
            keys.select_nth_unstable(limit);
            keys.truncate(limit);
        }
        keys.sort_unstable();
        let next = more.then(|| keys[limit - 1].clone());
        Ok((
            keys.into_iter().map(|pk| self.resolve_user(pk)).collect(),
            next,
        ))
    }

    pub fn broadcast_ban(&self, guild_id: Id, target: &str, banned: bool) {
        let recipients = self
            .guild_member_pubkeys(guild_id)
            .into_iter()
            .filter(|key| self.has_permission(guild_id, key, Permission::BanMembers))
            .collect();
        self.deliver(
            recipients,
            ServerMessage::GuildBanUpdate {
                guild_id,
                user: self.resolve_user(target),
                banned,
            },
        );
    }

    pub async fn leave_guild(
        &self,
        guild_id: Id,
        pubkey: &str,
    ) -> Result<Option<VoiceState>, String> {
        let _write = self.durable_writes.lock().await;
        let owner = self
            .guilds
            .get(&guild_id)
            .map(|g| g.owner_pubkey.clone())
            .ok_or_else(|| "unknown guild".to_string())?;
        if owner.is_empty() {
            return Err("you can't leave a system guild".into());
        }
        if owner == pubkey {
            return Err("the owner can't leave — transfer ownership or delete the guild".into());
        }
        if !self.is_guild_member(guild_id, pubkey) {
            return Err("you're not a member of this guild".into());
        }
        durable(
            self.store.delete_member(guild_id, pubkey).await,
            "member leave",
        )?;
        let cleared = self.remove_membership(guild_id, pubkey);
        Ok(cleared)
    }

    #[allow(clippy::too_many_arguments)]
    pub async fn create_channel(
        &self,
        guild_id: Id,
        name: &str,
        kind: crate::protocol::ChannelKind,
        topic: Option<String>,
        divider: crate::protocol::DividerStyle,
        user_limit: u16,
        by_pubkey: &str,
    ) -> Result<Channel, String> {
        let _write = self.durable_writes.lock().await;
        self.require_permission(guild_id, by_pubkey, Permission::ManageChannels)?;
        let name = sanitize_channel_name(name)?;
        let count = self.channels_by_guild.get(&guild_id).map_or(0, |c| c.len());
        if count >= MAX_CHANNELS_PER_GUILD {
            return Err(format!(
                "a guild has at most {MAX_CHANNELS_PER_GUILD} channels, dividers included"
            ));
        }
        let next_pos = self
            .channels
            .iter()
            .filter(|c| c.guild_id == guild_id)
            .map(|c| c.position + 1)
            .max()
            .unwrap_or(0);
        let channel = Channel {
            divider: if kind.is_divider() {
                divider
            } else {
                Default::default()
            },
            id: Uuid::new_v4(),
            guild_id,
            name,
            kind,
            topic: topic
                .map(|t| crate::protocol::sanitize_line(&t, 120))
                .filter(|t| !t.is_empty() && !kind.is_divider()),
            read_only: false,
            user_limit: if kind == crate::protocol::ChannelKind::Voice {
                user_limit
            } else {
                0
            },
            slowmode_secs: 0,
            markdown: false,
            position: next_pos,
            access: None,
        };
        durable(self.store.upsert_channel(&channel).await, "channel create")?;
        self.channels.insert(channel.id, channel.clone());
        self.channels_by_guild
            .entry(guild_id)
            .or_default()
            .push(channel.id);
        Ok(channel)
    }

    pub async fn reorder_channels(
        &self,
        guild_id: Id,
        positions: &[(Id, u32)],
        by_pubkey: &str,
    ) -> Result<Vec<Channel>, String> {
        // Before the lock: a repeated id costs a clone and an UPDATE each, so a
        // frame of them held every write on the server.
        let mut ids: Vec<Id> = positions.iter().map(|(id, _)| *id).collect();
        ids.sort_unstable();
        ids.dedup();
        if ids.len() != positions.len() {
            return Err("a reorder names each channel once".into());
        }
        let _write = self.durable_writes.lock().await;
        self.require_permission(guild_id, by_pubkey, Permission::ManageChannels)?;
        for (id, _) in positions {
            if self.channel_guild(*id) != Some(guild_id) {
                return Err("that channel is not in this guild".into());
            }
        }
        let mut updated = Vec::with_capacity(positions.len());
        for (id, position) in positions {
            let Some(mut entry) = self.channels.get(id).map(|c| c.clone()) else {
                continue;
            };
            if entry.position == *position {
                continue;
            }
            entry.position = *position;
            updated.push(entry.clone());
        }
        durable(
            self.store.reorder_channels(&updated).await,
            "channel position",
        )?;
        for channel in &updated {
            self.channels.insert(channel.id, channel.clone());
        }
        Ok(updated)
    }

    #[allow(clippy::too_many_arguments)]
    pub async fn update_channel(
        &self,
        channel_id: Id,
        name: Option<&str>,
        topic: Option<String>,
        read_only: Option<bool>,
        position: Option<u32>,
        slowmode_secs: Option<u32>,
        user_limit: Option<u16>,
        divider: Option<crate::protocol::DividerStyle>,
        markdown: Option<bool>,
        by_pubkey: &str,
    ) -> Result<Channel, String> {
        let _write = self.durable_writes.lock().await;
        let guild_id = self
            .channel_guild(channel_id)
            .ok_or_else(|| "unknown channel".to_string())?;
        self.require_permission(guild_id, by_pubkey, Permission::ManageChannels)?;
        let name = name.map(sanitize_channel_name).transpose()?;
        let updated = {
            let mut channel = self
                .channels
                .get(&channel_id)
                .map(|v| v.clone())
                .ok_or_else(|| "unknown channel".to_string())?;
            if let Some(name) = name {
                channel.name = name;
            }
            if let Some(topic) = topic {
                channel.topic =
                    Some(crate::protocol::sanitize_line(&topic, 120)).filter(|t| !t.is_empty());
            }
            if let Some(on) = read_only {
                channel.read_only =
                    on && matches!(channel.kind, crate::protocol::ChannelKind::Text);
            }
            if let Some(limit) = user_limit
                && channel.kind == crate::protocol::ChannelKind::Voice
            {
                channel.user_limit = limit;
            }
            if let Some(secs) = slowmode_secs {
                channel.slowmode_secs = secs.min(21_600);
            }
            if let Some(position) = position {
                channel.position = position;
            }
            if let Some(on) = markdown {
                channel.markdown = on && channel.kind == crate::protocol::ChannelKind::Text;
            }
            if channel.kind.is_divider() {
                channel.topic = None;
                channel.divider = divider.unwrap_or(channel.divider);
            }
            channel.clone()
        };
        durable(self.store.upsert_channel(&updated).await, "channel update")?;
        self.channels.insert(channel_id, updated.clone());
        Ok(updated)
    }

    pub async fn delete_channel(
        &self,
        channel_id: Id,
        by_pubkey: &str,
    ) -> Result<(Id, Vec<VoiceState>), String> {
        let _write = self.durable_writes.lock().await;
        let (guild_id, kind) = self
            .channels
            .get(&channel_id)
            .map(|c| (c.guild_id, c.kind))
            .ok_or_else(|| "unknown channel".to_string())?;
        self.require_permission(guild_id, by_pubkey, Permission::ManageChannels)?;
        if matches!(kind, crate::protocol::ChannelKind::Text) {
            let remaining_text = self
                .channels
                .iter()
                .filter(|c| {
                    c.guild_id == guild_id && matches!(c.kind, crate::protocol::ChannelKind::Text)
                })
                .count();
            if remaining_text <= 1 {
                return Err("a guild needs at least one text channel".into());
            }
        }
        durable(
            self.store.delete_channel(channel_id).await,
            "channel delete",
        )?;
        let occupants: Vec<String> = self
            .voice_states
            .iter()
            .filter(|v| v.channel_id == Some(channel_id))
            .map(|v| v.user_pubkey.clone())
            .collect();
        let cleared: Vec<VoiceState> = occupants
            .iter()
            .filter_map(|pk| self.end_voice(pk, |v| v.channel_id == Some(channel_id)))
            .map(|ended| ended.cleared)
            .collect();
        self.channels.remove(&channel_id);
        if let Some(mut ids) = self.channels_by_guild.get_mut(&guild_id) {
            ids.retain(|c| *c != channel_id);
        }
        Ok((guild_id, cleared))
    }

    pub async fn transfer_ownership(
        &self,
        guild_id: Id,
        new_owner_pubkey: &str,
        by_pubkey: &str,
    ) -> Result<Guild, String> {
        let _write = self.durable_writes.lock().await;
        let owner = self
            .guilds
            .get(&guild_id)
            .map(|g| g.owner_pubkey.clone())
            .ok_or_else(|| "unknown guild".to_string())?;
        if owner.is_empty() {
            return Err("system guilds have no transferable ownership".into());
        }
        if owner != by_pubkey {
            return Err("only the owner can transfer ownership".into());
        }
        if new_owner_pubkey == by_pubkey {
            return Err("you already own this guild".into());
        }
        let target_is_bot = self
            .members
            .get(&guild_id)
            .and_then(|m| m.get(new_owner_pubkey).map(|t| t.bot))
            .unwrap_or(true); // absent member -> handled below, default safe
        if !self.is_guild_member(guild_id, new_owner_pubkey) {
            return Err("the new owner must already be a member".into());
        }
        if target_is_bot || self.bot_install(guild_id, new_owner_pubkey).is_some() {
            return Err("a bot can't own a guild".into());
        }
        let updated = {
            let mut guild = self
                .guilds
                .get(&guild_id)
                .map(|g| g.clone())
                .ok_or_else(|| "unknown guild".to_string())?;
            guild.owner_pubkey = new_owner_pubkey.to_string();
            guild.clone()
        };
        durable(
            self.store.upsert_guild(&updated).await,
            "ownership transfer",
        )?;
        self.guilds.insert(guild_id, updated.clone());
        Ok(updated)
    }

    pub async fn set_guild_profile(
        &self,
        guild_id: Id,
        name: Option<String>,
        description: Option<String>,
        icon_image: Option<String>,
        banner: Option<String>,
        by_pubkey: &str,
    ) -> Result<Guild, String> {
        let _write = self.durable_writes.lock().await;
        self.require_permission(guild_id, by_pubkey, Permission::ManageGuild)?;
        let policy = self.file_policy();
        let limit = (policy.max_avatar_bytes as usize).min(crate::protocol::MAX_GUILD_UPLOAD_BYTES);
        let icon_image = icon_image
            .map(|i| self.image_reference_with_limit(by_pubkey, &i, limit))
            .transpose()
            .map_err(|e| format!("guild icon: {e}"))?;
        let banner = banner
            .map(|b| self.image_reference_with_limit(by_pubkey, &b, limit))
            .transpose()
            .map_err(|e| format!("guild banner: {e}"))?;
        let description = description
            .map(|d| crate::protocol::sanitize_paragraph(&d, 280))
            .filter(|d| !d.is_empty());
        let updated = {
            let mut guild = self
                .guilds
                .get(&guild_id)
                .map(|v| v.clone())
                .ok_or_else(|| "unknown guild".to_string())?;
            if let Some(name) = name {
                guild.name = name;
            }
            guild.description = description;
            guild.icon_image = icon_image;
            guild.banner = banner;
            guild.clone()
        };
        durable(self.store.upsert_guild(&updated).await, "guild profile")?;
        self.guilds.insert(guild_id, updated.clone());
        Ok(updated)
    }

    /// Runs after the retention sweep, which is what *creates* unreferenced
    /// blobs. A failed query means we do not know what is referenced — so keep.
    pub async fn sweep_media(&self) -> crate::media::SweepReport {
        let _write = self.durable_writes.lock().await;
        match self.store.referenced_media().await {
            Ok(mut referenced) => {
                for pending in self.pending_image_uploads.iter() {
                    if let Some(name) = pending.preview.strip_prefix("media:") {
                        referenced.insert(name.to_owned());
                    }
                }
                self.media.sweep(&referenced, MEDIA_GRACE)
            }
            Err(e) => {
                tracing::error!(error = %e, "media sweep skipped: could not read references");
                crate::media::SweepReport::default()
            }
        }
    }

    pub async fn set_guild_retention(
        &self,
        guild_id: Id,
        days: Option<u32>,
        by_pubkey: &str,
    ) -> Result<Guild, String> {
        let _write = self.durable_writes.lock().await;
        self.require_permission(guild_id, by_pubkey, Permission::ManageGuild)?;
        let days = days.map(|d| d.clamp(1, 3650));
        if let (Some(d), Some(cap)) = (
            days,
            crate::server_settings::limits(self).max_message_retention_days,
        ) && d > cap
        {
            return Err(format!("this server keeps messages at most {cap} days"));
        }
        let updated = {
            let mut guild = self
                .guilds
                .get(&guild_id)
                .map(|v| v.clone())
                .ok_or_else(|| "unknown guild".to_string())?;
            guild.retention_days = days;
            guild.clone()
        };
        durable(self.store.upsert_guild(&updated).await, "guild retention")?;
        self.guilds.insert(guild_id, updated.clone());
        Ok(updated)
    }

    pub async fn set_join_gate(
        &self,
        guild_id: Id,
        gate: crate::protocol::JoinGate,
        rules: Option<String>,
        by_pubkey: &str,
    ) -> Result<Guild, String> {
        let _write = self.durable_writes.lock().await;
        self.require_permission(guild_id, by_pubkey, Permission::ManageGuild)?;
        let updated = {
            let mut guild = self
                .guilds
                .get(&guild_id)
                .map(|v| v.clone())
                .ok_or_else(|| "unknown guild".to_string())?;
            guild.join_gate = gate;
            guild.rules = rules.map(|r| crate::protocol::sanitize_paragraph(&r, 4000));
            guild.clone()
        };
        durable(self.store.upsert_guild(&updated).await, "join gate")?;
        self.guilds.insert(guild_id, updated.clone());
        self.audit(
            guild_id,
            by_pubkey,
            "set_join_gate",
            "",
            &format!("{gate:?}"),
        )
        .await;
        Ok(updated)
    }

    pub async fn set_panic_mode(
        &self,
        guild_id: Id,
        on: bool,
        by_pubkey: &str,
    ) -> Result<Guild, String> {
        self.require_permission(guild_id, by_pubkey, Permission::ManageGuild)?;
        let updated = self.set_panic_flag(guild_id, on).await?;
        self.audit(guild_id, by_pubkey, "set_panic_mode", "", &on.to_string())
            .await;
        Ok(updated)
    }

    async fn set_panic_flag(&self, guild_id: Id, on: bool) -> Result<Guild, String> {
        let _write = self.durable_writes.lock().await;
        let updated = {
            let mut guild = self
                .guilds
                .get(&guild_id)
                .map(|v| v.clone())
                .ok_or_else(|| "unknown guild".to_string())?;
            guild.panic_mode = on;
            guild.clone()
        };
        durable(self.store.upsert_guild(&updated).await, "panic mode")?;
        self.guilds.insert(guild_id, updated.clone());
        Ok(updated)
    }

    pub fn invite_guild(&self, code: &str) -> Option<Id> {
        let now = now_ms();
        self.invites
            .get(code.trim())
            .filter(|i| i.is_live(now))
            .map(|i| i.guild_id)
    }

    pub fn join_requirements(
        &self,
        guild_id: Id,
    ) -> Option<(String, crate::protocol::JoinGate, Option<String>, bool)> {
        self.guilds
            .get(&guild_id)
            .map(|g| (g.name.clone(), g.join_gate, g.rules.clone(), g.panic_mode))
    }

    pub async fn note_join_and_maybe_panic(&self, guild_id: Id) -> Option<Guild> {
        const WINDOW: std::time::Duration = std::time::Duration::from_secs(60);
        const THRESHOLD: usize = 10; // >10 joins/min → lock down
        let now = std::time::Instant::now();
        let count = {
            let mut v = self.recent_joins.entry(guild_id).or_default();
            v.retain(|t| now.duration_since(*t) < WINDOW);
            v.push(now);
            v.len()
        };
        let already = self
            .guilds
            .get(&guild_id)
            .map(|g| g.panic_mode)
            .unwrap_or(false);
        if count > THRESHOLD && !already {
            tracing::warn!(%guild_id, count, "mass-join detected — auto panic mode");
            let g = self.set_panic_flag(guild_id, true).await.ok();
            if let Some(g) = &g {
                self.audit(
                    guild_id,
                    "",
                    "auto_panic",
                    "",
                    &format!("{count} joins/min"),
                )
                .await;
                return Some(g.clone());
            }
        }
        None
    }

    fn slowmode_secs(&self, channel_id: Id) -> u64 {
        self.channels
            .get(&channel_id)
            .map(|channel| channel.slowmode_secs as u64)
            .unwrap_or(0)
    }

    pub fn slowmode_exempt(&self, guild_id: Id, pubkey: &str, is_bot: bool) -> bool {
        let permissions = self.effective_permissions(guild_id, pubkey);
        is_bot
            || permissions.contains(&Permission::ManageMessages)
            || permissions.contains(&Permission::ManageChannels)
    }

    fn slowmode_wait(&self, key: &(Id, String), secs: u64) -> Option<u64> {
        let now = std::time::Instant::now();
        self.last_post.get(key).and_then(|last| {
            let elapsed = now.duration_since(*last).as_secs();
            (elapsed < secs).then_some(secs - elapsed)
        })
    }

    pub fn slowmode_remaining(&self, channel_id: Id, pubkey: &str) -> Option<u64> {
        let secs = self.slowmode_secs(channel_id);
        if secs == 0 {
            return None;
        }
        let key = (channel_id, pubkey.to_string());
        if self.pending_slowmode.contains(&key) {
            return Some(secs);
        }
        self.slowmode_wait(&key, secs)
    }

    pub(crate) fn reserve_slowmode(
        &self,
        channel_id: Id,
        pubkey: &str,
    ) -> Result<SlowmodeReservation<'_>, u64> {
        let key = (channel_id, pubkey.to_string());
        let secs = self.slowmode_secs(channel_id);
        if secs == 0 {
            return Ok(SlowmodeReservation {
                state: self,
                key,
                active: false,
            });
        }
        if !self.pending_slowmode.insert(key.clone()) {
            return Err(secs);
        }
        if let Some(wait) = self.slowmode_wait(&key, secs) {
            self.pending_slowmode.remove(&key);
            return Err(wait);
        }
        Ok(SlowmodeReservation {
            state: self,
            key,
            active: true,
        })
    }

    pub fn slowmode_check(&self, channel_id: Id, pubkey: &str) -> Result<(), u64> {
        self.reserve_slowmode(channel_id, pubkey)?.commit();
        Ok(())
    }

    pub async fn audit(&self, guild_id: Id, actor: &str, action: &str, target: &str, detail: &str) {
        let mut entry = crate::protocol::AuditEntry {
            at_ms: chrono::Utc::now().timestamp_millis(),
            actor_pubkey: actor.to_string(),
            action: action.to_string(),
            target: target.to_string(),
            detail: detail.to_string(),
        };
        // The import's caps, ignoring its verdict: the server itself audits with no actor.
        crate::sanitize::audit(&mut entry);
        persist(self.store.append_audit(guild_id, &entry).await, "audit");
    }

    pub async fn audit_log(
        &self,
        guild_id: Id,
        by_pubkey: &str,
    ) -> Result<Vec<crate::protocol::AuditEntry>, String> {
        self.require_permission(guild_id, by_pubkey, Permission::ManageGuild)?;
        self.store
            .audit_log(guild_id, 100)
            .await
            .map_err(|e| format!("store error: {e}"))
    }

    pub async fn sweep_retention(&self) -> u64 {
        let limits = crate::server_settings::limits(self);
        let targets: Vec<(Id, u32)> = self
            .guilds
            .iter()
            .filter_map(|g| {
                limits
                    .message_retention(g.retention_days)
                    .map(|d| (g.id, d))
            })
            .collect();
        let mut total = 0u64;
        for (gid, days) in targets {
            let cutoff = chrono::Utc::now().timestamp_millis() - (days as i64) * 86_400_000;
            match self.store.sweep_guild_messages(gid, cutoff).await {
                Ok(n) => total += n,
                Err(e) => tracing::error!(error = %e, %gid, "retention sweep failed"),
            }
        }
        total
    }

    pub fn channel_read_only(&self, channel_id: Id) -> bool {
        self.channels
            .get(&channel_id)
            .map(|c| c.read_only)
            .unwrap_or(false)
    }

    /// Who still writes in a read-only channel. A bot's roles never apply, so its install decides.
    pub fn writes_when_read_only(&self, guild_id: Id, pubkey: &str, is_bot: bool) -> bool {
        let may =
            |p: &Permission| *p == Permission::ManageMessages || *p == Permission::ManageChannels;
        if is_bot {
            self.bot_install(guild_id, pubkey).is_some_and(|i| {
                i.has_permission(Permission::ManageMessages)
                    || i.has_permission(Permission::ManageChannels)
            })
        } else {
            self.effective_permissions(guild_id, pubkey).iter().any(may)
        }
    }

    fn check_everyone(&self, guild: Id, author: &str, content: &str) -> Result<(), String> {
        if crate::protocol::mentions_name(content, "everyone") {
            self.require_acting(guild, author, Permission::MentionEveryone)?;
        }
        Ok(())
    }

    pub async fn edit_message(
        &self,
        channel_id: Id,
        message_id: Id,
        content: &str,
        by_pubkey: &str,
        is_bot: bool,
    ) -> Result<chrono::DateTime<chrono::Utc>, String> {
        let channel = self
            .channel(channel_id)
            .filter(|c| {
                self.is_guild_member(c.guild_id, by_pubkey) && self.can_see_channel(by_pubkey, c)
            })
            .ok_or("unknown channel")?;
        if channel.read_only && !self.writes_when_read_only(channel.guild_id, by_pubkey, is_bot) {
            return Err("this channel is read-only".into());
        }
        self.check_everyone(channel.guild_id, by_pubkey, content)?;
        let content = content.trim();
        if content.len() > crate::protocol::MAX_MESSAGE_BYTES {
            return Err("message must be at most 2000 chars".into());
        }
        let author = self
            .store
            .message_author(channel_id, message_id)
            .await
            .map_err(|e| format!("store error: {e}"))?
            .ok_or("unknown message")?;
        if author != by_pubkey {
            return Err("only the author can edit a message".into());
        }
        if self
            .store
            .poll(channel_id, message_id)
            .await
            .map_err(|e| format!("store error: {e}"))?
            .is_some()
        {
            return Err("a poll can't be edited once posted".into());
        }
        let now = chrono::Utc::now();
        let edited = self
            .store
            .edit_message(
                channel_id,
                message_id,
                by_pubkey,
                content,
                now.timestamp_millis(),
            )
            .await
            .map_err(|e| format!("store error: {e}"))?;
        if !edited {
            return Err("a message needs text unless it has a picture or file".into());
        }
        Ok(now)
    }

    pub async fn delete_message(
        &self,
        channel_id: Id,
        message_id: Id,
        by_pubkey: &str,
    ) -> Result<(), String> {
        let author = self
            .store
            .message_author(channel_id, message_id)
            .await
            .map_err(|e| format!("store error: {e}"))?
            .ok_or_else(|| "unknown message".to_string())?;
        if author != by_pubkey {
            match self.channel_guild(channel_id) {
                Some(gid) => self.require_permission(gid, by_pubkey, Permission::ManageMessages)?,
                None => return Err("only the author can delete a DM message".into()),
            }
        }
        self.store
            .delete_message(channel_id, message_id)
            .await
            .map_err(|e| format!("store error: {e}"))
    }

    pub async fn delete_guild(
        &self,
        guild_id: Id,
        by_pubkey: &str,
    ) -> Result<Vec<crate::store::EndedCall>, String> {
        let _write = self.durable_writes.lock().await;
        let owner = self
            .guilds
            .get(&guild_id)
            .map(|g| g.owner_pubkey.clone())
            .ok_or_else(|| "unknown guild".to_string())?;
        let allowed = if owner.is_empty() {
            self.operators.contains(by_pubkey)
        } else {
            owner == by_pubkey
        };
        if !allowed {
            return Err("only the owner can delete this guild".into());
        }
        let default = self.default_guild();
        if default == Some(guild_id) {
            return Err("choose another server default before deleting this guild".into());
        }
        // Without a default, newcomers land in the system guilds — removing one strands them.
        if owner.is_empty() && default.is_none() {
            return Err(
                "make another guild the server default before deleting a system guild".into(),
            );
        }
        durable(self.store.delete_guild(guild_id).await, "guild delete")?;
        let mut default = self.default_guild_slot();
        if *default == Some(guild_id) {
            *default = None;
        }
        drop(default);
        self.guilds.remove(&guild_id);
        self.members.remove(&guild_id);
        let ended = self
            .voice_states_in(guild_id)
            .into_iter()
            .filter_map(|vs| self.end_call_in(guild_id, &vs.user_pubkey))
            .collect();
        self.roles.remove(&guild_id);
        self.sounds.remove(&guild_id);
        self.bans.remove(&guild_id);
        if let Some((_, code)) = self.invite_by_guild.remove(&guild_id) {
            self.invites.remove(&code);
        }
        if let Some((_, channel_ids)) = self.channels_by_guild.remove(&guild_id) {
            for cid in channel_ids {
                self.channels.remove(&cid);
            }
        }
        Ok(ended)
    }

    /// Only text channels the caller was already shown. A failed query costs
    /// unread dots, not the session.
    pub async fn latest_messages(
        &self,
        channels: &[Channel],
    ) -> std::collections::HashMap<Id, i64> {
        let ids: Vec<Id> = channels
            .iter()
            .filter(|c| c.kind == crate::protocol::ChannelKind::Text)
            .map(|c| c.id)
            .collect();
        if ids.is_empty() {
            return Default::default();
        }
        self.store
            .latest_message_times(&ids)
            .await
            .unwrap_or_else(|e| {
                tracing::error!(error = %e, "latest message query failed");
                Default::default()
            })
    }

    /// Rows come back as stored: a `media:` address, never the bytes. A page of
    /// 200 inlined images was 600 MB of JSON for one cheap request.
    pub async fn history(
        &self,
        channel_id: Id,
        limit: u32,
        before_ms: Option<i64>,
        viewer: &str,
    ) -> Vec<Message> {
        match self
            .store
            .history(channel_id, limit, before_ms, Some(viewer))
            .await
        {
            Ok(mut messages) => {
                self.mark_bot_authors(channel_id, &mut messages);
                messages
            }
            Err(e) => {
                tracing::error!(error = %e, "history query failed");
                Vec::new()
            }
        }
    }

    pub async fn push_message(
        &self,
        channel_id: Id,
        author: User,
        content: String,
        image: Option<String>,
        reply_to: Option<Id>,
    ) -> Result<Message, String> {
        self.push_image_message(ImageMessageInput {
            channel_id,
            author,
            content,
            image,
            image_preview: None,
            image_name: None,
            reply_to,
        })
        .await
    }

    /// Posts a picture the server already holds: it was paid for and size-checked
    /// when stored, so the chat upload limit and the sender's quota don't apply.
    pub async fn push_stored_image_message(
        &self,
        channel_id: Id,
        author: User,
        stored: &str,
    ) -> Result<Message, String> {
        let author = self.attributed_author(channel_id, author);
        self.channels
            .get(&channel_id)
            .filter(|c| matches!(c.kind, crate::protocol::ChannelKind::Text))
            .ok_or("can't post to this channel")?;
        let inlined = stored
            .starts_with("media:")
            .then(|| self.media.inline(stored))
            .flatten()
            .ok_or("image is unavailable")?;
        let mut metadata = crate::media::image_metadata(&inlined, None);
        metadata.sticker = true;
        self.append_message(
            channel_id,
            author,
            String::new(),
            Some(stored.to_owned()),
            Some(metadata),
            None,
        )
        .await
    }

    pub async fn push_image_message(&self, input: ImageMessageInput) -> Result<Message, String> {
        let ImageMessageInput {
            channel_id,
            author,
            content,
            image,
            image_preview,
            image_name,
            reply_to,
        } = input;
        let author = self.attributed_author(channel_id, author);
        if !self
            .channels
            .get(&channel_id)
            .is_some_and(|c| matches!(c.kind, crate::protocol::ChannelKind::Text))
        {
            return Err("can't post to this channel".into());
        }
        let (image, image_metadata) = match image {
            Some(img) => {
                let policy = self.file_policy();
                let limit =
                    (policy.max_bytes as usize).min(crate::protocol::MAX_GUILD_UPLOAD_BYTES);
                let error = || {
                    format!(
                        "image too large: this community's size limit is {} KB",
                        limit / 1000
                    )
                };
                if img.len() > limit.div_ceil(3) * 4 + 128 {
                    return Err(error());
                }
                if let Some(preview) = image_preview.as_deref() {
                    if preview.len()
                        > discordia_image_policy::MAX_OUTPUT_BYTES.div_ceil(3) * 4 + 128
                    {
                        return Err("image preview is too large".into());
                    }
                    crate::media::validate_chat_preview(preview)
                        .map_err(|_| "image preview must be a valid static image up to 640×480")?;
                }
                self.charge_upload(
                    &author.pubkey,
                    (img.len() as u64)
                        .saturating_add(image_preview.as_ref().map_or(0, |p| p.len() as u64)),
                )?;
                let (stored, preview_address) = match image_preview.as_deref() {
                    Some(preview) => self
                        .media
                        .store_chat_image_pair(&img, preview, limit)
                        .map(|(original, preview)| (original, Some(preview)))
                        .map_err(|e| {
                            if e == crate::media::StoreError::ImageTooLarge {
                                error()
                            } else {
                                e.to_string()
                            }
                        })?,
                    None => (
                        self.media.store_chat_image(&img, limit).map_err(|e| {
                            if e == crate::media::StoreError::ImageTooLarge {
                                error()
                            } else {
                                e.to_string()
                            }
                        })?,
                        None,
                    ),
                };
                let mut metadata = crate::media::image_metadata(&img, image_name.as_deref());
                metadata.preview = preview_address;
                (Some(stored), Some(metadata))
            }
            None if image_preview.is_none() => (None, None),
            None => return Err("image preview requires an original image".into()),
        };
        let reply_ref = match reply_to {
            Some(id) => self.store.reply_ref(channel_id, id).await.unwrap_or(None),
            None => None,
        };
        self.append_message(
            channel_id,
            author,
            content,
            image,
            image_metadata,
            reply_ref,
        )
        .await
    }

    pub async fn begin_image_upload(
        &self,
        input: BeginImageUploadInput,
    ) -> Result<Message, String> {
        let BeginImageUploadInput {
            conn_id,
            author,
            upload_id,
            channel_id,
            content,
            preview,
            image_name,
            reply_to,
        } = input;
        let author = self.attributed_author(channel_id, author);
        let guild_id = self
            .channels
            .get(&channel_id)
            .filter(|channel| matches!(channel.kind, crate::protocol::ChannelKind::Text))
            .map(|channel| channel.guild_id)
            .ok_or("can't post to this channel")?;
        if content.len() > crate::protocol::MAX_MESSAGE_BYTES {
            return Err("message must be at most 2000 chars".into());
        }
        self.check_everyone(guild_id, &author.pubkey, &content)?;
        if preview.len() > discordia_image_policy::MAX_OUTPUT_BYTES.div_ceil(3) * 4 + 128 {
            return Err("image preview is too large".into());
        }
        crate::media::validate_chat_preview(&preview)
            .map_err(|_| "image preview must be a valid static image up to 640×480")?;
        if self
            .pending_image_uploads
            .contains_key(&(conn_id, upload_id))
            || self
                .store
                .message_author(channel_id, upload_id)
                .await
                .map_err(|error| format!("store error: {error}"))?
                .is_some()
        {
            return Err("image upload id is already in use".into());
        }
        if self
            .pending_image_uploads
            .iter()
            .filter(|entry| entry.key().0 == conn_id)
            .count()
            >= 4
        {
            return Err("too many pending image uploads".into());
        }
        self.charge_upload(&author.pubkey, preview.len() as u64)?;
        let preview_address = self
            .media
            .store_chat_image(&preview, discordia_image_policy::MAX_OUTPUT_BYTES)
            .map_err(|error| error.to_string())?;
        let created_at = chrono::Utc::now();
        let reply_ref = match reply_to {
            Some(id) => self.store.reply_ref(channel_id, id).await.unwrap_or(None),
            None => None,
        };
        let mut metadata = crate::media::image_metadata(&preview, image_name.as_deref());
        metadata.width = None;
        metadata.height = None;
        metadata.preview = Some(preview_address.clone());
        metadata.upload_pending = true;
        let message = Message {
            event_notice: None,
            level_up: None,
            poll: None,
            image_metadata: Some(metadata),
            attachment: None,
            pinned: false,
            id: upload_id,
            channel_id,
            author: author.clone(),
            author_bot: self.is_installed_bot(channel_id, &author.pubkey),
            content: content.clone(),
            image: Some(preview_address.clone()),
            reactions: Vec::new(),
            reply_to: reply_ref,
            created_at,
            edited_at: None,
        };
        self.pending_image_uploads.insert(
            (conn_id, upload_id),
            PendingImageUpload {
                author,
                channel_id,
                content,
                image_name,
                reply_to,
                preview: preview_address,
                created_at,
            },
        );
        Ok(message)
    }

    /// Commits and announces the finished message, or takes the provisional one
    /// back on any failure; either way the upload is no longer pending.
    pub async fn complete_image_upload(
        &self,
        conn_id: u64,
        by_pubkey: &str,
        upload_id: Id,
        image: String,
    ) -> Result<Message, String> {
        let committed = self
            .commit_image_upload(conn_id, by_pubkey, upload_id, image)
            .await;
        let end = match &committed {
            Ok(message) => UploadEnd::Committed(message),
            Err(_) => UploadEnd::Cancelled(UploadCancel::Failed),
        };
        self.end_image_upload(conn_id, upload_id, end);
        committed
    }

    async fn commit_image_upload(
        &self,
        conn_id: u64,
        by_pubkey: &str,
        upload_id: Id,
        image: String,
    ) -> Result<Message, String> {
        let pending = self
            .pending_image_uploads
            .get(&(conn_id, upload_id))
            .map(|entry| entry.value().clone())
            .ok_or("image upload is no longer pending")?;
        if pending.author.pubkey != by_pubkey {
            return Err("image upload belongs to another sender".into());
        }
        if !self.channels.contains_key(&pending.channel_id) {
            return Err("can't post to this channel".into());
        }
        let policy = self.file_policy();
        let limit = (policy.max_bytes as usize).min(crate::protocol::MAX_GUILD_UPLOAD_BYTES);
        if image.len() > limit.div_ceil(3) * 4 + 128 {
            return Err(format!(
                "image too large: this community's size limit is {} KB",
                limit / 1000
            ));
        }
        self.charge_upload(by_pubkey, image.len() as u64)?;
        let preview = self
            .media
            .inline(&pending.preview)
            .ok_or("image preview expired during upload")?;
        let (stored, preview_address) = self
            .media
            .store_chat_image_pair(&image, &preview, limit)
            .map_err(|error| error.to_string())?;
        let mut metadata = crate::media::image_metadata(&image, pending.image_name.as_deref());
        metadata.preview = Some(preview_address);
        let reply_ref = match pending.reply_to {
            Some(id) => self
                .store
                .reply_ref(pending.channel_id, id)
                .await
                .unwrap_or(None),
            None => None,
        };
        let message = self
            .append_message_with_id(MessageToAppend {
                id: upload_id,
                created_at: pending.created_at,
                channel_id: pending.channel_id,
                author: pending.author,
                content: pending.content,
                image: Some(stored),
                image_metadata: Some(metadata),
                reply_to: reply_ref,
            })
            .await?;
        Ok(message)
    }

    /// False when nothing was pending, so nothing was shown and nothing is sent.
    pub fn cancel_image_upload(&self, conn_id: u64, upload_id: Id, why: UploadCancel) -> bool {
        self.end_image_upload(conn_id, upload_id, UploadEnd::Cancelled(why))
    }

    /// The only way out of `pending_image_uploads`, so leaving and telling those who saw the
    /// provisional message cannot come apart. A cancel also reaches the sender, who may have left.
    fn end_image_upload(&self, conn_id: u64, upload_id: Id, end: UploadEnd<'_>) -> bool {
        let Some((_, pending)) = self.pending_image_uploads.remove(&(conn_id, upload_id)) else {
            return false;
        };
        let members = self
            .channel_guild(pending.channel_id)
            .map(|guild_id| self.guild_member_pubkeys(guild_id))
            .unwrap_or_default();
        match end {
            UploadEnd::Committed(message) => {
                self.deliver(members, ServerMessage::MessageCreate(message.clone()));
            }
            UploadEnd::Cancelled(why) => {
                tracing::debug!(conn_id, %upload_id, ?why, "progressive image upload cancelled");
                let delete = ServerMessage::MessageDelete {
                    channel_id: pending.channel_id,
                    message_id: upload_id,
                };
                self.deliver_progressive(&members, Some(conn_id), &delete);
            }
        }
        true
    }

    pub fn pending_image_upload_channel(&self, conn_id: u64, upload_id: Id) -> Option<Id> {
        self.pending_image_uploads
            .get(&(conn_id, upload_id))
            .map(|pending| pending.channel_id)
    }

    pub fn cancel_image_uploads_for_connection(&self, conn_id: u64) {
        let ids = self
            .pending_image_uploads
            .iter()
            .filter(|entry| entry.key().0 == conn_id)
            .map(|entry| entry.key().1)
            .collect::<Vec<_>>();
        for id in ids {
            self.cancel_image_upload(conn_id, id, UploadCancel::SocketClosed);
        }
    }

    /// One rule for every picture a client may hand the server. A data URL is
    /// stored and replaced by its address; an address must already be on disk.
    /// A link is refused: every viewer's webview would fetch it, handing the
    /// viewer's IP to whoever set it.
    pub fn image_reference(&self, by_pubkey: &str, img: &str) -> Result<String, String> {
        self.image_reference_with_limit(by_pubkey, img, discordia_protocol::MAX_IMAGE_BYTES)
    }

    pub fn image_reference_with_limit(
        &self,
        by_pubkey: &str,
        img: &str,
        limit: usize,
    ) -> Result<String, String> {
        if img.starts_with("media:") && !crate::media::is_image_address(img) {
            return Err("that attachment is not an image".into());
        }
        if let Some(address) = self.media.existing(img) {
            if self
                .media
                .stored_size(&address)
                .is_none_or(|size| size > limit as u64)
            {
                let msg = if limit == discordia_protocol::MAX_IMAGE_BYTES {
                    "an image must be at most 2 MiB (2,097,152 bytes)".to_string()
                } else {
                    format!("an image must be at most {limit} bytes")
                };
                return Err(msg);
            }
            return Ok(address);
        }
        if img.starts_with("data:image/") {
            let max_data_len = limit.div_ceil(3) * 4 + 128;
            if img.len() > max_data_len {
                let msg = if limit == discordia_protocol::MAX_IMAGE_BYTES {
                    "an image must be at most 2 MiB (2,097,152 bytes)".to_string()
                } else {
                    format!("an image must be at most {limit} bytes")
                };
                return Err(msg);
            }
            return self.store_upload_with_limit(by_pubkey, img, limit);
        }
        let msg = if limit == discordia_protocol::MAX_IMAGE_BYTES {
            "must be an image file (PNG, JPEG, GIF, WebP or AVIF) up to 2 MiB, not a link"
                .to_string()
        } else {
            format!(
                "must be an image file (PNG, JPEG, GIF, WebP or AVIF) up to {limit} bytes, not a link"
            )
        };
        Err(msg)
    }

    pub fn store_upload(&self, by_pubkey: &str, data_url: &str) -> Result<String, String> {
        self.store_upload_with_limit(by_pubkey, data_url, crate::protocol::MAX_IMAGE_BYTES)
    }

    pub fn store_upload_with_limit(
        &self,
        by_pubkey: &str,
        data_url: &str,
        limit: usize,
    ) -> Result<String, String> {
        self.charge_upload(by_pubkey, data_url.len() as u64)?;
        self.media
            .store_chat_image(data_url, limit)
            .map_err(|e| e.to_string())
    }
    pub fn store_sound_upload(&self, by_pubkey: &str, data_url: &str) -> Result<String, String> {
        self.charge_upload(by_pubkey, data_url.len() as u64)?;
        self.media
            .store_sound_data_url(data_url)
            .map_err(|e| e.to_string())
    }

    fn charge_upload(&self, by_pubkey: &str, cost: u64) -> Result<(), String> {
        let now = std::time::Instant::now();
        {
            let mut slot = self
                .upload_budget
                .entry(by_pubkey.to_string())
                .or_insert((now, 0));
            if now.duration_since(slot.0) > UPLOAD_WINDOW {
                *slot = (now, 0);
            }
            if slot.1.saturating_add(cost) > UPLOAD_BUDGET_BYTES {
                return Err(format!(
                    "you have uploaded {} MB today, which is this server's daily limit",
                    UPLOAD_BUDGET_BYTES / (1024 * 1024)
                ));
            }
            slot.1 += cost;
        }
        Ok(())
    }

    /// Rows written before images had addresses hold the bytes themselves;
    /// moving them out at load is what makes every later snapshot small.
    async fn detach_inline_images(&self) {
        let detach = |img: Option<String>| {
            img.map(|i| match i.starts_with("data:") {
                true => self.media.store_data_url(&i).unwrap_or(i),
                false => i,
            })
        };
        let inline = |img: &Option<String>| img.as_deref().is_some_and(|i| i.starts_with("data:"));

        let profiles: Vec<Profile> = self
            .profiles
            .iter()
            .filter(|p| inline(&p.avatar) || inline(&p.banner))
            .map(|p| p.value().clone())
            .collect();
        for mut p in profiles {
            p.avatar = detach(p.avatar);
            p.banner = detach(p.banner);
            self.profiles.insert(p.pubkey.clone(), p.clone());
            persist(self.store.upsert_profile(&p).await, "profile image detach");
        }

        let guilds: Vec<Guild> = self
            .guilds
            .iter()
            .filter(|g| inline(&g.icon_image) || inline(&g.banner))
            .map(|g| g.value().clone())
            .collect();
        for mut g in guilds {
            g.icon_image = detach(g.icon_image);
            g.banner = detach(g.banner);
            self.guilds.insert(g.id, g.clone());
            persist(self.store.upsert_guild(&g).await, "guild image detach");
        }
    }

    /// Installs are the record, not the row: an uninstalled bot's old messages
    /// stop counting as a bot's, the same way its name stops being overridden.
    pub fn mark_bot_authors(&self, channel_id: Id, messages: &mut [Message]) {
        let Some(guild_id) = self.channel_guild(channel_id) else {
            return;
        };
        let bots: std::collections::HashSet<String> = self
            .guild_installs(guild_id)
            .into_iter()
            .map(|i| i.bot_pubkey)
            .collect();
        for m in messages {
            m.author_bot = bots.contains(&m.author.pubkey);
        }
    }

    fn is_installed_bot(&self, channel_id: Id, pubkey: &str) -> bool {
        self.channel_guild(channel_id)
            .is_some_and(|gid| self.bot_install(gid, pubkey).is_some())
    }

    fn attributed_author(&self, channel_id: Id, author: User) -> User {
        let Some(guild_id) = self.channel_guild(channel_id) else {
            return author;
        };
        match self.bot_install(guild_id, &author.pubkey) {
            Some(install) => User {
                username: install.name,
                ..author
            },
            None => author,
        }
    }

    async fn append_message(
        &self,
        channel_id: Id,
        author: User,
        content: String,
        image: Option<String>,
        image_metadata: Option<crate::protocol::ImageMetadata>,
        reply_to: Option<ReplyRef>,
    ) -> Result<Message, String> {
        self.append_message_with_id(MessageToAppend {
            id: Uuid::new_v4(),
            created_at: chrono::Utc::now(),
            channel_id,
            author,
            content,
            image,
            image_metadata,
            reply_to,
        })
        .await
    }

    async fn append_message_with_id(&self, input: MessageToAppend) -> Result<Message, String> {
        let MessageToAppend {
            id,
            created_at,
            channel_id,
            author,
            content,
            image,
            image_metadata,
            reply_to,
        } = input;
        if crate::protocol::mentions_name(&content, "everyone") {
            let guild = self.channel(channel_id).ok_or("unknown channel")?.guild_id;
            self.require_acting(guild, &author.pubkey, Permission::MentionEveryone)?;
        }
        let message = Message {
            event_notice: None,
            level_up: None,
            poll: None,
            image_metadata,
            attachment: None,
            pinned: false,
            id,
            channel_id,
            author_bot: self.is_installed_bot(channel_id, &author.pubkey),
            edited_at: None,
            author,
            content,
            image,
            reactions: Vec::new(),
            reply_to,
            created_at,
        };
        durable(self.store.insert_message(&message).await, "message insert")?;
        Ok(message)
    }

    pub async fn rename_user(&self, pubkey: &str, username: &str) -> Result<Vec<Member>, String> {
        let _write = self.durable_writes.lock().await;
        let user = User {
            pubkey: pubkey.to_string(),
            username: username.to_string(),
        };
        durable(self.store.rename_user(&user).await, "user rename")?;
        self.users.insert(pubkey.to_owned(), user);

        let mut changed = Vec::new();
        for entry in self.members.iter() {
            let Some(mut m) = entry.value().get_mut(pubkey) else {
                continue;
            };
            if m.bot || m.user.username == username {
                continue;
            }
            m.user.username = username.to_string();
            changed.push(m.clone());
        }
        Ok(changed)
    }

    pub fn mark_offline(&self, user_pubkey: &str) -> Vec<(Id, String)> {
        let mut affected = Vec::new();
        for entry in self.members.iter() {
            let guild_id = *entry.key();
            if let Some(mut m) = entry.value().get_mut(user_pubkey)
                && m.online
            {
                m.online = false;
                affected.push((guild_id, user_pubkey.to_string()));
            }
        }
        affected
    }

    pub fn voice_channel_guild(&self, channel_id: Id) -> Option<Id> {
        self.channels.get(&channel_id).and_then(|c| {
            matches!(c.kind, crate::protocol::ChannelKind::Voice).then_some(c.guild_id)
        })
    }

    pub fn update_voice_flags(
        &self,
        user_pubkey: &str,
        muted: bool,
        deafened: bool,
    ) -> Option<VoiceState> {
        let mut entry = self.voice_states.get_mut(user_pubkey)?;
        entry.muted = muted || deafened;
        entry.deafened = deafened;
        Some(entry.clone())
    }

    pub fn update_camera(&self, user_pubkey: &str, on: bool) -> Option<VoiceState> {
        let mut entry = self.voice_states.get_mut(user_pubkey)?;
        if entry.camera_on == on {
            return None;
        }
        entry.camera_on = on;
        Some(entry.clone())
    }

    pub fn update_speaking(&self, user_pubkey: &str, speaking: bool) -> Option<VoiceState> {
        let mut entry = self.voice_states.get_mut(user_pubkey)?;
        if entry.speaking == speaking {
            return None;
        }
        entry.speaking = speaking;
        Some(entry.clone())
    }

    pub fn channel(&self, channel_id: Id) -> Option<Channel> {
        self.channels.get(&channel_id).map(|c| c.clone())
    }

    pub fn hideable_channels_of(&self, guild_id: Id) -> Vec<Channel> {
        self.channels
            .iter()
            .filter(|c| c.guild_id == guild_id && c.kind.can_be_hidden())
            .map(|c| c.clone())
            .collect()
    }

    /// Who is sent a channel and who is in it (trap 30).
    pub fn can_see_channel(&self, pubkey: &str, channel: &Channel) -> bool {
        !channel.is_hidden() || self.can_enter_channel(pubkey, channel)
    }

    /// Who may join it. Whoever manages channels always can: someone has to
    /// be able to open it back up. Checked at the door only, like a role's grant.
    pub fn can_enter_channel(&self, pubkey: &str, channel: &Channel) -> bool {
        let Some(access) = &channel.access else {
            return true;
        };
        if access.users.iter().any(|u| u == pubkey) {
            return true;
        }
        if self
            .effective_permissions(channel.guild_id, pubkey)
            .contains(&Permission::ManageChannels)
        {
            return true;
        }
        let held: Vec<Id> = self
            .members
            .get(&channel.guild_id)
            .and_then(|m| m.get(pubkey).map(|m| m.roles.clone()))
            .unwrap_or_default();
        let level = if access.min_level.is_some() {
            self.leveling_of(channel.guild_id)
                .level_at(self.xp_of(channel.guild_id, pubkey))
        } else {
            0
        };
        access.admits(pubkey, &held, level)
    }

    /// What one person is shown of someone's voice state: inside a channel
    /// they cannot see, they are not in voice at all.
    /// Absent, not masked, for someone in a room the viewer cannot see: only
    /// people in a call have a state, so even a masked one would name them.
    pub fn voice_state_seen_by(&self, viewer: &str, vs: VoiceState) -> Option<VoiceState> {
        let hidden = vs
            .channel_id
            .and_then(|c| self.channel(c))
            .is_some_and(|c| !self.can_see_channel(viewer, &c));
        (!hidden).then(|| self.speaking_seen_by(viewer, vs))
    }

    /// Who is talking, and when, is the call's alone: the audio is encrypted,
    /// and the flag would otherwise tell the whole guild the shape of the talk.
    pub fn hears_speaking(&self, viewer: &str, vs: &VoiceState) -> bool {
        viewer == vs.user_pubkey
            || (vs.channel_id.is_some() && self.voice_channel_of(viewer) == vs.channel_id)
    }

    pub fn speaking_seen_by(&self, viewer: &str, mut vs: VoiceState) -> VoiceState {
        if vs.speaking && !self.hears_speaking(viewer, &vs) {
            vs.speaking = false;
        }
        vs
    }

    pub async fn set_channel_access(
        &self,
        channel_id: Id,
        access: Option<crate::protocol::ChannelAccess>,
        by_pubkey: &str,
    ) -> Result<Channel, String> {
        let _write = self.durable_writes.lock().await;
        let channel = self.channel(channel_id).ok_or("unknown channel")?;
        self.require_permission(channel.guild_id, by_pubkey, Permission::ManageChannels)?;
        if !channel.kind.can_be_hidden() {
            return Err("only voice channels and dividers can be hidden".into());
        }
        let access = access.map(crate::sanitize::access);
        let updated = {
            let mut entry = self
                .channels
                .get(&channel_id)
                .map(|c| c.clone())
                .ok_or("unknown channel")?;
            entry.access = access;
            entry.clone()
        };
        durable(self.store.upsert_channel(&updated).await, "channel access")?;
        self.channels.insert(channel_id, updated.clone());
        Ok(updated)
    }

    pub fn voice_members_in(&self, channel_id: Id) -> Vec<String> {
        self.voice_states
            .iter()
            .filter(|v| v.channel_id == Some(channel_id))
            .map(|v| v.user_pubkey.clone())
            .collect()
    }

    pub fn voice_channel_of(&self, user_pubkey: &str) -> Option<Id> {
        self.voice_states
            .get(user_pubkey)
            .and_then(|v| v.channel_id)
    }

    pub fn bot_install(&self, guild_id: Id, bot_pubkey: &str) -> Option<BotInstall> {
        self.bot_installs
            .get(bot_pubkey)
            .and_then(|g| g.get(&guild_id).map(|i| i.clone()))
    }

    pub fn bot_guilds(&self, bot_pubkey: &str) -> Vec<BotInstall> {
        self.bot_installs
            .get(bot_pubkey)
            .map(|g| g.iter().map(|e| e.value().clone()).collect())
            .unwrap_or_default()
    }

    pub fn guild_installs(&self, guild_id: Id) -> Vec<BotInstall> {
        self.bot_installs
            .iter()
            .filter_map(|e| e.value().get(&guild_id).map(|i| i.clone()))
            .collect()
    }

    #[allow(clippy::too_many_arguments)]
    pub async fn install_bot(
        &self,
        guild_id: Id,
        bot_pubkey: &str,
        name: &str,
        permissions: Vec<Permission>,
        intents: Vec<Intent>,
        manifest: Option<String>,
        by_pubkey: &str,
    ) -> Result<(BotInstall, crate::store::Seat), String> {
        let app = match manifest {
            Some(event) => Some(self.verified_manifest_for(bot_pubkey, &event)?),
            None => None,
        };
        if let Some(app) = &app {
            if let Some(p) = permissions
                .iter()
                .find(|p| !app.manifest.permissions.contains(p))
            {
                return Err(format!("the app's manifest does not ask for {p:?}"));
            }
            if let Some(i) = intents.iter().find(|i| !app.manifest.intents.contains(i)) {
                return Err(format!("the app's manifest does not ask for {i:?}"));
            }
        }
        let _write = self.durable_writes.lock().await;
        self.require_permission(guild_id, by_pubkey, Permission::ManageGuild)?;
        crate::server_apps::may_install(self, bot_pubkey, by_pubkey)?;
        if let Some(curator) = self.blocked_by(guild_id, bot_pubkey) {
            return Err(format!(
                "that app is on a blocklist this guild follows (curated by {})",
                &curator[..12]
            ));
        }
        if !crate::protocol::is_canonical_pubkey(bot_pubkey) {
            return Err("a bot's key is 64 lowercase hex characters".into());
        }
        if bot_pubkey == by_pubkey {
            return Err("a bot must have its own identity, distinct from yours".into());
        }
        let current = self.bot_install(guild_id, bot_pubkey);
        if current.is_none() && self.guild_installs(guild_id).len() >= MAX_GUILD_INSTALLS {
            return Err(format!(
                "a guild installs at most {MAX_GUILD_INSTALLS} apps"
            ));
        }
        if self
            .members
            .get(&guild_id)
            .and_then(|g| g.get(bot_pubkey).map(|m| !m.bot))
            .unwrap_or(false)
        {
            return Err("that key belongs to a member of this guild, not an app".into());
        }
        if let Some(bad) = permissions
            .iter()
            .find(|p| !Permission::BOT_INSTALLABLE.contains(p))
        {
            return Err(format!(
                "{} isn't grantable to bots",
                serde_variant_name(*bad)
            ));
        }
        self.may_grant_to_bot(guild_id, by_pubkey, &permissions)?;
        let name = {
            let n = crate::protocol::sanitize_line(name, 32);
            match (&app, n.is_empty()) {
                (_, false) => n,
                (Some(app), true) => app.manifest.name.clone(),
                (None, true) => "Bot".to_string(),
            }
        };
        let install = BotInstall {
            guild_id,
            bot_pubkey: bot_pubkey.to_string(),
            name: name.clone(),
            permissions: unique(permissions),
            intents: unique(intents),
            may_call: current
                .as_ref()
                .map(|i| i.may_call.clone())
                .unwrap_or_default(),
            app: app.as_ref().map(|a| a.manifest.clone()),
            pending: None,
            access: current
                .as_ref()
                .map(|i| i.access.clone())
                .unwrap_or_default(),
            look: current.map(|i| i.look).unwrap_or_default(),
        };
        let seat = self.seat_for(&install);
        durable(self.store.install_bot(&install, &seat).await, "bot install")?;
        self.bot_installs
            .entry(bot_pubkey.to_string())
            .or_default()
            .insert(guild_id, install.clone());
        let seat = self.apply_seat(&install, seat);
        Ok((install, seat))
    }

    pub async fn uninstall_bot(
        &self,
        guild_id: Id,
        bot_pubkey: &str,
        by_pubkey: &str,
    ) -> Result<crate::store::Seat, String> {
        let _write = self.durable_writes.lock().await;
        self.require_permission(guild_id, by_pubkey, Permission::ManageGuild)?;
        self.remove_install(guild_id, bot_pubkey).await
    }

    /// The operator's server-wide ban: no guild permission is asked for.
    pub async fn evict_app(
        &self,
        guild_id: Id,
        bot_pubkey: &str,
    ) -> Result<crate::store::Seat, String> {
        let _write = self.durable_writes.lock().await;
        self.remove_install(guild_id, bot_pubkey).await
    }

    /// Callers hold `durable_writes`.
    async fn remove_install(
        &self,
        guild_id: Id,
        bot_pubkey: &str,
    ) -> Result<crate::store::Seat, String> {
        // A person leaves only through kick or ban, which hold the moderation guard.
        self.bot_install(guild_id, bot_pubkey)
            .ok_or("that bot isn't installed here")?;
        durable(
            self.store.uninstall_bot(guild_id, bot_pubkey).await,
            "bot uninstall",
        )?;
        // An app allowed to call this one must not regain that if it returns.
        for mut other in self.guild_installs(guild_id) {
            if other.may_call.iter().any(|k| k == bot_pubkey) {
                other.may_call.retain(|k| k != bot_pubkey);
                if self.store.upsert_bot_install(&other).await.is_ok() {
                    self.bot_installs
                        .entry(other.bot_pubkey.clone())
                        .or_default()
                        .insert(guild_id, other);
                }
            }
        }
        let now_empty = if let Some(g) = self.bot_installs.get(bot_pubkey) {
            g.remove(&guild_id);
            g.is_empty()
        } else {
            false
        };
        if now_empty {
            self.bot_installs.remove(bot_pubkey);
            self.forget_unused_commands(bot_pubkey);
        }
        let seated = self
            .members
            .get(&guild_id)
            .is_some_and(|gm| gm.remove_if(bot_pubkey, |_, m| m.bot).is_some());
        Ok(if seated {
            crate::store::Seat::Vacated(self.end_call_in(guild_id, bot_pubkey))
        } else {
            crate::store::Seat::Unchanged
        })
    }

    pub fn snapshot_for_bot(&self, bot: &User) -> ServerMessage {
        let installs = self.bot_guilds(&bot.pubkey);
        let my_guild_ids: Vec<Id> = installs.iter().map(|i| i.guild_id).collect();

        for gid in &my_guild_ids {
            if let Some(gm) = self.members.get(gid)
                && let Some(mut m) = gm.get_mut(&bot.pubkey)
            {
                m.online = true;
            }
        }

        let guilds: Vec<Guild> = my_guild_ids
            .iter()
            .filter_map(|id| self.guilds.get(id).map(|g| g.clone()))
            .collect();
        let mut channels: Vec<Channel> = self
            .channels
            .iter()
            .filter(|c| my_guild_ids.contains(&c.guild_id))
            .map(|c| c.clone())
            .collect();
        channels.retain(|c| self.can_see_channel(&bot.pubkey, c));
        let mut members: Vec<Member> = Vec::new();
        for install in &installs {
            if !install.has_intent(Intent::Members) {
                continue;
            }
            if let Some(gm) = self.members.get(&install.guild_id) {
                for m in gm.iter() {
                    members.push(self.stamp_xp(m.value().clone()));
                }
            }
        }

        ServerMessage::Ready {
            chat_tools: false,
            polls: false,
            events: false,
            image_previews: false,
            progressive_image_uploads: false,
            media_token_refresh: true,
            mobile_presence_updates: true,
            user: bot.clone(),
            guilds,
            channels,
            members,
            voice_states: Vec::new(),
            catalog: Vec::new(),
            catalog_total: None,
            // Its own only: an agent compares it against the look it means to wear.
            profiles: self.profiles_of(&std::collections::HashSet::from([bot.pubkey.as_str()])),
            // Roles never apply to a bot connection, and operators are never
            // bots: sending either would leak a guild's structure to it.
            roles: Vec::new(),
            emojis: Vec::new(),
            sounds: Vec::new(),
            activities: Vec::new(),
            bot_commands: Vec::new(),
            operator: false,
            default_guild: None,
            server: Default::default(),
            latest_messages: Default::default(),
        }
    }
}

pub fn masked_voice_state(vs: VoiceState) -> VoiceState {
    VoiceState {
        channel_id: None,
        muted: false,
        deafened: false,
        speaking: false,
        camera_on: false,
        screen_sharing: false,
        screen_watching: Vec::new(),
        camera_watching: Vec::new(),
        ..vs
    }
}

struct GuildTemplate {
    channels: Vec<(&'static str, crate::protocol::ChannelKind, bool)>,
    roles: Vec<(&'static str, Vec<Permission>)>,
    visibility: crate::protocol::GuildVisibility,
    join_gate: crate::protocol::JoinGate,
}

impl GuildTemplate {
    fn resolve(template: Option<&str>) -> GuildTemplate {
        use crate::protocol::ChannelKind::{Text, Voice};
        use crate::protocol::GuildVisibility::{Private, Public};
        use crate::protocol::JoinGate;
        use crate::protocol::Permission::*;
        match template {
            Some("foss") => GuildTemplate {
                channels: vec![
                    ("announcements", Text, true),
                    ("general", Text, false),
                    ("dev", Text, false),
                    ("support", Text, false),
                    ("Voice", Voice, false),
                ],
                roles: vec![
                    (
                        "Maintainer",
                        vec![
                            ManageChannels,
                            ManageMessages,
                            KickMembers,
                            BanMembers,
                            ManageRoles,
                            ManageGuild,
                        ],
                    ),
                    ("Contributor", vec![]),
                ],
                visibility: Public,
                join_gate: JoinGate::Open,
            },
            Some("community") => GuildTemplate {
                channels: vec![
                    ("rules", Text, true),
                    ("announcements", Text, true),
                    ("general", Text, false),
                    ("off-topic", Text, false),
                    ("Lounge", Voice, false),
                ],
                roles: vec![
                    (
                        "Admin",
                        vec![
                            ManageChannels,
                            ManageMessages,
                            KickMembers,
                            BanMembers,
                            ManageRoles,
                            ManageGuild,
                            CreateInvite,
                        ],
                    ),
                    ("Moderator", vec![ManageMessages, KickMembers, BanMembers]),
                ],
                visibility: Private,
                join_gate: JoinGate::Rules,
            },
            _ => GuildTemplate {
                channels: vec![("general", Text, false), ("General Voice", Voice, false)],
                roles: vec![],
                visibility: Public,
                join_gate: JoinGate::Open,
            },
        }
    }
}

fn sanitize_channel_name(raw: &str) -> Result<String, String> {
    crate::protocol::sanitize_name("channel", raw, 64)
}

pub(crate) fn random_invite_code() -> String {
    use rand::Rng;
    const ALPHABET: &[u8] = b"abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789";
    let mut rng = rand::rngs::OsRng;
    (0..12)
        .map(|_| ALPHABET[rng.gen_range(0..ALPHABET.len())] as char)
        .collect()
}

pub use crate::protocol::canonical_hex_color;

/// The read guard ends before the write. `match map.get(k)` keeps its guard
/// alive through every arm, and an insert there on the same key hangs the thread.
fn mark_if_off_cooldown(
    last_by_key: &DashMap<String, std::time::Instant>,
    key: &str,
    window: std::time::Duration,
) -> bool {
    let now = std::time::Instant::now();
    let still_cooling = last_by_key
        .get(key)
        .is_some_and(|last| now.duration_since(*last) < window);
    if still_cooling {
        return false;
    }
    last_by_key.insert(key.to_string(), now);
    true
}

fn serde_variant_name<T: serde::Serialize>(v: T) -> String {
    serde_json::to_string(&v)
        .unwrap_or_default()
        .trim_matches('"')
        .to_string()
}

fn role_permissions(permissions: Vec<Permission>) -> Vec<Permission> {
    unique(permissions.into_iter().filter(|p| p.on_roles()).collect())
}

fn unique<T: PartialEq>(items: Vec<T>) -> Vec<T> {
    let mut out: Vec<T> = Vec::with_capacity(items.len());
    for item in items {
        if !out.contains(&item) {
            out.push(item);
        }
    }
    out
}

fn guild_initials(name: &str) -> String {
    let initials: String = name
        .split_whitespace()
        .filter_map(|w| w.chars().next())
        .take(2)
        .collect::<String>()
        .to_uppercase();
    if initials.is_empty() {
        "?".into()
    } else {
        initials
    }
}

#[cfg(test)]
#[path = "image_upload_tests.rs"]
mod image_upload_tests;

#[cfg(test)]
mod cooldown_tests {
    use super::*;
    use std::time::Duration;

    #[tokio::test]
    async fn slowmode_reservation_only_consumes_the_window_after_commit() {
        let directory = std::env::temp_dir().join(format!("discordia-slowmode-{}", Id::new_v4()));
        let store = crate::store::Store::open_in(&directory).await.unwrap();
        let media = crate::media::MediaStore::open(
            directory.join("media"),
            crate::media::DEFAULT_MAX_BYTES,
        )
        .unwrap();
        let state = AppState::load_or_seed(store, media, Default::default())
            .await
            .unwrap();
        let channel_id = Id::new_v4();
        state.channels.insert(
            channel_id,
            Channel {
                id: channel_id,
                guild_id: Id::new_v4(),
                name: "images".into(),
                kind: crate::protocol::ChannelKind::Text,
                topic: None,
                read_only: false,
                user_limit: 0,
                slowmode_secs: 60,
                position: 0,
                access: None,
                divider: Default::default(),
                markdown: false,
            },
        );

        let abandoned = state.reserve_slowmode(channel_id, "alice").unwrap();
        assert_eq!(state.slowmode_remaining(channel_id, "alice"), Some(60));
        assert!(matches!(
            state.reserve_slowmode(channel_id, "alice"),
            Err(60)
        ));
        drop(abandoned);
        assert_eq!(state.slowmode_remaining(channel_id, "alice"), None);

        state
            .reserve_slowmode(channel_id, "alice")
            .unwrap()
            .commit();
        assert_eq!(state.slowmode_remaining(channel_id, "alice"), Some(60));
        drop(state);
        let _ = std::fs::remove_dir_all(directory);
    }

    #[test]
    fn hidden_voice_state_does_not_leak_watched_streams() {
        let state = VoiceState {
            user_pubkey: "viewer".into(),
            guild_id: Id::new_v4(),
            channel_id: Some(Id::new_v4()),
            muted: false,
            deafened: false,
            speaking: true,
            camera_on: false,
            screen_sharing: false,
            screen_watching: vec!["private-sharer".into()],
            camera_watching: Vec::new(),
        };
        let masked = masked_voice_state(state);
        assert!(masked.channel_id.is_none());
        assert!(masked.screen_watching.is_empty());
    }

    /// In a thread with a deadline: the regression this guards against is a
    /// hang, and a hung test is a red build with no name on it.
    #[test]
    fn the_first_award_after_the_cooldown_does_not_deadlock() {
        let (done, finished) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let map: DashMap<String, std::time::Instant> = DashMap::new();
            let window = Duration::from_millis(50);
            assert!(mark_if_off_cooldown(&map, "k", window), "first award");
            assert!(
                !mark_if_off_cooldown(&map, "k", window),
                "inside the window"
            );
            std::thread::sleep(Duration::from_millis(80));
            assert!(mark_if_off_cooldown(&map, "k", window), "window passed");
            assert!(!mark_if_off_cooldown(&map, "k", window), "inside again");
            done.send(()).unwrap();
        });
        finished
            .recv_timeout(Duration::from_secs(5))
            .expect("cooldown bookkeeping deadlocked");
    }
}
