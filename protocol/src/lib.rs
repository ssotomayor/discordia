use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

pub mod legacy;
pub mod media;
pub mod push;
pub mod rendezvous;

pub type Id = Uuid;

pub const MAX_IMAGE_BYTES: usize = 2 * 1024 * 1024;
pub const MAX_STICKER_SIDE: u32 = 160;
pub const MAX_GUILD_UPLOAD_BYTES: usize = 10_000_000;
pub const MAX_GUILD_UPLOAD_DATA_LEN: usize = MAX_GUILD_UPLOAD_BYTES.div_ceil(3) * 4 + 128;
/// `gromi_image_policy::MAX_OUTPUT_BYTES`, which the server asserts it equals.
pub const MAX_CHAT_PREVIEW_BYTES: usize = 2 * 1024 * 1024;
// A 10 MB original and its bounded base64 preview must fit in one SendMessage.
pub const MAX_CHAT_IMAGE_PREVIEW_DATA_LEN: usize = MAX_CHAT_PREVIEW_BYTES.div_ceil(3) * 4 + 128;
/// The largest gateway frame either side accepts.
pub const MAX_FRAME_BYTES: usize =
    MAX_GUILD_UPLOAD_DATA_LEN + MAX_CHAT_IMAGE_PREVIEW_DATA_LEN + 16_384;

/// The gateway's refusals a client reads back by their exact words.
pub mod gateway {
    pub const RATE_LIMITED: &str = "rate limited: slow down";
    /// What a client is told when the host stops the server under it, so it can
    /// name the reason instead of "connection closed".
    pub const HOST_STOPPED: &str = "the host stopped this server";
    /// Every refusal of a login that retrying cannot change. A client stops
    /// reconnecting on it instead of retrying forever.
    pub const IDENTIFY_REJECTED: &str = "identify rejected";
}

// Self-hosted SFUs cannot revoke a cached join grant when a member is removed.
pub const MEDIA_TOKEN_TTL: std::time::Duration = std::time::Duration::from_secs(10 * 60);

pub const GATEWAY_HEARTBEAT_INTERVAL: std::time::Duration = std::time::Duration::from_secs(5);
pub const GATEWAY_HEARTBEAT_TIMEOUT: std::time::Duration = std::time::Duration::from_secs(20);

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct User {
    pub pubkey: String,
    pub username: String,
}

pub const MAX_USERNAME_LEN: usize = 32;
/// Counted in bytes by the gateway, so a reply split to fit must count bytes too.
pub const MAX_MESSAGE_BYTES: usize = 2000;

/// Must stay idempotent: the server canonicalizes before verifying the
/// signature, and the bot SDK signs the canonicalized form.
pub fn canonical_username(raw: &str) -> String {
    let truncated = truncate_username(raw.trim());
    let trimmed = truncated.trim();
    if trimmed.is_empty() {
        "anonymous".to_string()
    } else {
        trimmed.to_string()
    }
}

/// Filtering before the cap, not after: otherwise a run of control characters
/// spends the whole budget and every name canonicalizes to `anonymous`.
pub fn truncate_username(raw: &str) -> String {
    raw.chars()
        .filter(|c| !unsafe_to_display(*c))
        .take(MAX_USERNAME_LEN)
        .collect()
}

/// U+2028/2029 are not `is_control` but a log line treats them as breaks; the
/// bidi overrides reorder the text around them, and natural RTL needs none.
pub fn unsafe_to_display(c: char) -> bool {
    c.is_control()
        || c == '\u{2028}'
        || c == '\u{2029}'
        || matches!(c, '\u{202A}'..='\u{202E}' | '\u{2066}'..='\u{2069}')
}

/// The address the client dialed is inside the login signature, so a nonce one
/// server hands out cannot be signed for it by a client that dialed another.
pub const IDENTIFY_DOMAIN: &str = "gromi-identify-v2";
/// What a Discordia client signs; a server accepts either.
pub const LEGACY_IDENTIFY_DOMAIN: &str = "discordia-identify-v2";

pub fn identify_payload(nonce: &str, origin: &str, pubkey: &str, username: &str) -> Vec<u8> {
    identify_payload_in(IDENTIFY_DOMAIN, nonce, origin, pubkey, username)
}

/// What to sign for the gateway that sent `Hello`: a Discordia one knows only the old domain.
pub fn identify_payload_for(
    gromi_gateway: bool,
    nonce: &str,
    origin: &str,
    pubkey: &str,
    username: &str,
) -> Vec<u8> {
    let domain = if gromi_gateway {
        IDENTIFY_DOMAIN
    } else {
        LEGACY_IDENTIFY_DOMAIN
    };
    identify_payload_in(domain, nonce, origin, pubkey, username)
}

/// Every payload a login signature may cover, the current one first.
pub fn identify_payloads(nonce: &str, origin: &str, pubkey: &str, username: &str) -> [Vec<u8>; 2] {
    [IDENTIFY_DOMAIN, LEGACY_IDENTIFY_DOMAIN]
        .map(|domain| identify_payload_in(domain, nonce, origin, pubkey, username))
}

fn identify_payload_in(
    domain: &str,
    nonce: &str,
    origin: &str,
    pubkey: &str,
    username: &str,
) -> Vec<u8> {
    format!("{domain}\n{nonce}\n{origin}\n{pubkey}\n{username}").into_bytes()
}

/// `host:port` with the host lowercased and the port made explicit, so every
/// spelling of one gateway URL yields the string the server listed for itself.
pub fn dial_origin(url: &str) -> Option<String> {
    let url = url::Url::parse(url).ok()?;
    let host = url.host_str()?.to_ascii_lowercase();
    let port = url.port_or_known_default()?;
    Some(format!("{host}:{port}"))
}

/// A bare `host` or `host:port` as an operator or a router would write it.
pub fn host_origin(raw: &str, default_port: u16) -> Option<String> {
    let raw = raw.trim();
    if raw.contains("://") {
        return dial_origin(raw);
    }
    let url = url::Url::parse(&format!("ws://{raw}")).ok()?;
    let host = url.host_str()?.to_ascii_lowercase();
    Some(format!("{host}:{}", url.port().unwrap_or(default_port)))
}

pub fn quic_origin(endpoint_id: &str) -> String {
    format!("quic:{}", endpoint_id.trim().to_ascii_lowercase())
}

pub const QUIC_SCHEME: &str = "quic://";

pub const GATEWAY_ALPN: &[u8] = b"gromi/gateway/1";
/// Still accepted by a gateway, so a Discordia client can reach a Gromi host.
pub const LEGACY_GATEWAY_ALPN: &[u8] = b"discordia/gateway/1";

/// What a host hands a friend: the key the connection is authenticated by, and
/// where to try it. An address may also be a relay URL for hole punching.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct QuicShare {
    pub key: String,
    pub addrs: Vec<String>,
}

pub fn format_quic_share(key: &str, addrs: &[String]) -> String {
    format!("{QUIC_SCHEME}{key}@{}", addrs.join(";"))
}

pub fn parse_quic_share(raw: &str) -> Option<QuicShare> {
    let trimmed = raw.trim();
    let (scheme, rest) = trimmed.split_at_checked(QUIC_SCHEME.len())?;
    if !scheme.eq_ignore_ascii_case(QUIC_SCHEME) {
        return None;
    }
    let (key, addrs) = rest.split_once('@').unwrap_or((rest, ""));
    let key = key.trim().to_ascii_lowercase();
    if key.is_empty() || !key.bytes().all(|b| b.is_ascii_alphanumeric()) {
        return None;
    }
    let addrs = addrs
        .split(';')
        .map(str::trim)
        .filter(|a| !a.is_empty())
        .map(str::to_string)
        .collect();
    Some(QuicShare { key, addrs })
}

/// An address on the far side of no NAT a friend cannot already see past.
pub fn is_private_ip(ip: std::net::IpAddr) -> bool {
    match ip {
        std::net::IpAddr::V4(v4) => {
            v4.is_private()
                || v4.is_loopback()
                || v4.is_link_local()
                || (v4.octets()[0] == 100 && (64..128).contains(&v4.octets()[1]))
        }
        std::net::IpAddr::V6(v6) => {
            v6.is_loopback()
                || (v6.segments()[0] & 0xfe00) == 0xfc00
                || (v6.segments()[0] & 0xffc0) == 0xfe80
        }
    }
}

/// `kind` only names the thing in the error, so the three callers keep the
/// wording they had.
pub fn sanitize_name(kind: &str, raw: &str, max_chars: usize) -> Result<String, String> {
    let filtered: String = raw.chars().filter(|c| !unsafe_to_display(*c)).collect();
    let name = filtered.trim();
    if name.is_empty() || name.chars().count() > max_chars {
        return Err(format!("{kind} name must be 1..={max_chars} chars"));
    }
    Ok(name.to_string())
}

/// Free text truncates where a name would be rejected: these fields are
/// optional and nobody is waiting on an error to fix them.
pub fn sanitize_line(raw: &str, max_chars: usize) -> String {
    cap(raw.chars().filter(|c| !unsafe_to_display(*c)), max_chars)
}

/// The bytes after `@` that spell `name`, plus any trailing punctuation, or
/// `None` when they spell something longer.
pub fn mention_len(after_at: &str, name: &str) -> Option<usize> {
    let head = after_at.get(..name.len())?;
    let tail = after_at[name.len()..].split(char::is_whitespace).next()?;
    (head.eq_ignore_ascii_case(name) && tail.chars().all(|c| c.is_ascii_punctuation()))
        .then_some(name.len() + tail.len())
}

/// Whether `content` mentions `name` as a word of its own, not inside an address.
pub fn mentions_name(content: &str, name: &str) -> bool {
    content.match_indices('@').any(|(i, _)| {
        content[..i]
            .chars()
            .next_back()
            .is_none_or(char::is_whitespace)
            && mention_len(&content[i + 1..], name).is_some()
    })
}

pub const MAX_BIO_CHARS: usize = 280;

/// A bio, a description and a set of rules are written in a `textarea`, so the
/// newline is the one control character they are allowed to keep.
pub fn sanitize_paragraph(raw: &str, max_chars: usize) -> String {
    cap(
        raw.chars().filter(|c| *c == '\n' || !unsafe_to_display(*c)),
        max_chars,
    )
}

/// Trimmed before the cap and not only after, or a leading blank line long
/// enough spends the budget the real text needed and the field comes back empty.
fn cap(kept: impl Iterator<Item = char>, max_chars: usize) -> String {
    kept.collect::<String>()
        .trim()
        .chars()
        .take(max_chars)
        .collect::<String>()
        .trim()
        .to_string()
}

#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum GuildVisibility {
    #[default]
    Public,
    Private,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct Guild {
    pub id: Id,
    pub name: String,
    pub icon: Option<String>,
    #[serde(default)]
    pub owner_pubkey: String,
    #[serde(default)]
    pub accent: Option<String>,
    #[serde(default)]
    pub visibility: GuildVisibility,
    #[serde(default)]
    pub description: Option<String>,
    #[serde(default)]
    pub icon_image: Option<String>,
    #[serde(default)]
    pub banner: Option<String>,
    #[serde(default)]
    pub retention_days: Option<u32>,
    #[serde(default)]
    pub join_gate: JoinGate,
    #[serde(default)]
    pub rules: Option<String>,
    #[serde(default)]
    pub panic_mode: bool,
    #[serde(default)]
    pub leveling: Leveling,
}

#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum JoinGate {
    #[default]
    Open,
    Rules,
    Pow,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct AuditEntry {
    pub at_ms: i64,
    pub actor_pubkey: String,
    pub action: String,
    #[serde(default)]
    pub target: String,
    #[serde(default)]
    pub detail: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct GuildSummary {
    pub id: Id,
    pub name: String,
    pub icon: Option<String>,
    pub member_count: u32,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum ChannelKind {
    Text,
    Voice,
    /// Drawn and ordered exactly as a `Divider`; it once separated a voice list of its own.
    Category,
    /// A titled separator: no messages, no call.
    Divider,
}

/// How a `Category` or `Divider` draws its name; nothing else reads it.
#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum DividerStyle {
    /// The name, then a rule to the edge.
    #[default]
    Title,
    /// A rule with the name in the middle.
    Centered,
}

impl ChannelKind {
    pub fn is_divider(self) -> bool {
        matches!(self, ChannelKind::Category | ChannelKind::Divider)
    }

    /// Text is left out: hiding it would also have to gate its history, pins and search.
    pub fn can_be_hidden(self) -> bool {
        self == ChannelKind::Voice || self.is_divider()
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct Channel {
    pub id: Id,
    pub guild_id: Id,
    pub name: String,
    pub kind: ChannelKind,
    pub topic: Option<String>,
    #[serde(default)]
    pub read_only: bool,
    #[serde(default)]
    pub slowmode_secs: u32,
    /// Maximum voice occupants. Zero means unlimited.
    #[serde(default)]
    pub user_limit: u16,
    #[serde(default)]
    pub position: u32,
    /// `None` is everyone. Only `ChannelKind::can_be_hidden` kinds carry one.
    #[serde(default)]
    pub access: Option<ChannelAccess>,
    #[serde(default)]
    pub divider: DividerStyle,
    /// Text only: messages render as full markdown, not just bold, italic and underline.
    #[serde(default)]
    pub markdown: bool,
}

/// An allowlist: these roles and these people may join the channel, besides
/// whoever can manage channels. Hidden, everyone else is never sent it.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
pub struct ChannelAccess {
    #[serde(default)]
    pub roles: Vec<Id>,
    #[serde(default)]
    pub users: Vec<String>,
    /// Voice only: everyone sees the channel and who is in it; the list gates
    /// joining alone.
    #[serde(default)]
    pub visible: bool,
    /// With `visible`: reaching this `Leveling::level_at` also lets one in.
    /// Never on a hidden channel, whose sight would then move with every point.
    #[serde(default)]
    pub min_level: Option<u32>,
}

impl ChannelAccess {
    /// Whoever manages channels is let in as well; that is the caller's to add.
    pub fn admits(&self, pubkey: &str, roles: &[Id], level: u32) -> bool {
        self.users.iter().any(|u| u == pubkey)
            || self.roles.iter().any(|r| roles.contains(r))
            || (self.visible && self.min_level.is_some_and(|m| level >= m))
    }
}

impl Channel {
    /// Kept from those it does not admit, occupants included (trap 30).
    pub fn is_hidden(&self) -> bool {
        self.access.as_ref().is_some_and(|a| !a.visible)
    }
}

pub const MAX_ACCESS_ROLES: usize = 50;
pub const MAX_ACCESS_USERS: usize = 200;

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Hash)]
#[serde(rename_all = "snake_case")]
pub enum MediaTokenKind {
    Screen,
    ScreenAudio,
    ScreenVideo,
    ScreenViewer,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct Member {
    pub user: User,
    pub guild_id: Id,
    pub online: bool,
    #[serde(default)]
    pub mobile: bool,
    #[serde(default)]
    pub bot: bool,
    #[serde(default)]
    pub roles: Vec<Id>,
    #[serde(default)]
    pub xp: u64,
    /// This guild's dressing over the profile, which is one per key for the
    /// whole host. Only an installed app's row carries one, copied from its install.
    #[serde(default)]
    pub look: GuildLook,
    /// An installed app's self-declared disclosure, copied from the manifest
    /// its install pinned, so every member sees it is an LLM and where text goes.
    #[serde(default)]
    pub agent: Option<AgentInfo>,
    /// An app's channel scope here (`AppAccess::channels`), so members can
    /// tell which channels an agent reads. `None` is every one it can see.
    #[serde(default)]
    pub reads: Option<Vec<Id>>,
}

/// Each `None` shows the profile's own.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, Default)]
pub struct GuildLook {
    #[serde(default)]
    pub avatar: Option<String>,
    #[serde(default)]
    pub banner: Option<String>,
    #[serde(default)]
    pub bio: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, Default)]
pub struct Profile {
    pub pubkey: String,
    #[serde(default)]
    pub avatar: Option<String>,
    #[serde(default)]
    pub banner: Option<String>,
    #[serde(default)]
    pub bio: Option<String>,
    #[serde(default)]
    pub status: Option<String>,
    #[serde(default)]
    pub custom_status: Option<String>,
    /// Hides the crown only: clients still need `Guild::owner_pubkey` to know
    /// who holds the guild's permissions.
    #[serde(default)]
    pub hide_guild_owner: bool,
    #[serde(default)]
    pub hide_operator: bool,
    /// Stamped by the server on the way out, false while `hide_operator` is
    /// set, so a hidden operator is not one on the wire either.
    #[serde(default)]
    pub operator: bool,
    /// Milliseconds by the editing device's clock. A server keeps the newest,
    /// so a second device connecting with a stale copy cannot put it back.
    #[serde(default)]
    pub updated_at: i64,
}

/// A named rank, worn from `xp` until the next tier begins. Guild managers
/// write these; an empty list means levels are drawn as plain `Lv N`.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct LevelTier {
    pub xp: u64,
    pub name: String,
    #[serde(default)]
    pub color: Option<String>,
    /// A character, or a guild emoji's `:code:`; drawn beside a member's name
    /// in place of the rank's name, so every rank has one.
    #[serde(default = "default_tier_emoji")]
    pub emoji: String,
}

pub const DEFAULT_TIER_EMOJI: &str = "🏅";

fn default_tier_emoji() -> String {
    DEFAULT_TIER_EMOJI.to_string()
}

#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum MemberSort {
    /// Alphabetical inside each presence group. What every guild had before
    /// this was configurable, so it stays the default.
    #[default]
    Name,
    /// Most experienced first, ties broken alphabetically.
    Level,
    /// Online members grouped under their highest role, in the guild's role
    /// order; members with no role follow, then everyone offline.
    Role,
    /// Online members grouped under their rank, highest first; members below
    /// the first rank follow, then everyone offline.
    Rank,
}

/// How a guild turns activity into experience, and what it calls the result.
///
/// Defaults reproduce the behaviour every guild had before any of it was
/// settable: a point per message, one a minute, everywhere, unnamed.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct Leveling {
    #[serde(default = "yes")]
    pub enabled: bool,
    #[serde(default = "one")]
    pub per_message: u32,
    #[serde(default)]
    pub per_reaction: u32,
    #[serde(default)]
    pub per_voice_minute: u32,
    /// Seconds between two awards for the same person. Voice is exempt: its
    /// tick is a minute wide already, so a cooldown could only cancel it.
    #[serde(default = "sixty")]
    pub cooldown_secs: u32,
    /// Empty means every channel earns. Otherwise only these do.
    #[serde(default)]
    pub channels: Vec<Id>,
    /// Ascending by `xp`. `sanitize_leveling` is what guarantees that, so
    /// `tier_at` may assume it.
    #[serde(default)]
    pub tiers: Vec<LevelTier>,
    #[serde(default)]
    pub member_sort: MemberSort,
    #[serde(default)]
    pub level_up_post: LevelUpPost,
    /// `{user}`, `{level}` and `{rank}` are filled in by `level_up_text`.
    #[serde(default = "default_level_up_message")]
    pub level_up_message: String,
}

/// Where a guild announces that someone reached a new level.
#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(tag = "type", content = "value", rename_all = "snake_case")]
pub enum LevelUpPost {
    #[default]
    Off,
    /// The text channel the point was earned in. A voice minute has none, so
    /// it goes to the guild's first text channel, as a gone `Channel` does.
    Earned,
    Channel(Id),
}

pub const DEFAULT_LEVEL_UP_MESSAGE: &str = "Congratulations {user}, you've reached level {level}!";
pub const MAX_LEVEL_UP_MESSAGE: usize = 200;

fn default_level_up_message() -> String {
    DEFAULT_LEVEL_UP_MESSAGE.to_string()
}

fn yes() -> bool {
    true
}
fn one() -> u32 {
    1
}
fn sixty() -> u32 {
    60
}

impl Default for Leveling {
    fn default() -> Self {
        Self {
            enabled: true,
            per_message: 1,
            per_reaction: 0,
            per_voice_minute: 0,
            cooldown_secs: 60,
            channels: Vec::new(),
            tiers: Vec::new(),
            member_sort: MemberSort::Name,
            level_up_post: LevelUpPost::Off,
            level_up_message: default_level_up_message(),
        }
    }
}

/// A hand-made change to a member's guild XP. `Add` is applied by the server,
/// so two quick adjustments from one bot cannot overwrite each other.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", content = "value", rename_all = "snake_case")]
pub enum XpChange {
    Set(u64),
    Add(i64),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum XpAction {
    Message,
    Reaction,
    VoiceMinute,
}

pub const MAX_TIERS: usize = 20;
/// Also the leveling allowlist's cap: it names this guild's channels.
pub const MAX_CHANNELS_PER_GUILD: usize = 200;
pub const MAX_TIER_NAME: usize = 24;
/// Room for `:` + the longest shortcode + `:`, or a long ZWJ sequence.
pub const MAX_TIER_EMOJI: usize = 40;
/// A hundred a message is already absurd; the cap only stops a typo turning
/// one message into a number the level curve walks for a very long time.
pub const MAX_XP_PER_ACTION: u32 = 100;
pub const MAX_XP_COOLDOWN: u32 = 3600;

impl Leveling {
    pub fn amount_for(&self, action: XpAction) -> u32 {
        match action {
            XpAction::Message => self.per_message,
            XpAction::Reaction => self.per_reaction,
            XpAction::VoiceMinute => self.per_voice_minute,
        }
    }

    /// An empty allowlist earns everywhere; a non-empty one earns nowhere else.
    pub fn channel_earns(&self, channel_id: Id) -> bool {
        self.channels.is_empty() || self.channels.contains(&channel_id)
    }

    /// The highest tier reached at `xp`. Assumes the ascending order that
    /// `sanitize_leveling` imposes.
    pub fn tier_at(&self, xp: u64) -> Option<&LevelTier> {
        self.tiers.iter().rev().find(|t| xp >= t.xp)
    }

    /// A guild with ranks announces its own ladder; the level curve would post
    /// at numbers that mean nothing there.
    pub fn is_level_up(&self, old_xp: u64, new_xp: u64) -> bool {
        if self.tiers.is_empty() {
            level_progress(new_xp).0 > level_progress(old_xp).0
        } else {
            self.tier_at(new_xp).map(|t| t.xp) > self.tier_at(old_xp).map(|t| t.xp)
        }
    }

    /// What to draw beside a name: the tier if one is reached, else `Lv N`.
    pub fn label_at(&self, xp: u64) -> String {
        match self.tier_at(xp) {
            Some(tier) => tier.name.clone(),
            None => format!("Lv{}", level_progress(xp).0),
        }
    }

    /// The guild's own number: with ranks, how many are reached, since the UI
    /// there shows ranks and the only `Lv` on screen is the cross-server one.
    pub fn level_at(&self, xp: u64) -> u32 {
        if self.tiers.is_empty() {
            level_progress(xp).0
        } else {
            self.tiers.iter().filter(|t| xp >= t.xp).count() as u32
        }
    }

    /// One pass, so a name that spells `{level}` stays a name. `{user}` is an
    /// `@` mention, which is what pings the person.
    pub fn level_up_text(&self, username: &str, xp: u64) -> String {
        let mut out = String::with_capacity(self.level_up_message.len() + username.len());
        let mut rest = self.level_up_message.as_str();
        while let Some(open) = rest.find('{') {
            out.push_str(&rest[..open]);
            rest = &rest[open..];
            let Some(word) = ["{user}", "{level}", "{rankEmoji}", "{rank}"]
                .into_iter()
                .find(|w| rest.starts_with(w))
            else {
                out.push('{');
                rest = &rest[1..];
                continue;
            };
            match word {
                "{user}" => {
                    out.push('@');
                    out.push_str(username);
                }
                "{level}" => out.push_str(&self.level_at(xp).to_string()),
                "{rankEmoji}" => {
                    if let Some(tier) = self.tier_at(xp) {
                        out.push_str(&tier.emoji);
                    }
                }
                _ => out.push_str(&self.label_at(xp)),
            }
            rest = &rest[word.len()..];
        }
        out.push_str(rest);
        out
    }
}

/// The gateway's filter, and the same one a row coming back from disk gets.
/// Sorting here rather than at every read is what lets `tier_at` walk backwards.
pub fn sanitize_leveling(mut raw: Leveling) -> Leveling {
    raw.per_message = raw.per_message.min(MAX_XP_PER_ACTION);
    raw.per_reaction = raw.per_reaction.min(MAX_XP_PER_ACTION);
    raw.per_voice_minute = raw.per_voice_minute.min(MAX_XP_PER_ACTION);
    raw.cooldown_secs = raw.cooldown_secs.min(MAX_XP_COOLDOWN);
    raw.channels.sort_unstable();
    raw.channels.dedup();
    raw.channels.truncate(MAX_CHANNELS_PER_GUILD);

    let mut tiers: Vec<LevelTier> = raw
        .tiers
        .into_iter()
        .filter_map(|t| {
            let name = sanitize_line(&t.name, MAX_TIER_NAME);
            (!name.is_empty()).then_some(LevelTier {
                xp: t.xp,
                name,
                color: t.color.as_deref().and_then(canonical_hex_color),
                emoji: Some(sanitize_line(t.emoji.trim(), MAX_TIER_EMOJI))
                    .filter(|e| !e.is_empty())
                    .unwrap_or_else(default_tier_emoji),
            })
        })
        .collect();
    tiers.sort_by_key(|t| t.xp);
    // One rank per threshold: two names at the same number is a tie nothing
    // downstream can break, and the later one silently never showed.
    tiers.dedup_by_key(|t| t.xp);
    tiers.truncate(MAX_TIERS);
    raw.tiers = tiers;
    raw.level_up_message = Some(sanitize_line(&raw.level_up_message, MAX_LEVEL_UP_MESSAGE))
        .filter(|m| !m.is_empty())
        .unwrap_or_else(default_level_up_message);
    raw
}

/// `#rgb` or `#rrggbb`. The one definition: a role colour, a guild accent and a
/// tier colour are all drawn by the same CSS and must all mean the same thing.
pub fn is_hex_color(s: &str) -> bool {
    let Some(hex) = s.strip_prefix('#') else {
        return false;
    };
    (hex.len() == 3 || hex.len() == 6) && hex.chars().all(|c| c.is_ascii_hexdigit())
}

/// What gets stored: validating a trimmed copy and keeping the original let
/// megabytes of padding ride along on a valid colour.
pub fn canonical_hex_color(raw: &str) -> Option<String> {
    let trimmed = raw.trim();
    is_hex_color(trimmed).then(|| trimmed.to_string())
}

/// What someone is doing right now. Never persisted and never written to the
/// database: it lives in server memory for exactly as long as the socket does.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct Activity {
    #[serde(default)]
    pub image: Option<String>,
    #[serde(default)]
    pub kind: ActivityKind,
    pub name: String,
    #[serde(default)]
    pub details: Option<String>,
    #[serde(default)]
    pub state: Option<String>,
    #[serde(default)]
    pub started_ms: Option<i64>,
}

#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum ActivityKind {
    #[default]
    Playing,
    Listening,
    Watching,
    Competing,
}

impl ActivityKind {
    pub fn verb(&self) -> &'static str {
        match self {
            ActivityKind::Playing => "Playing",
            ActivityKind::Listening => "Listening to",
            ActivityKind::Watching => "Watching",
            ActivityKind::Competing => "Competing in",
        }
    }
}

/// An activity with its owner. `None` is how a stop is spelled, so the wire
/// carries a clear as explicitly as it carries a start.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct UserActivity {
    pub pubkey: String,
    #[serde(default)]
    pub activity: Option<Activity>,
}

pub const MAX_ACTIVITY_NAME: usize = 128;
pub const MAX_ACTIVITY_TEXT: usize = 128;

/// The gateway's filter for one, mirroring what `sanitize_line` does for every
/// other free-text field. An unnameable activity is dropped, not renamed.
pub fn sanitize_activity(raw: Activity) -> Option<Activity> {
    let name = sanitize_line(&raw.name, MAX_ACTIVITY_NAME);
    if name.is_empty() {
        return None;
    }
    let text = |v: Option<String>| {
        v.map(|t| sanitize_line(&t, MAX_ACTIVITY_TEXT))
            .filter(|t| !t.is_empty())
    };
    Some(Activity {
        image: raw
            .image
            .filter(|image| image.len() <= 96_000 && image.starts_with("data:image/png;base64,")),
        kind: raw.kind,
        name,
        details: text(raw.details),
        state: text(raw.state),
        started_ms: raw.started_ms.filter(|ms| *ms > 0),
    })
}

/// The presences a client can draw; the server refuses anything else so no
/// member can wear a status nobody's screen knows how to show.
pub const PRESENCES: [&str; 4] = ["online", "away", "dnd", "offline"];

/// An x-only BIP-340 key as every pubkey field carries it.
pub fn is_pubkey_hex(s: &str) -> bool {
    s.len() == 64 && s.bytes().all(|b| b.is_ascii_hexdigit())
}

/// The one spelling a key may log in under. Bans, session caps and blocklists
/// compare strings, so another spelling of one key was another person to them.
pub fn is_canonical_pubkey(s: &str) -> bool {
    is_pubkey_hex(s) && !s.bytes().any(|b| b.is_ascii_uppercase())
}

pub fn level_progress(xp: u64) -> (u32, u64, u64) {
    // Level L starts at 5 * L * (L - 1). Widen before solving for L.
    let level = (1 + u128::from(xp) * 4 / 5).isqrt().div_ceil(2) as u32;
    let base = 5 * u64::from(level) * u64::from(level - 1);
    (level, xp - base, u64::from(level) * 10)
}

#[cfg(test)]
mod level_tests {
    use super::level_progress;

    #[test]
    fn level_curve_handles_extremes_and_exact_boundaries() {
        for xp in [0, 9, 10, 29, 30, 1_000_000_000, i64::MAX as u64, u64::MAX] {
            let (level, into, span) = level_progress(xp);
            let base = 5 * u128::from(level) * u128::from(level - 1);
            assert_eq!(base + u128::from(into), u128::from(xp));
            assert!(into < span);
        }
        for level in [2_u32, 3, 50, 1_000, 1_000_000, 1_000_000_000] {
            let base = 5 * u64::from(level) * u64::from(level - 1);
            assert_eq!(level_progress(base).0, level);
            assert_eq!(level_progress(base - 1).0, level - 1);
        }
    }

    #[test]
    fn level_curve() {
        assert_eq!(level_progress(0), (1, 0, 10));
        assert_eq!(level_progress(9), (1, 9, 10));
        assert_eq!(level_progress(10), (2, 0, 20));
        assert_eq!(level_progress(29), (2, 19, 20));
        assert_eq!(level_progress(30), (3, 0, 30));
        let mut last = 0;
        for xp in 0..1000 {
            let l = level_progress(xp).0;
            assert!(l >= last);
            last = l;
        }
    }
}

#[cfg(test)]
mod username_tests {
    use super::{MAX_USERNAME_LEN, canonical_username, truncate_username, unsafe_to_display};

    #[test]
    fn canonicalising_is_idempotent() {
        for raw in [
            "alice",
            "  bob  ",
            "",
            "   ",
            &"a".repeat(33),
            &"a".repeat(200),
            &format!("{} b", "a".repeat(31)),
            &format!("{}   tail", "x".repeat(30)),
            "🙂🙂🙂",
            &"🙂".repeat(40),
        ] {
            let once = canonical_username(raw);
            let twice = canonical_username(&once);
            assert_eq!(once, twice, "not idempotent for {raw:?}");
        }
    }

    #[test]
    fn canonical_output_is_always_wire_legal() {
        for raw in [
            "",
            "   ",
            "alice",
            &"a".repeat(99),
            &"🙂".repeat(99),
            "a\u{0}\u{2028}b",
            "a\u{202E}b\u{2069}c",
        ] {
            let out = canonical_username(raw);
            assert!(!out.is_empty(), "never empty (would be unnamed on screen)");
            assert_eq!(out.trim(), out, "no surrounding whitespace survives");
            assert!(
                out.chars().count() <= MAX_USERNAME_LEN,
                "counted in chars, not bytes — {out:?}"
            );
            assert!(
                !out.chars().any(unsafe_to_display),
                "a break or a reordering survived: {out:?}"
            );
        }
    }

    #[test]
    fn a_name_cannot_forge_a_log_line() {
        let forged = "alice\nINFO identified user=admin pubkey=deadbeef";
        let clean = canonical_username(forged);
        assert!(!clean.contains('\n'), "newline survived: {clean:?}");
        assert!(!clean.contains('\r'));
        assert!(!clean.contains('\u{0}'));
        assert!(clean.starts_with("alice"));

        for sep in ['\u{2028}', '\u{2029}'] {
            let forged = format!("alice{sep}INFO identified user=admin");
            let clean = canonical_username(&forged);
            assert!(
                !clean.contains(sep),
                "U+{:04X} survived: {clean:?}",
                sep as u32
            );
        }
    }

    #[test]
    fn control_characters_do_not_consume_the_cap() {
        let padded = format!("{}alice", "\u{0}".repeat(MAX_USERNAME_LEN * 2));
        assert_eq!(canonical_username(&padded), "alice");

        let interior = format!("al{}ice", "\u{7}".repeat(MAX_USERNAME_LEN * 2));
        assert_eq!(canonical_username(&interior), "alice");
    }

    #[test]
    fn filtering_does_not_leave_exposed_padding() {
        assert_eq!(canonical_username("\u{0} alice \u{0}"), "alice");
    }

    #[test]
    fn a_name_cannot_reorder_the_text_around_it() {
        for c in ['\u{202A}', '\u{202B}', '\u{202C}', '\u{202D}', '\u{202E}'] {
            let out = canonical_username(&format!("alice{c}bob"));
            assert_eq!(out, "alicebob", "U+{:04X} survived", c as u32);
        }
        for c in ['\u{2066}', '\u{2067}', '\u{2068}', '\u{2069}'] {
            let out = canonical_username(&format!("alice{c}bob"));
            assert_eq!(out, "alicebob", "U+{:04X} survived", c as u32);
        }
    }

    #[test]
    fn right_to_left_names_are_left_alone() {
        for raw in ["مرحبا", "שלום", "Ali ali", "علي"] {
            assert_eq!(
                canonical_username(raw),
                raw,
                "natural RTL needs no override and must survive whole"
            );
        }
    }

    #[test]
    fn a_name_that_needs_nothing_is_left_alone() {
        assert_eq!(canonical_username("alice"), "alice");
        assert_eq!(canonical_username(&"b".repeat(32)), "b".repeat(32));
    }

    #[test]
    fn an_empty_name_becomes_anonymous_rather_than_nothing() {
        assert_eq!(canonical_username("   "), "anonymous");
    }

    #[test]
    fn multibyte_names_are_cut_by_character() {
        let out = canonical_username(&"🙂".repeat(40));
        assert_eq!(out.chars().count(), MAX_USERNAME_LEN);
    }

    #[test]
    fn truncation_counts_characters_where_maxlength_counts_code_units() {
        let out = truncate_username(&"😀".repeat(40));
        assert_eq!(out.chars().count(), MAX_USERNAME_LEN);
        assert_eq!(out.encode_utf16().count(), MAX_USERNAME_LEN * 2);
    }

    #[test]
    fn truncation_leaves_whitespace_alone() {
        assert_eq!(truncate_username("john "), "john ");
        assert_eq!(truncate_username("  "), "  ");
    }

    #[test]
    fn a_truncated_name_is_not_cut_a_second_time_at_signing() {
        for raw in ["alice", &"a".repeat(60), &"😀".repeat(60), "ünïcøde"] {
            let typed = truncate_username(raw);
            assert_eq!(canonical_username(&typed), typed.trim());
        }
    }
}

#[cfg(test)]
mod name_tests {
    use super::sanitize_name;

    /// Naming the character rather than asking `unsafe_to_display` again: an
    /// assertion built from the predicate under test cannot fail with it.
    #[test]
    fn a_name_cannot_forge_a_log_line_or_reorder_one() {
        for bad in [
            '\n', '\r', '\u{0}', '\u{2028}', '\u{2029}', '\u{202A}', '\u{202B}', '\u{202C}',
            '\u{202D}', '\u{202E}', '\u{2066}', '\u{2067}', '\u{2068}', '\u{2069}',
        ] {
            let raw = format!("gen{bad}eral");
            let out = sanitize_name("channel", &raw, 64).unwrap();
            assert_eq!(out, "general", "U+{:04X} survived", bad as u32);
        }
    }

    #[test]
    fn stripping_can_empty_a_name_and_that_is_a_rejection() {
        assert!(sanitize_name("channel", "\u{202E}\u{0}\n", 64).is_err());
    }

    #[test]
    fn filtering_happens_before_the_cap_is_judged() {
        let padded = format!("{}general", "\u{0}".repeat(200));
        assert_eq!(sanitize_name("channel", &padded, 64).unwrap(), "general");
    }

    #[test]
    fn an_ordinary_name_is_only_trimmed() {
        assert_eq!(
            sanitize_name("channel", "  general  ", 64).unwrap(),
            "general"
        );
        assert_eq!(sanitize_name("role", "مشرف", 32).unwrap(), "مشرف");
    }

    #[test]
    fn the_cap_still_counts_characters() {
        assert!(sanitize_name("role", &"🙂".repeat(32), 32).is_ok());
        assert!(sanitize_name("role", &"🙂".repeat(33), 32).is_err());
    }
}

#[cfg(test)]
mod free_text_tests {
    use super::{sanitize_line, sanitize_paragraph};

    /// The whole point of the split: a bio written in a `textarea` keeps the
    /// breaks the person typed, and a one-line field keeps none.
    #[test]
    fn a_paragraph_keeps_its_newlines_and_a_line_does_not() {
        assert_eq!(
            sanitize_paragraph("first\nsecond\nthird", 280),
            "first\nsecond\nthird"
        );
        assert_eq!(sanitize_line("first\nsecond", 80), "firstsecond");
    }

    #[test]
    fn a_paragraph_keeps_nothing_else_that_moves_the_cursor() {
        for bad in [
            '\r', '\u{0}', '\u{7}', '\u{2028}', '\u{2029}', '\u{202A}', '\u{202E}', '\u{2066}',
            '\u{2069}',
        ] {
            let out = sanitize_paragraph(&format!("ab{bad}cd"), 280);
            assert_eq!(out, "abcd", "U+{:04X} survived a paragraph", bad as u32);
        }
    }

    #[test]
    fn a_line_keeps_nothing_that_moves_the_cursor() {
        for bad in ['\n', '\r', '\u{0}', '\u{2028}', '\u{202E}', '\u{2069}'] {
            let out = sanitize_line(&format!("ab{bad}cd"), 80);
            assert_eq!(out, "abcd", "U+{:04X} survived a line", bad as u32);
        }
    }

    /// Free text truncates where a name is rejected — these are optional and
    /// nobody is waiting on an error.
    #[test]
    fn over_long_free_text_is_cut_not_refused() {
        assert_eq!(sanitize_line(&"a".repeat(500), 80).chars().count(), 80);
        assert_eq!(
            sanitize_paragraph(&"a".repeat(500), 280).chars().count(),
            280
        );
    }

    /// Reported on the PR: `set_guild_profile` trimmed before it capped, so a
    /// description behind a long blank run survived. Capping first dropped it.
    #[test]
    fn a_leading_blank_run_does_not_eat_the_budget() {
        let padded = format!("{}Real text", " ".repeat(300));
        assert_eq!(sanitize_paragraph(&padded, 280), "Real text");
        assert_eq!(sanitize_line(&padded, 80), "Real text");

        let blank_lines = format!("{}Real text", "\n".repeat(300));
        assert_eq!(sanitize_paragraph(&blank_lines, 280), "Real text");
    }

    /// The trailing trim is not redundant with the leading one: the cap can cut
    /// mid-whitespace and leave the tail exposed.
    #[test]
    fn the_cap_does_not_leave_a_trailing_space() {
        let out = sanitize_line(&format!("{} b", "a".repeat(279)), 280);
        assert_eq!(out, "a".repeat(279));
    }

    #[test]
    fn windows_line_endings_do_not_leave_a_stray_carriage_return() {
        assert_eq!(sanitize_paragraph("one\r\ntwo", 280), "one\ntwo");
    }

    #[test]
    fn surrounding_whitespace_goes_but_the_inside_is_left_alone() {
        assert_eq!(sanitize_paragraph("  a\n\n  b  ", 280), "a\n\n  b");
        assert_eq!(sanitize_line("  hello  ", 80), "hello");
    }

    #[test]
    fn text_that_was_only_junk_comes_back_empty() {
        assert_eq!(sanitize_line("\u{202E}\u{0}\n", 80), "");
        assert_eq!(sanitize_paragraph("\u{202E}\u{0}\r", 280), "");
    }

    #[test]
    fn right_to_left_text_is_left_alone() {
        assert_eq!(sanitize_paragraph("مرحبا\nبالعالم", 280), "مرحبا\nبالعالم");
        assert_eq!(sanitize_line("שלום", 80), "שלום");
    }
}

#[cfg(test)]
mod camera_wire_tests {
    use super::{ClientMessage, VoiceState};

    #[test]
    fn a_voice_state_without_camera_on_still_parses() {
        let old = r#"{
            "user_pubkey": "abc",
            "guild_id": "00000000-0000-0000-0000-000000000001",
            "channel_id": null,
            "muted": false,
            "deafened": false,
            "speaking": true
        }"#;
        let vs: VoiceState = serde_json::from_str(old).expect("older server's frame still parses");
        assert!(vs.speaking, "the fields that were there survive");
        assert!(!vs.camera_on, "the absent one defaults to off, not on");
    }

    #[test]
    fn set_camera_round_trips_over_the_wire() {
        let json = serde_json::to_string(&ClientMessage::SetCamera { on: true }).unwrap();
        assert_eq!(json, r#"{"op":"set_camera","d":{"on":true}}"#);
        let back: ClientMessage = serde_json::from_str(&json).unwrap();
        assert!(matches!(back, ClientMessage::SetCamera { on: true }));
    }

    #[test]
    fn mobile_presence_can_be_hidden_and_restored_without_reidentifying() {
        for mobile in [false, true] {
            let json = serde_json::to_string(&ClientMessage::SetMobilePresence { mobile }).unwrap();
            let decoded: ClientMessage = serde_json::from_str(&json).unwrap();
            assert!(
                matches!(decoded, ClientMessage::SetMobilePresence { mobile: value } if value == mobile)
            );
            assert!(json.contains("set_mobile_presence"));
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct Reaction {
    pub emoji: String,
    pub users: Vec<String>,
}

/// One toggle, as the store applies it and as a client replays `ReactionUpdate`.
pub fn apply_reaction(reactions: &mut Vec<Reaction>, emoji: &str, pubkey: &str, added: bool) {
    match reactions.iter_mut().find(|r| r.emoji == emoji) {
        Some(r) => {
            r.users.retain(|u| u != pubkey);
            if added {
                r.users.push(pubkey.to_string());
            }
        }
        None if added => reactions.push(Reaction {
            emoji: emoji.to_string(),
            users: vec![pubkey.to_string()],
        }),
        None => {}
    }
    reactions.retain(|r| !r.users.is_empty());
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ReplyRef {
    pub message_id: Id,
    pub author_pubkey: String,
    pub author_username: String,
    pub excerpt: String,
}

pub const REPLY_EXCERPT_CHARS: usize = 120;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct Message {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub image_metadata: Option<ImageMetadata>,
    #[serde(default)]
    pub attachment: Option<Attachment>,
    #[serde(default)]
    pub pinned: bool,
    pub id: Id,
    pub channel_id: Id,
    pub author: User,
    /// Set by the server from the guild's installs, so a bot can skip other
    /// bots and two of them cannot answer each other forever.
    #[serde(default)]
    pub author_bot: bool,
    pub content: String,
    #[serde(default)]
    pub image: Option<String>,
    #[serde(default)]
    pub reactions: Vec<Reaction>,
    /// Filled by the server from its own row, never from what the client sent.
    #[serde(default)]
    pub reply_to: Option<ReplyRef>,
    pub created_at: DateTime<Utc>,
    #[serde(default)]
    pub edited_at: Option<DateTime<Utc>>,
    /// The question is `content`, so search, replies and notifications read it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub poll: Option<Poll>,
    /// Posted by the server as an event starts; `content` is the event's name.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub event_notice: Option<EventNotice>,
    /// Posted by the server, whose `author` has no key, so nobody can edit it
    /// and the person it congratulates is pinged like anyone else.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub level_up: Option<LevelUpNotice>,
}

impl Message {
    pub fn mentions_everyone(&self) -> bool {
        self.level_up.is_none()
            && self.event_notice.is_none()
            && mentions_name(&self.content, "everyone")
    }
}

/// Who reached which level; `content` is the guild's template, filled in.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct LevelUpNotice {
    pub pubkey: String,
    pub level: u32,
}

/// Enough to draw the notice after the event itself is edited or gone.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct EventNotice {
    pub event_id: Id,
    #[serde(default)]
    pub channel_id: Option<Id>,
}

#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize, PartialEq, Eq, Hash)]
#[serde(rename_all = "snake_case")]
pub enum EventRepeat {
    #[default]
    Never,
    Daily,
    Weekly,
    Monthly,
    Yearly,
}

pub const EVENT_NAME_CHARS: usize = 100;
pub const EVENT_DESCRIPTION_CHARS: usize = 1000;
pub const GUILD_MAX_EVENTS: usize = 50;
const EVENT_MAX_HOURS: i64 = 7 * 24;

/// What a person edits; the server adds the id, guild and creator.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct EventDraft {
    pub name: String,
    #[serde(default)]
    pub description: String,
    pub starts_at: DateTime<Utc>,
    pub ends_at: DateTime<Utc>,
    /// A text or voice channel of the guild.
    #[serde(default)]
    pub channel_id: Option<Id>,
    #[serde(default)]
    pub repeat: EventRepeat,
    /// A `data:image/` upload, or the `media:` address it already has.
    #[serde(default)]
    pub cover: Option<String>,
    /// Whole days from the creator's local midnight; shown as dates, not times.
    #[serde(default)]
    pub all_day: bool,
}

impl EventDraft {
    /// Trimmed, or why it cannot be saved. Each run must end before the next begins.
    pub fn validated(mut self) -> Result<Self, String> {
        self.name = self.name.split_whitespace().collect::<Vec<_>>().join(" ");
        self.description = self.description.trim().to_string();
        if self.name.is_empty() || self.name.chars().count() > EVENT_NAME_CHARS {
            return Err(format!(
                "an event name is 1..={EVENT_NAME_CHARS} characters"
            ));
        }
        if self.description.chars().count() > EVENT_DESCRIPTION_CHARS {
            return Err(format!(
                "an event description is at most {EVENT_DESCRIPTION_CHARS} characters"
            ));
        }
        let length = self.ends_at - self.starts_at;
        // A whole day crossing a clock change is 25 hours long.
        let slack = chrono::Duration::hours(i64::from(self.all_day));
        let cap = match self.repeat {
            EventRepeat::Daily => chrono::Duration::hours(24) + slack,
            _ => chrono::Duration::hours(EVENT_MAX_HOURS),
        };
        if length <= chrono::Duration::zero() || length > cap {
            return Err(format!(
                "an event ends after it starts and lasts at most {} hours",
                cap.num_hours()
            ));
        }
        Ok(self)
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct GuildEvent {
    pub id: Id,
    pub guild_id: Id,
    pub name: String,
    #[serde(default)]
    pub description: String,
    /// The first run; a repeating event moves on from it.
    pub starts_at: DateTime<Utc>,
    pub ends_at: DateTime<Utc>,
    #[serde(default)]
    pub channel_id: Option<Id>,
    #[serde(default)]
    pub repeat: EventRepeat,
    #[serde(default)]
    pub cover: Option<String>,
    pub created_by: String,
    #[serde(default)]
    pub all_day: bool,
}

impl GuildEvent {
    fn run_start(&self, n: u32) -> Option<DateTime<Utc>> {
        match self.repeat {
            EventRepeat::Never => (n == 0).then_some(self.starts_at),
            EventRepeat::Daily => Some(self.starts_at + chrono::Duration::days(i64::from(n))),
            EventRepeat::Weekly => Some(self.starts_at + chrono::Duration::weeks(i64::from(n))),
            EventRepeat::Monthly => self.starts_at.checked_add_months(chrono::Months::new(n)),
            EventRepeat::Yearly => self
                .starts_at
                .checked_add_months(chrono::Months::new(n.checked_mul(12)?)),
        }
    }

    /// The run happening at `now`, else the next one; none once a one-off is over.
    pub fn occurrence(&self, now: DateTime<Utc>) -> Option<(DateTime<Utc>, DateTime<Utc>)> {
        let length = self.ends_at - self.starts_at;
        let estimate = match self.repeat {
            EventRepeat::Never => 0,
            EventRepeat::Daily => ((now - self.ends_at).num_days()).max(0),
            EventRepeat::Weekly => ((now - self.ends_at).num_weeks()).max(0),
            EventRepeat::Monthly => ((now - self.ends_at).num_days() / 31).max(0),
            EventRepeat::Yearly => ((now - self.ends_at).num_days() / 366).max(0),
        };
        let mut n = u32::try_from(estimate).ok()?;
        loop {
            let start = self.run_start(n)?;
            if now < start + length {
                return Some((start, start + length));
            }
            n = n.checked_add(1)?;
        }
    }

    pub fn is_live(&self, now: DateTime<Utc>) -> bool {
        self.occurrence(now)
            .is_some_and(|(start, end)| start <= now && now < end)
    }
}

pub const POLL_QUESTION_CHARS: usize = 300;
pub const POLL_OPTION_CHARS: usize = 80;
pub const POLL_MIN_OPTIONS: usize = 2;
pub const POLL_MAX_OPTIONS: usize = 10;
pub const POLL_MAX_SECS: u32 = 30 * 24 * 60 * 60;

/// A poll as one person sees it: the server builds one per receiver.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
pub struct Poll {
    pub options: Vec<String>,
    #[serde(default)]
    pub anonymous: bool,
    #[serde(default)]
    pub multiple: bool,
    /// Whether a voter may change or withdraw a vote once cast.
    #[serde(default)]
    pub changeable: bool,
    #[serde(default)]
    pub closes_at: Option<DateTime<Utc>>,
    #[serde(default)]
    pub closed_at: Option<DateTime<Utc>>,
    #[serde(default)]
    pub counts: Vec<u32>,
    /// Who chose each option; always empty for an anonymous poll.
    #[serde(default)]
    pub voters: Vec<Vec<String>>,
    /// The receiver's own choices.
    #[serde(default)]
    pub mine: Vec<u8>,
}

impl Poll {
    pub fn is_open(&self, now: DateTime<Utc>) -> bool {
        self.closed_at.is_none() && self.closes_at.is_none_or(|at| now < at)
    }

    pub fn total(&self) -> u32 {
        self.counts.iter().sum()
    }
}

/// The question and options as stored: trimmed, answers on one line, no two alike.
pub fn validate_poll(question: &str, options: &[String]) -> Result<(String, Vec<String>), String> {
    let question = question.trim();
    if question.is_empty() || question.chars().count() > POLL_QUESTION_CHARS {
        return Err(format!(
            "a poll question is 1..={POLL_QUESTION_CHARS} characters"
        ));
    }
    let options: Vec<String> = options
        .iter()
        .map(|o| o.split_whitespace().collect::<Vec<_>>().join(" "))
        .collect();
    if !(POLL_MIN_OPTIONS..=POLL_MAX_OPTIONS).contains(&options.len()) {
        return Err(format!(
            "a poll has {POLL_MIN_OPTIONS} to {POLL_MAX_OPTIONS} answers"
        ));
    }
    if options
        .iter()
        .any(|o| o.is_empty() || o.chars().count() > POLL_OPTION_CHARS)
    {
        return Err(format!("each answer is 1..={POLL_OPTION_CHARS} characters"));
    }
    let mut seen = std::collections::HashSet::new();
    if !options.iter().all(|o| seen.insert(o.to_lowercase())) {
        return Err("two answers are the same".into());
    }
    Ok((question.to_string(), options))
}

/// Sorted and deduplicated choices, or why they cannot be cast.
pub fn normalize_choices(
    choices: &[u8],
    options: usize,
    multiple: bool,
) -> Result<Vec<u8>, String> {
    let mut choices = choices.to_vec();
    choices.sort_unstable();
    choices.dedup();
    if choices.iter().any(|&c| usize::from(c) >= options) {
        return Err("no such answer".into());
    }
    if !multiple && choices.len() > 1 {
        return Err("this poll takes one answer".into());
    }
    Ok(choices)
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct Attachment {
    pub name: String,
    pub media: String,
    pub bytes: u64,
    #[serde(default)]
    pub expires_ms: Option<i64>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ImageMetadata {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub width: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub height: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub preview: Option<String>,
    #[serde(default)]
    pub upload_pending: bool,
    /// Set by the server on `SendSticker`; nothing else about the message says so.
    #[serde(default)]
    pub sticker: bool,
}

/// What every guild's uploads are held to: the operator's `ServerLimits`,
/// which no guild can change.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FilePolicy {
    pub max_bytes: u64,
    pub retention_days: u32,
    pub max_avatar_bytes: u64,
    pub max_sticker_bytes: u64,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
pub struct MessageSearch {
    #[serde(default)]
    pub text: String,
    #[serde(default)]
    pub author: Option<String>,
    #[serde(default)]
    pub after_ms: Option<i64>,
    #[serde(default)]
    pub before_ms: Option<i64>,
    #[serde(default)]
    pub has_attachment: bool,
    #[serde(default)]
    pub pinned_only: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct VoiceState {
    pub user_pubkey: String,
    pub guild_id: Id,
    pub channel_id: Option<Id>,
    pub muted: bool,
    pub deafened: bool,
    pub speaking: bool,
    #[serde(default)]
    pub camera_on: bool,
    #[serde(default)]
    pub screen_sharing: bool,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub screen_watching: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub camera_watching: Vec<String>,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
pub struct VoicePreferences {
    pub muted: bool,
    pub deafened: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Permission {
    SendMessages,
    ReadMessageHistory,
    AddReactions,
    ManageChannels,
    ManageMessages,
    KickMembers,
    BanMembers,
    ManageRoles,
    ManageGuild,
    CreateInvite,
    ManageEmojis,
    DisconnectMembers,
    MoveMembers,
    /// Set or add to a member's guild XP by hand (`AdjustXp`).
    ManageXp,
    ManageEvents,
    MentionEveryone,
}

impl Permission {
    pub const ALL: &'static [Permission] = &[
        Permission::SendMessages,
        Permission::ReadMessageHistory,
        Permission::AddReactions,
        Permission::ManageChannels,
        Permission::ManageMessages,
        Permission::KickMembers,
        Permission::BanMembers,
        Permission::ManageRoles,
        Permission::ManageGuild,
        Permission::CreateInvite,
        Permission::ManageEmojis,
        Permission::DisconnectMembers,
        Permission::MoveMembers,
        Permission::ManageXp,
        Permission::ManageEvents,
        Permission::MentionEveryone,
    ];

    /// A bot with `ManageRoles` may still hand out only roles whose every
    /// permission its install holds (`authorize_role_touch`).
    pub const BOT_INSTALLABLE: &'static [Permission] = &[
        Permission::SendMessages,
        Permission::ReadMessageHistory,
        Permission::AddReactions,
        Permission::ManageMessages,
        Permission::ManageRoles,
        Permission::ManageXp,
    ];

    /// People post, read and react wherever they can see; these three only limit
    /// apps, whose permissions come from their install, so a role never carries them.
    pub fn on_roles(self) -> bool {
        !matches!(
            self,
            Permission::SendMessages | Permission::ReadMessageHistory | Permission::AddReactions
        )
    }

    pub fn description(self) -> &'static str {
        match self {
            Permission::SendMessages => "Post messages, upload files and send stickers.",
            Permission::ReadMessageHistory => "Read and search past messages.",
            Permission::AddReactions => "React to messages.",
            Permission::ManageChannels => {
                "Create, edit, reorder and delete channels, choose who sees each one, and see them all. Also posts in read-only channels and skips slowmode."
            }
            Permission::ManageMessages => {
                "Delete anyone's messages and pin them. Also posts in read-only channels and skips slowmode."
            }
            Permission::KickMembers => "Remove members; they can come back with an invite.",
            Permission::BanMembers => "Ban members so they can't come back, and lift bans.",
            Permission::ManageRoles => {
                "Create, edit and reorder roles, and give or take roles made only of permissions already held."
            }
            Permission::ManageGuild => {
                "Change the guild's profile, accent, access, panic mode, message retention and leveling; read the audit log; manage soundboard sounds; install apps; make invites."
            }
            Permission::CreateInvite => "Make and replace the invite link.",
            Permission::ManageEmojis => "Add, rename and remove custom emoji and stickers.",
            Permission::DisconnectMembers => "Drop someone from a voice channel.",
            Permission::MoveMembers => "Move someone to another voice channel.",
            Permission::ManageXp => "Set or add to a member's level by hand.",
            Permission::MentionEveryone => "Notify everyone in a channel with @everyone.",
            Permission::ManageEvents => "Schedule, edit and cancel the community's events.",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Permission::SendMessages => "Send messages",
            Permission::ReadMessageHistory => "Read message history",
            Permission::AddReactions => "Add reactions",
            Permission::ManageChannels => "Manage channels",
            Permission::ManageMessages => "Manage messages",
            Permission::KickMembers => "Kick members",
            Permission::BanMembers => "Ban members",
            Permission::ManageRoles => "Manage roles",
            Permission::ManageGuild => "Manage guild",
            Permission::CreateInvite => "Create invites",
            Permission::ManageEmojis => "Manage emojis & stickers",
            Permission::DisconnectMembers => "Disconnect from voice",
            Permission::MoveMembers => "Move voice members",
            Permission::ManageXp => "Manage experience",
            Permission::MentionEveryone => "Mention everyone",
            Permission::ManageEvents => "Manage events",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct Role {
    pub id: Id,
    pub guild_id: Id,
    pub name: String,
    #[serde(default)]
    pub color: Option<String>,
    pub permissions: Vec<Permission>,
    #[serde(default)]
    pub position: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct GuildEmoji {
    pub id: Id,
    pub guild_id: Id,
    pub shortcode: String,
    pub image: String,
    #[serde(default)]
    pub added_by: String,
    #[serde(default)]
    pub created_ms: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct EmojiBlob {
    pub image: String,
    pub data_url: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ImagePreviewBlob {
    pub image: String,
    pub data_url: String,
    pub original: bool,
}

pub const MAX_SHORTCODE_LEN: usize = 32;
pub const MAX_EMOJIS_PER_GUILD: usize = 100;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct GuildSound {
    pub id: Id,
    pub guild_id: Id,
    pub name: String,
    pub audio: String,
    #[serde(default)]
    pub added_by: String,
    #[serde(default)]
    pub created_ms: i64,
    /// Drawn beside the name: a glyph, or `:code:` of the guild's own emoji.
    #[serde(default)]
    pub emoji: Option<String>,
}

pub const MAX_SOUND_NAME_LEN: usize = 32;
pub const MAX_SOUNDS_PER_GUILD: usize = 48;
pub const MAX_SOUND_BYTES: usize = 512 * 1024;
/// Checked by the uploader and enforced by every player: the server cannot
/// decode audio, so a longer file is cut off rather than refused.
pub const MAX_SOUND_SECS: f32 = 5.5;

pub fn sound_name(raw: &str) -> Result<String, String> {
    sanitize_name("sound", raw, MAX_SOUND_NAME_LEN)
}

/// The shape of a sound's emoji, `None` for none or a malformed one. Whether
/// a `:code:` is the guild's own is the server's check.
pub fn sound_emoji(raw: &str) -> Option<String> {
    let raw = raw.trim();
    if let Some(code) = raw.strip_prefix(':').and_then(|r| r.strip_suffix(':')) {
        return valid_shortcode(code).then(|| raw.to_string());
    }
    let glyph = !raw.is_empty()
        && raw.len() <= 32
        && raw.chars().count() <= 8
        && !raw
            .chars()
            .any(|c| c.is_ascii_alphabetic() || c.is_whitespace() || c.is_control());
    glyph.then(|| raw.to_string())
}

/// Narrower than NIP-30 on purpose: lowercase-only makes `:Tada:` and `:tada:`
/// one emoji rather than two.
pub fn valid_shortcode(s: &str) -> bool {
    (2..=MAX_SHORTCODE_LEN).contains(&s.len())
        && s.chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_')
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Intent {
    GuildMessages,
    MessageContent,
    Reactions,
    Members,
}

impl Intent {
    pub const ALL: &'static [Intent] = &[
        Intent::GuildMessages,
        Intent::MessageContent,
        Intent::Reactions,
        Intent::Members,
    ];

    pub fn is_privileged(self) -> bool {
        matches!(self, Intent::MessageContent | Intent::Members)
    }

    pub fn label(self) -> &'static str {
        match self {
            Intent::GuildMessages => "Message events (no content)",
            Intent::MessageContent => "Message content",
            Intent::Reactions => "Reaction events",
            Intent::Members => "Member join/leave events",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct BotInstall {
    pub guild_id: Id,
    pub bot_pubkey: String,
    pub name: String,
    pub permissions: Vec<Permission>,
    pub intents: Vec<Intent>,
    /// The apps this one may call, as the guild allowed.
    #[serde(default)]
    pub may_call: Vec<String>,
    /// The manifest an admin approved. A newer one that asks for more waits in
    /// `pending` until an admin approves that too.
    #[serde(default)]
    pub app: Option<AppManifest>,
    #[serde(default)]
    pub pending: Option<AppManifest>,
    #[serde(default)]
    pub look: GuildLook,
    #[serde(default)]
    pub access: AppAccess,
}

/// Where an installed app may read and who may use it, as its guild set
/// (#456). The default limits nothing.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
pub struct AppAccess {
    /// The only channels it hears and may read; `None` is every one it can see.
    #[serde(default)]
    pub channels: Option<Vec<Id>>,
    /// Only members with one of these roles reach it; `None` is everyone.
    /// Whoever manages the guild always does.
    #[serde(default)]
    pub roles: Option<Vec<Id>>,
}

impl AppAccess {
    pub fn reads(&self, channel_id: Id) -> bool {
        self.channels
            .as_ref()
            .is_none_or(|c| c.contains(&channel_id))
    }
}

/// NIP-89's handler kind, so a relay already knows to keep only the latest.
pub const APP_MANIFEST_KIND: u32 = 31990;
pub const APP_MANIFEST_D: &str = "gromi-app";
pub const LEGACY_APP_MANIFEST_D: &str = "discordia-app";
/// Published under `APP_MANIFEST_D` only; a manifest signed before the rename still reads.
pub const APP_MANIFEST_DS: [&str; 2] = [APP_MANIFEST_D, LEGACY_APP_MANIFEST_D];
pub const MAX_APP_NAME: usize = 32;
pub const MAX_APP_DESCRIPTION: usize = 300;
pub const MAX_APP_ICON: usize = 16;
pub const MAX_APP_URL: usize = 512;
pub const MAX_AGENT_LABEL: usize = 64;
pub const MAX_ACTIVITY_PLAYERS: u8 = 16;
pub const MAX_MANIFEST_EVENT_BYTES: usize = 64 * 1024;
/// Fits one gateway frame as base64, beside the rest of the message.
pub const MAX_BUNDLE_BYTES: usize = 2 * 1024 * 1024;
pub const BUNDLE_MIME: &str = "application/x-gromi-activity";
/// What an SDK built before the rename uploads a bundle as.
pub const LEGACY_BUNDLE_MIME: &str = "application/x-discordia-activity";

/// The blob name a host keeps an activity bundle under: its hash is the name,
/// so an install needs nothing stored to find it.
pub fn bundle_blob(sha256: &str) -> String {
    format!("{sha256}.dxa")
}

/// A zip, or one HTML page.
pub fn looks_like_bundle(bytes: &[u8]) -> bool {
    if bytes.starts_with(b"PK\x03\x04") {
        return true;
    }
    let text = bytes.strip_prefix(b"\xEF\xBB\xBF").unwrap_or(bytes);
    let start = text
        .iter()
        .position(|b| !b.is_ascii_whitespace())
        .unwrap_or(0);
    text.get(start..start + 1) == Some(b"<")
}

/// A tag on the signed manifest event naming a relay the app reads notices on.
/// A tag rather than a manifest field, so a host never sees or uses it (trap 39).
pub const APP_RELAY_TAG: &str = "relay";
pub const MAX_APP_RELAYS: usize = 8;
/// The rumor kind inside the gift wrap an admin's client sends an app it just
/// installed. Never published bare, so ephemeral-range is only a label.
pub const APP_INSTALL_NOTICE_KIND: u32 = 21990;

/// Where an app was installed. It grants nothing and anyone can send one: the
/// app dials, and stays only if the host's Ready shows an install of its key.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct AppInstallNotice {
    /// What the admin dialed: `quic://key@addrs` or `wss://host[:port]`.
    pub server: String,
    pub guild_id: Id,
}

/// NIP-51's set kind: a curator's named list of app keys a guild may follow.
pub const APP_BLOCKLIST_KIND: u32 = 30000;
pub const APP_BLOCKLIST_D: &str = "gromi-app-blocklist";
pub const LEGACY_APP_BLOCKLIST_D: &str = "discordia-app-blocklist";
pub const APP_BLOCKLIST_DS: [&str; 2] = [APP_BLOCKLIST_D, LEGACY_APP_BLOCKLIST_D];
pub const MAX_GUILD_BLOCKLISTS: usize = 8;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct AppBlocklist {
    pub curator: String,
    pub created_at: i64,
    pub blocked: Vec<String>,
}

/// Activities every client ships, by id, with how many may play at once.
/// The host knows them so it can size a game it has no manifest for.
pub const BUILTIN_ACTIVITIES: &[(&str, u8)] = &[("dice", 1), ("rps", 2)];

pub fn builtin_activity(id: &str) -> String {
    format!("builtin:{id}")
}

pub const MAX_ACTIVITY_DATA: usize = 16 * 1024;
pub const MAX_INSTANCES_PER_CHANNEL: usize = 8;
pub const MAX_INSTANCE_PARTICIPANTS: usize = 64;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ActivityRole {
    Player,
    Spectator,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ActivityParticipant {
    pub pubkey: String,
    pub role: ActivityRole,
}

/// A running activity people can join. Memory only, like presence: it ends
/// when its last participant leaves or disconnects.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ActivityInstance {
    pub id: Id,
    pub channel_id: Id,
    /// `builtin:<id>`, or the key of the app whose activity it is.
    pub app: String,
    pub max_players: u8,
    /// In join order. The first is the host, so leaving hands it on.
    pub participants: Vec<ActivityParticipant>,
}

impl ActivityInstance {
    pub fn host(&self) -> Option<&str> {
        self.participants.first().map(|p| p.pubkey.as_str())
    }

    pub fn players(&self) -> usize {
        self.participants
            .iter()
            .filter(|p| p.role == ActivityRole::Player)
            .count()
    }

    pub fn role_of(&self, pubkey: &str) -> Option<ActivityRole> {
        self.participants
            .iter()
            .find(|p| p.pubkey == pubkey)
            .map(|p| p.role)
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct GuildActivity {
    pub bot_pubkey: String,
    pub name: String,
    pub icon: String,
    pub sha256: String,
    pub capabilities: Vec<ActivityCapability>,
    pub max_players: u8,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ActivityCapability {
    UserRead,
    ChannelRead,
    MessageSend,
    Instance,
}

impl ActivityCapability {
    pub fn label(self) -> &'static str {
        match self {
            ActivityCapability::UserRead => "See your name and public key",
            ActivityCapability::ChannelRead => "See the channel it was opened in",
            ActivityCapability::MessageSend => "Post messages as you in that channel",
            ActivityCapability::Instance => "Play with others who join it",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ActivityManifest {
    /// Hex sha256 of the bundle file. The client refuses any other bytes.
    pub sha256: String,
    #[serde(default)]
    pub capabilities: Vec<ActivityCapability>,
    #[serde(default = "one_player")]
    pub max_players: u8,
    /// Where an admin can download the bundle to upload it. Members never
    /// fetch from it.
    #[serde(default)]
    pub url: Option<String>,
}

fn one_player() -> u8 {
    1
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct AppManifest {
    pub name: String,
    #[serde(default)]
    pub description: String,
    /// An emoji, never a URL: drawing it must not reach anyone's server.
    #[serde(default)]
    pub icon: String,
    pub version: u64,
    #[serde(default)]
    pub permissions: Vec<Permission>,
    #[serde(default)]
    pub intents: Vec<Intent>,
    #[serde(default)]
    pub commands: Vec<BotCommand>,
    #[serde(default)]
    pub activity: Option<ActivityManifest>,
    /// Set when an LLM writes this app's replies. Self-declared, like `bot` in
    /// `Identify`: it is shown to people, never trusted for a decision.
    #[serde(default)]
    pub agent: Option<AgentInfo>,
}

/// Where what an agent reads goes: shown on consent so the guild knows.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct AgentInfo {
    pub provider: String,
    pub model: String,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum AgentProvider {
    Anthropic,
    OpenAiCompatible,
}

/// An agent's own picture, banner and bio, the profile every guild shows
/// unless it dresses the app itself (`SetAppLook`). A picture is a `data:`
/// URL or a `media:` address the server already holds.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
pub struct AgentLook {
    #[serde(default)]
    pub avatar: Option<String>,
    #[serde(default)]
    pub banner: Option<String>,
    #[serde(default)]
    pub bio: Option<String>,
}

/// An agent the operator runs in the server process (#454). The API key is
/// never part of it: it travels once, write-only, beside it.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ServerAgentSpec {
    pub name: String,
    #[serde(default)]
    pub prompt: String,
    pub provider: AgentProvider,
    /// What members are told their messages go to.
    pub provider_label: String,
    pub base_url: String,
    pub model: String,
    pub per_member_per_hour: u32,
    pub daily_tokens: u64,
    /// Guilds it is installed in; only ones the operator manages.
    #[serde(default)]
    pub guilds: Vec<Id>,
    /// Other guilds' admins may install it too, each under `guild_daily_tokens`.
    #[serde(default)]
    pub offered: bool,
    /// Tokens a day any one guild may spend; 0 leaves only the agent's own cap.
    #[serde(default)]
    pub guild_daily_tokens: u64,
}

/// Who may create a guild on this server.
#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum GuildCreation {
    #[default]
    Anyone,
    Operators,
}

pub const MAX_FILE_RETENTION_DAYS: u32 = 365;
pub const DEFAULT_FILE_RETENTION_DAYS: u32 = 7;
pub const MAX_MESSAGE_RETENTION_DAYS: u32 = 3650;
pub const MAX_GUILDS_PER_OWNER_CEILING: u32 = 1000;
pub const MAX_GUILDS_CEILING: u32 = 100_000;
/// Below this the store refuses nearly every upload, which reads as a bug, not a cap.
pub const MIN_MEDIA_MAX_BYTES: u64 = 16 * 1024 * 1024;
pub const DEFAULT_MEDIA_MAX_BYTES: u64 = 2 * 1024 * 1024 * 1024;

/// The operator's limits. File sizes and file expiry apply to every guild as
/// they are; a guild's message retention may only be shorter.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ServerLimits {
    pub max_upload_bytes: u64,
    pub max_avatar_bytes: u64,
    pub max_sticker_bytes: u64,
    pub max_file_retention_days: u32,
    /// `None`: a guild may keep its history forever.
    #[serde(default)]
    pub max_message_retention_days: Option<u32>,
    pub max_guilds_per_owner: u32,
    /// Every guild on the server, system guilds included. `None`: no cap.
    #[serde(default)]
    pub max_guilds: Option<u32>,
    #[serde(default)]
    pub guild_creation: GuildCreation,
}

impl Default for ServerLimits {
    fn default() -> Self {
        Self {
            max_upload_bytes: MAX_GUILD_UPLOAD_BYTES as u64,
            max_avatar_bytes: MAX_GUILD_UPLOAD_BYTES as u64,
            max_sticker_bytes: MAX_GUILD_UPLOAD_BYTES as u64,
            max_file_retention_days: DEFAULT_FILE_RETENTION_DAYS,
            max_message_retention_days: None,
            max_guilds_per_owner: 10,
            max_guilds: None,
            guild_creation: GuildCreation::Anyone,
        }
    }
}

impl ServerLimits {
    pub fn file_policy(&self) -> FilePolicy {
        FilePolicy {
            max_bytes: self.max_upload_bytes,
            retention_days: self.max_file_retention_days,
            max_avatar_bytes: self.max_avatar_bytes,
            max_sticker_bytes: self.max_sticker_bytes,
        }
    }

    pub fn message_retention(&self, guild: Option<u32>) -> Option<u32> {
        match (guild, self.max_message_retention_days) {
            (Some(days), Some(cap)) => Some(days.min(cap)),
            (days, cap) => days.or(cap),
        }
    }
}

/// What every member is told about the server they are on.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
pub struct ServerInfo {
    #[serde(default)]
    pub name: Option<String>,
    #[serde(default)]
    pub limits: ServerLimits,
    /// The push relay this server posts mention pushes through; `None`, none.
    /// A client registers only when it names the relay the client itself uses.
    #[serde(default)]
    pub push: Option<String>,
}

/// Everything the operator sets in Server Settings. The guild newcomers land
/// in and the apps policy keep their own commands.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct ServerSettings {
    /// The name friends find it by on a rendezvous, and the rail's label.
    #[serde(default)]
    pub name: Option<String>,
    #[serde(default)]
    pub description: Option<String>,
    #[serde(default)]
    pub listed_public: bool,
    #[serde(default)]
    pub location: Option<rendezvous::GeoPoint>,
    pub media_max_bytes: u64,
    #[serde(default)]
    pub limits: ServerLimits,
}

impl Default for ServerSettings {
    fn default() -> Self {
        Self {
            name: None,
            description: None,
            listed_public: false,
            location: None,
            media_max_bytes: DEFAULT_MEDIA_MAX_BYTES,
            limits: ServerLimits::default(),
        }
    }
}

/// Fields the launch configuration fixed, which the dialog shows and cannot change.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
pub struct ServerSettingPins {
    #[serde(default)]
    pub name: bool,
    #[serde(default)]
    pub description: bool,
    #[serde(default)]
    pub listed_public: bool,
    #[serde(default)]
    pub location: bool,
    #[serde(default)]
    pub media_max_bytes: bool,
}

/// Where the pinned fields came from, so the dialog can say where to change them.
#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum LaunchSource {
    /// Environment variables, flags or the config file of `gromi-server`.
    #[default]
    Config,
    /// The form this machine's app hosts from.
    SelfHost,
}

/// What an operator is shown in Server Settings.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct ServerSettingsView {
    pub settings: ServerSettings,
    #[serde(default)]
    pub pinned: ServerSettingPins,
    #[serde(default)]
    pub source: LaunchSource,
    /// False when it registers on no rendezvous: the identity then only names the rail.
    #[serde(default)]
    pub publishes: bool,
    #[serde(default)]
    pub media_used_bytes: u64,
}

/// Refused whole, like an agent: the operator is editing it.
pub fn validate_server_settings(raw: ServerSettings) -> Result<ServerSettings, String> {
    let name = raw
        .name
        .map(|n| sanitize_line(n.trim(), rendezvous::MAX_NAME_CHARS))
        .filter(|n| !n.is_empty());
    let description = raw
        .description
        .map(|d| sanitize_line(d.trim(), rendezvous::MAX_DESCRIPTION_CHARS))
        .filter(|d| !d.is_empty());
    let location = match raw.location {
        Some(point) => Some(
            point
                .coarse()
                .ok_or("a location is a latitude and a longitude")?,
        ),
        None => None,
    };
    if raw.media_max_bytes < MIN_MEDIA_MAX_BYTES {
        return Err(format!(
            "media storage needs at least {} MB",
            MIN_MEDIA_MAX_BYTES / (1024 * 1024)
        ));
    }
    let l = &raw.limits;
    let upload = 1..=MAX_GUILD_UPLOAD_BYTES as u64;
    if !upload.contains(&l.max_upload_bytes)
        || !upload.contains(&l.max_avatar_bytes)
        || !upload.contains(&l.max_sticker_bytes)
    {
        return Err("upload limits must be 1 byte to 10 MB".into());
    }
    if !(1..=MAX_FILE_RETENTION_DAYS).contains(&l.max_file_retention_days) {
        return Err(format!(
            "files can be kept 1 to {MAX_FILE_RETENTION_DAYS} days"
        ));
    }
    if l.max_message_retention_days
        .is_some_and(|d| !(1..=MAX_MESSAGE_RETENTION_DAYS).contains(&d))
    {
        return Err(format!(
            "messages can be kept 1 to {MAX_MESSAGE_RETENTION_DAYS} days, or forever"
        ));
    }
    if !(1..=MAX_GUILDS_PER_OWNER_CEILING).contains(&l.max_guilds_per_owner) {
        return Err(format!(
            "a person may own 1 to {MAX_GUILDS_PER_OWNER_CEILING} guilds"
        ));
    }
    if l.max_guilds
        .is_some_and(|n| !(1..=MAX_GUILDS_CEILING).contains(&n))
    {
        return Err(format!(
            "a server may hold 1 to {MAX_GUILDS_CEILING} guilds, or no cap"
        ));
    }
    Ok(ServerSettings {
        name,
        description,
        location,
        ..raw
    })
}

/// Which apps a guild's admins may install on this server (#455). The
/// operator's own installs and offered server agents are never refused by it.
#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum AppsPolicy {
    #[default]
    Open,
    Approved,
    Off,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ServerAppInstall {
    pub guild_name: String,
    pub install: BotInstall,
}

/// A server agent a guild's admin may install, as they are shown it.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct OfferedAgent {
    pub pubkey: String,
    pub name: String,
    pub provider_label: String,
    pub model: String,
    #[serde(default)]
    pub guild_daily_tokens: u64,
}

/// What an operator is shown of a server agent: never its keys.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ServerAgentView {
    pub pubkey: String,
    pub spec: ServerAgentSpec,
    /// The API key's last four characters, so the operator can tell which one is saved.
    #[serde(default)]
    pub key_hint: String,
    #[serde(default)]
    pub online: bool,
    #[serde(default)]
    pub status: String,
}

pub const MAX_SERVER_AGENTS: usize = 16;
pub const MAX_AGENT_PROMPT: usize = 8_000;
pub const MAX_AGENT_URL: usize = 512;

/// Refused whole: the operator is editing it, so an error beats a silent trim.
pub fn validate_server_agent(raw: ServerAgentSpec) -> Result<ServerAgentSpec, String> {
    let name = sanitize_line(raw.name.trim(), MAX_APP_NAME);
    if name.is_empty() {
        return Err("an agent needs a name".into());
    }
    if raw.prompt.chars().count() > MAX_AGENT_PROMPT {
        return Err(format!(
            "instructions are over {MAX_AGENT_PROMPT} characters"
        ));
    }
    let provider_label = sanitize_line(raw.provider_label.trim(), MAX_AGENT_LABEL);
    let model = sanitize_line(raw.model.trim(), MAX_AGENT_LABEL);
    if provider_label.is_empty() || model.is_empty() {
        return Err("an agent names its provider and model".into());
    }
    let base_url = raw.base_url.trim().to_string();
    if base_url.len() > MAX_AGENT_URL
        || !(base_url.starts_with("https://") || base_url.starts_with("http://"))
    {
        return Err("the provider address must be an http or https URL".into());
    }
    if raw.per_member_per_hour == 0 || raw.daily_tokens == 0 {
        return Err("an agent's limits must be above zero".into());
    }
    let mut guilds = raw.guilds;
    guilds.sort_unstable();
    guilds.dedup();
    Ok(ServerAgentSpec {
        name,
        prompt: raw.prompt,
        provider: raw.provider,
        provider_label,
        base_url,
        model,
        per_member_per_hour: raw.per_member_per_hour,
        daily_tokens: raw.daily_tokens,
        guilds,
        offered: raw.offered,
        guild_daily_tokens: raw.guild_daily_tokens,
    })
}

impl AppManifest {
    /// Only a page to play in: nothing to say in chat, nothing to read there.
    pub fn activity_only(&self) -> bool {
        self.activity.is_some()
            && self.commands.is_empty()
            && self.intents.is_empty()
            && self.permissions.is_empty()
    }

    /// Anything a guild has not yet approved. A new bundle hash alone is not:
    /// the bundle runs with the capabilities it was given, and no more.
    pub fn widens(&self, newer: &AppManifest) -> bool {
        let caps = |m: &AppManifest| {
            m.activity
                .as_ref()
                .map(|a| a.capabilities.clone())
                .unwrap_or_default()
        };
        let players = |m: &AppManifest| m.activity.as_ref().map_or(0, |a| a.max_players);
        let old_caps = caps(self);
        newer
            .permissions
            .iter()
            .any(|p| !self.permissions.contains(p))
            || newer.intents.iter().any(|i| !self.intents.contains(i))
            || caps(newer).iter().any(|c| !old_caps.contains(c))
            || players(newer) > players(self).max(1)
            || (newer.agent.is_some() && newer.agent != self.agent)
    }
}

pub fn is_sha256_hex(s: &str) -> bool {
    s.len() == 64
        && s.bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

/// A manifest is drawn on a consent screen and pinned in every guild that
/// installs it, so it is refused whole rather than trimmed.
pub fn validate_manifest(raw: AppManifest) -> Result<AppManifest, String> {
    let name = sanitize_line(&raw.name, MAX_APP_NAME);
    if name.is_empty() {
        return Err("an app needs a name".into());
    }
    if raw.description.chars().count() > MAX_APP_DESCRIPTION {
        return Err(format!(
            "description is over {MAX_APP_DESCRIPTION} characters"
        ));
    }
    let icon = raw.icon.trim().to_string();
    if icon.chars().count() > MAX_APP_ICON || icon.contains("://") {
        return Err("the icon must be a short emoji".into());
    }
    if let Some(bad) = raw
        .permissions
        .iter()
        .find(|p| !Permission::BOT_INSTALLABLE.contains(p))
    {
        return Err(format!("{bad:?} isn't grantable to bots"));
    }
    let commands = validate_commands(raw.commands)?;
    let activity = match raw.activity {
        None => None,
        Some(a) => {
            if !is_sha256_hex(&a.sha256) {
                return Err("activity sha256 must be 64 lowercase hex characters".into());
            }
            if a.max_players == 0 || a.max_players > MAX_ACTIVITY_PLAYERS {
                return Err(format!("max_players must be 1 to {MAX_ACTIVITY_PLAYERS}"));
            }
            if let Some(url) = &a.url
                && (url.len() > MAX_APP_URL || !url.starts_with("https://"))
            {
                return Err("the bundle url must be https".into());
            }
            let mut capabilities = a.capabilities;
            capabilities.sort_unstable();
            capabilities.dedup();
            Some(ActivityManifest { capabilities, ..a })
        }
    };
    let mut permissions = raw.permissions;
    permissions.sort_unstable_by_key(|p| format!("{p:?}"));
    permissions.dedup();
    let mut intents = raw.intents;
    intents.sort_unstable_by_key(|i| format!("{i:?}"));
    intents.dedup();
    let agent = match raw.agent {
        None => None,
        Some(a) => {
            let provider = sanitize_line(a.provider.trim(), MAX_AGENT_LABEL);
            let model = sanitize_line(a.model.trim(), MAX_AGENT_LABEL);
            if provider.is_empty() || model.is_empty() {
                return Err("an agent names its provider and model".into());
            }
            Some(AgentInfo { provider, model })
        }
    };
    Ok(AppManifest {
        name,
        description: raw.description.trim().to_string(),
        icon,
        version: raw.version,
        permissions,
        intents,
        commands,
        activity,
        agent,
    })
}

impl BotInstall {
    pub fn has_permission(&self, p: Permission) -> bool {
        self.permissions.contains(&p)
    }

    pub fn has_intent(&self, i: Intent) -> bool {
        self.intents.contains(&i)
    }

    /// Whether the app sits among the guild's members. One that is only an
    /// activity does not: it is listed with the activities instead.
    pub fn seated(&self) -> bool {
        !self.app.as_ref().is_some_and(AppManifest::activity_only)
    }
}

pub const MAX_BOT_COMMANDS: usize = 25;
pub const MAX_COMMAND_OPTIONS: usize = 8;
pub const MAX_COMMAND_CHOICES: usize = 25;
pub const MAX_COMMAND_ID: usize = 32;
pub const MAX_COMMAND_LABEL: usize = 32;
pub const MAX_COMMAND_DESCRIPTION: usize = 100;
pub const MAX_COMMAND_TEXT: u16 = 1000;
pub const MAX_COMMAND_MEMBERS: u8 = 25;
pub const MAX_COMMAND_REPLY: usize = 2000;
pub const MAX_COMMAND_DATA: usize = 8 * 1024;
/// A declaration as JSON. Every member's Ready carries the set of each app
/// installed in their guilds, and the per-field caps alone allow about 1 MB.
pub const MAX_COMMAND_SET_BYTES: usize = 32 * 1024;
/// Keys in a call chain, the person who started it included.
pub const MAX_CALL_DEPTH: usize = 3;

/// A button a bot puts on its profile card. Declared by the bot on every
/// connect, so it is the bot's code, never the guild's data.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct BotCommand {
    pub id: String,
    pub label: String,
    #[serde(default)]
    pub description: String,
    /// Checked against whoever presses it, by the server: a bot is never sent
    /// roles, so it cannot tell an admin from anyone else.
    #[serde(default)]
    pub permission: Option<Permission>,
    #[serde(default)]
    pub options: Vec<CommandOption>,
    /// Whether another installed app may call it, where the guild allows the
    /// pair. Off unless the bot says so.
    #[serde(default)]
    pub callable_by_apps: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct CommandOption {
    pub id: String,
    pub label: String,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub required: bool,
    pub kind: OptionKind,
    /// Absent unless an earlier choice holds one of these values, so one
    /// command can ask different things per choice.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub when: Option<ShownWhen>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ShownWhen {
    pub option: String,
    pub any_of: Vec<String>,
}

/// Whether `opt` is asked, given the arguments of the options before it.
pub fn option_shown(opt: &CommandOption, earlier: &[CommandArg]) -> bool {
    opt.when.as_ref().is_none_or(|w| {
        earlier.iter().any(|a| {
            a.id == w.option && matches!(&a.value, ArgValue::Choice(c) if w.any_of.contains(c))
        })
    })
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum OptionKind {
    Text { max_len: u16 },
    Integer { min: i64, max: i64 },
    Choice { choices: Vec<Choice> },
    Members { min: u8, max: u8 },
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct Choice {
    pub value: String,
    pub label: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct CommandArg {
    pub id: String,
    pub value: ArgValue,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(tag = "type", content = "value", rename_all = "snake_case")]
pub enum ArgValue {
    Text(String),
    Integer(i64),
    Choice(String),
    /// Pubkeys. The bot gets their names in `Invocation::users`.
    Members(Vec<String>),
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct BotCommandSet {
    pub bot_pubkey: String,
    pub commands: Vec<BotCommand>,
}

/// A press of a bot's button, as the bot receives it: already permitted and
/// checked against the command's options by the server.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct Invocation {
    pub id: Id,
    pub guild_id: Id,
    pub channel_id: Id,
    pub invoker: User,
    pub command: String,
    pub args: Vec<CommandArg>,
    /// Every pubkey a `Members` arg names, under the name this guild knows.
    #[serde(default)]
    pub users: Vec<User>,
    /// Every key the call came through, from whoever started it to the
    /// invoker: `[person]` for a press, `[person, app]` for an app calling.
    #[serde(default)]
    pub via: Vec<String>,
}

impl Invocation {
    fn arg(&self, id: &str) -> Option<&ArgValue> {
        self.args.iter().find(|a| a.id == id).map(|a| &a.value)
    }

    pub fn text(&self, id: &str) -> Option<&str> {
        match self.arg(id) {
            Some(ArgValue::Text(t)) => Some(t),
            _ => None,
        }
    }

    pub fn integer(&self, id: &str) -> Option<i64> {
        match self.arg(id) {
            Some(ArgValue::Integer(n)) => Some(*n),
            _ => None,
        }
    }

    pub fn choice(&self, id: &str) -> Option<&str> {
        match self.arg(id) {
            Some(ArgValue::Choice(c)) => Some(c),
            _ => None,
        }
    }

    pub fn members(&self, id: &str) -> Vec<&User> {
        match self.arg(id) {
            Some(ArgValue::Members(keys)) => keys
                .iter()
                .filter_map(|k| self.users.iter().find(|u| &u.pubkey == k))
                .collect(),
            _ => Vec::new(),
        }
    }
}

impl BotCommand {
    pub fn new(id: &str, label: &str) -> Self {
        Self {
            id: id.to_string(),
            label: label.to_string(),
            description: String::new(),
            permission: None,
            options: Vec::new(),
            callable_by_apps: false,
        }
    }

    pub fn callable_by_apps(mut self) -> Self {
        self.callable_by_apps = true;
        self
    }

    pub fn description(mut self, text: &str) -> Self {
        self.description = text.to_string();
        self
    }

    pub fn requires(mut self, perm: Permission) -> Self {
        self.permission = Some(perm);
        self
    }

    pub fn option(mut self, option: CommandOption) -> Self {
        self.options.push(option);
        self
    }
}

impl CommandOption {
    fn new(id: &str, label: &str, kind: OptionKind) -> Self {
        Self {
            id: id.to_string(),
            label: label.to_string(),
            description: String::new(),
            required: true,
            kind,
            when: None,
        }
    }

    pub fn shown_when(mut self, option: &str, any_of: &[&str]) -> Self {
        self.when = Some(ShownWhen {
            option: option.to_string(),
            any_of: any_of.iter().map(|v| v.to_string()).collect(),
        });
        self
    }

    pub fn text(id: &str, label: &str, max_len: u16) -> Self {
        Self::new(id, label, OptionKind::Text { max_len })
    }

    pub fn integer(id: &str, label: &str, min: i64, max: i64) -> Self {
        Self::new(id, label, OptionKind::Integer { min, max })
    }

    pub fn choice(id: &str, label: &str, choices: &[(&str, &str)]) -> Self {
        let choices = choices
            .iter()
            .map(|(value, label)| Choice {
                value: value.to_string(),
                label: label.to_string(),
            })
            .collect();
        Self::new(id, label, OptionKind::Choice { choices })
    }

    pub fn members(id: &str, label: &str, min: u8, max: u8) -> Self {
        Self::new(id, label, OptionKind::Members { min, max })
    }

    pub fn optional(mut self) -> Self {
        self.required = false;
        self
    }

    pub fn description(mut self, text: &str) -> Self {
        self.description = text.to_string();
        self
    }
}

pub fn is_command_id(s: &str) -> bool {
    !s.is_empty()
        && s.len() <= MAX_COMMAND_ID
        && s.bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_' || b == b'-')
}

fn command_label(kind: &str, raw: &str) -> Result<String, String> {
    let label = sanitize_line(raw, MAX_COMMAND_LABEL);
    let label = label.trim();
    if label.is_empty() {
        return Err(format!("{kind} needs a label"));
    }
    Ok(label.to_string())
}

/// A bot's declaration is untrusted input: it is drawn on every member's
/// screen. One bad command refuses the lot, so a bot author sees why.
pub fn validate_commands(raw: Vec<BotCommand>) -> Result<Vec<BotCommand>, String> {
    if raw.len() > MAX_BOT_COMMANDS {
        return Err(format!(
            "a bot may declare at most {MAX_BOT_COMMANDS} commands"
        ));
    }
    let mut out: Vec<BotCommand> = Vec::with_capacity(raw.len());
    for cmd in raw {
        if !is_command_id(&cmd.id) {
            return Err(format!(
                "command id '{}' must be 1..={MAX_COMMAND_ID} of a-z, 0-9, _ or -",
                cmd.id
            ));
        }
        if out.iter().any(|c| c.id == cmd.id) {
            return Err(format!("command id '{}' is declared twice", cmd.id));
        }
        if cmd.options.len() > MAX_COMMAND_OPTIONS {
            return Err(format!(
                "command '{}' has more than {MAX_COMMAND_OPTIONS} options",
                cmd.id
            ));
        }
        let mut options: Vec<CommandOption> = Vec::with_capacity(cmd.options.len());
        for opt in cmd.options {
            if !is_command_id(&opt.id) || options.iter().any(|o| o.id == opt.id) {
                return Err(format!(
                    "command '{}' has a missing, malformed or repeated option id '{}'",
                    cmd.id, opt.id
                ));
            }
            if let Some(w) = &opt.when {
                let controls = options.iter().find(|o| o.id == w.option);
                let valid = matches!(
                    controls.map(|o| &o.kind),
                    Some(OptionKind::Choice { choices })
                        if !w.any_of.is_empty()
                            && w.any_of.iter().all(|v| choices.iter().any(|c| &c.value == v))
                );
                if !valid {
                    return Err(format!(
                        "option '{}' of command '{}' must depend on values of an earlier choice",
                        opt.id, cmd.id
                    ));
                }
            }
            let kind = match opt.kind {
                OptionKind::Text { max_len } => OptionKind::Text {
                    max_len: max_len.clamp(1, MAX_COMMAND_TEXT),
                },
                OptionKind::Integer { min, max } if min <= max => OptionKind::Integer { min, max },
                OptionKind::Choice { choices }
                    if !choices.is_empty() && choices.len() <= MAX_COMMAND_CHOICES =>
                {
                    let mut kept: Vec<Choice> = Vec::with_capacity(choices.len());
                    for c in choices {
                        if !is_command_id(&c.value) || kept.iter().any(|k| k.value == c.value) {
                            return Err(format!(
                                "option '{}' has a malformed or repeated choice '{}'",
                                opt.id, c.value
                            ));
                        }
                        kept.push(Choice {
                            label: command_label("a choice", &c.label)?,
                            value: c.value,
                        });
                    }
                    OptionKind::Choice { choices: kept }
                }
                OptionKind::Members { min, max } if min <= max && max >= 1 => {
                    let max = max.min(MAX_COMMAND_MEMBERS);
                    OptionKind::Members {
                        min: min.min(max),
                        max,
                    }
                }
                _ => {
                    return Err(format!(
                        "option '{}' of command '{}' has impossible bounds",
                        opt.id, cmd.id
                    ));
                }
            };
            options.push(CommandOption {
                label: command_label("an option", &opt.label)?,
                description: sanitize_line(&opt.description, MAX_COMMAND_DESCRIPTION),
                id: opt.id,
                required: opt.required,
                kind,
                // Checked against the choices above, so what is left is bounded.
                when: opt.when.map(|mut w| {
                    let mut seen: Vec<String> = Vec::new();
                    w.any_of.retain(|v| {
                        let fresh = !seen.contains(v);
                        if fresh {
                            seen.push(v.clone());
                        }
                        fresh
                    });
                    w
                }),
            });
        }
        out.push(BotCommand {
            label: command_label("a command", &cmd.label)?,
            description: sanitize_line(&cmd.description, MAX_COMMAND_DESCRIPTION),
            id: cmd.id,
            permission: cmd.permission,
            options,
            callable_by_apps: cmd.callable_by_apps,
        });
    }
    let size = serde_json::to_vec(&out).map_or(usize::MAX, |j| j.len());
    if size > MAX_COMMAND_SET_BYTES {
        return Err(format!(
            "a bot's commands may take at most {MAX_COMMAND_SET_BYTES} bytes; these take {size}"
        ));
    }
    Ok(out)
}

/// Holds a press to the command's own declaration, returning the arguments in
/// option order. Whether a picked member belongs to the guild is the server's.
pub fn check_args(cmd: &BotCommand, args: Vec<CommandArg>) -> Result<Vec<CommandArg>, String> {
    for (i, a) in args.iter().enumerate() {
        if !cmd.options.iter().any(|o| o.id == a.id) {
            return Err(format!("'{}' has no option '{}'", cmd.label, a.id));
        }
        if args[..i].iter().any(|b| b.id == a.id) {
            return Err(format!("option '{}' was sent twice", a.id));
        }
    }
    let mut out = Vec::with_capacity(cmd.options.len());
    for opt in &cmd.options {
        let given = args
            .iter()
            .find(|a| a.id == opt.id)
            .map(|a| a.value.clone());
        if !option_shown(opt, &out) {
            if given.is_some() {
                return Err(format!("{} doesn't apply to that choice", opt.label));
            }
            continue;
        }
        let value = match (&opt.kind, given) {
            (_, None) => None,
            (OptionKind::Text { max_len }, Some(ArgValue::Text(t))) => {
                let t = sanitize_line(&t, *max_len as usize).trim().to_string();
                (!t.is_empty()).then_some(ArgValue::Text(t))
            }
            (OptionKind::Integer { min, max }, Some(ArgValue::Integer(n))) => {
                if n < *min || n > *max {
                    return Err(format!("{} must be between {min} and {max}", opt.label));
                }
                Some(ArgValue::Integer(n))
            }
            (OptionKind::Choice { choices }, Some(ArgValue::Choice(c))) => {
                if !choices.iter().any(|k| k.value == c) {
                    return Err(format!("{} has no choice '{c}'", opt.label));
                }
                Some(ArgValue::Choice(c))
            }
            (OptionKind::Members { min, max }, Some(ArgValue::Members(keys))) => {
                let mut unique: Vec<String> = Vec::with_capacity(keys.len());
                for k in keys {
                    if !is_pubkey_hex(&k) {
                        return Err(format!("{} names something that is not a key", opt.label));
                    }
                    if !unique.contains(&k) {
                        unique.push(k);
                    }
                }
                if unique.len() < *min as usize || unique.len() > *max as usize {
                    return Err(format!("{} takes {min} to {max} people", opt.label));
                }
                (!unique.is_empty()).then_some(ArgValue::Members(unique))
            }
            _ => return Err(format!("{} got the wrong kind of value", opt.label)),
        };
        match value {
            Some(value) => out.push(CommandArg {
                id: opt.id.clone(),
                value,
            }),
            None if opt.required => return Err(format!("{} is required", opt.label)),
            None => {}
        }
    }
    Ok(out)
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "op", content = "d", rename_all = "snake_case")]
pub enum ClientMessage {
    Identify {
        username: String,
        pubkey: String,
        signature: String,
        /// What the client dialed, as `dial_origin` spells it. Signed, and the
        /// server accepts only the addresses it knows it answers to.
        #[serde(default)]
        origin: String,
        /// Outside the signature on purpose — inferring bot-ness from installs
        /// would let anyone strip a victim's account of human privileges.
        #[serde(default)]
        bot: bool,
        /// Attacker-chosen, so the server trims and strips it and gates nothing
        /// on it. It exists to be counted in a log.
        #[serde(default)]
        client_version: String,
        #[serde(default)]
        progressive_image_uploads: bool,
        #[serde(default)]
        mobile: bool,
    },
    FetchMessages {
        channel_id: Id,
        limit: u32,
        #[serde(default)]
        before_ms: Option<i64>,
    },
    SendFile {
        request_id: Id,
        channel_id: Id,
        name: String,
        data_url: String,
        content: String,
        #[serde(default)]
        reply_to: Option<Id>,
    },
    PinMessage {
        channel_id: Id,
        message_id: Id,
        pinned: bool,
    },
    SearchMessages {
        channel_id: Id,
        request_id: Id,
        query: MessageSearch,
        #[serde(default)]
        offset: u32,
    },
    FetchGuildStickers {
        guild_id: Id,
    },
    CreateGuildSticker {
        guild_id: Id,
        name: String,
        image: String,
    },
    DeleteGuildSticker {
        guild_id: Id,
        sticker_id: Id,
    },
    SendSticker {
        channel_id: Id,
        sticker_id: Id,
    },
    CreatePoll {
        channel_id: Id,
        question: String,
        options: Vec<String>,
        #[serde(default)]
        anonymous: bool,
        #[serde(default)]
        multiple: bool,
        #[serde(default)]
        changeable: bool,
        /// From now; none keeps it open until closed by hand.
        #[serde(default)]
        duration_secs: Option<u32>,
    },
    /// Every choice the voter now holds; empty withdraws the vote.
    VotePoll {
        channel_id: Id,
        message_id: Id,
        choices: Vec<u8>,
    },
    /// Before its end time; the author's or a `ManageMessages` holder's.
    ClosePoll {
        channel_id: Id,
        message_id: Id,
    },
    FetchGuildEvents {
        guild_id: Id,
    },
    /// A new event without `event_id`; `ManageEvents` either way.
    SaveGuildEvent {
        guild_id: Id,
        #[serde(default)]
        event_id: Option<Id>,
        draft: EventDraft,
    },
    DeleteGuildEvent {
        guild_id: Id,
        event_id: Id,
    },
    /// A relay handle and its 32-byte key (base64) for this key's mention
    /// pushes. Sent again after every Ready, which is what keeps it alive.
    RegisterPush {
        handle: String,
        key: String,
    },
    UnregisterPush {
        handle: String,
    },
    /// Whether someone is looking at this client. Per connection; a client
    /// that never says is taken as attended.
    SetAttention {
        attended: bool,
    },
    SetMobilePresence {
        mobile: bool,
    },
    SendMessage {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        image_name: Option<String>,
        channel_id: Id,
        content: String,
        #[serde(default)]
        image: Option<String>,
        #[serde(default)]
        image_preview: Option<String>,
        #[serde(default)]
        reply_to: Option<Id>,
    },
    BeginImageUpload {
        upload_id: Id,
        channel_id: Id,
        content: String,
        preview: String,
        #[serde(default)]
        image_name: Option<String>,
        #[serde(default)]
        reply_to: Option<Id>,
    },
    CompleteImageUpload {
        upload_id: Id,
        image: String,
    },
    CreateGuild {
        name: String,
        #[serde(default)]
        template: Option<String>,
    },
    JoinGuild {
        guild_id: Id,
        #[serde(default)]
        accept: bool,
        #[serde(default)]
        pow_nonce: Option<String>,
    },
    DeleteGuild {
        guild_id: Id,
    },
    SetProfile {
        #[serde(default)]
        avatar: Option<String>,
        #[serde(default)]
        banner: Option<String>,
        #[serde(default)]
        bio: Option<String>,
        #[serde(default)]
        status: Option<String>,
        #[serde(default)]
        custom_status: Option<String>,
        #[serde(default)]
        hide_guild_owner: bool,
        #[serde(default)]
        hide_operator: bool,
        /// See `Profile::updated_at`.
        #[serde(default)]
        updated_at: i64,
    },
    /// Its own message and not a `SetProfile` field: an activity turns over on
    /// every map load, and a profile is edited twice a year.
    SetActivity {
        #[serde(default)]
        activity: Option<Activity>,
    },
    React {
        channel_id: Id,
        message_id: Id,
        emoji: String,
    },
    Typing {
        channel_id: Id,
    },
    CreateGuildEmoji {
        guild_id: Id,
        shortcode: String,
        image: String,
    },
    RenameGuildEmoji {
        guild_id: Id,
        emoji_id: Id,
        shortcode: String,
    },
    DeleteGuildEmoji {
        guild_id: Id,
        emoji_id: Id,
    },
    FetchEmoji {
        images: Vec<String>,
    },
    FetchImagePreviews {
        images: Vec<String>,
    },
    CreateGuildSound {
        guild_id: Id,
        name: String,
        audio: String,
        #[serde(default)]
        emoji: Option<String>,
    },
    /// Sets the name and the emoji together; `None` clears the emoji.
    RenameGuildSound {
        guild_id: Id,
        sound_id: Id,
        name: String,
        #[serde(default)]
        emoji: Option<String>,
    },
    DeleteGuildSound {
        guild_id: Id,
        sound_id: Id,
    },
    PlaySound {
        sound_id: Id,
    },
    SetChannelAccess {
        channel_id: Id,
        #[serde(default)]
        access: Option<ChannelAccess>,
    },
    /// Out of whatever voice channel of this guild they are in, and out of the
    /// SFU with it. They can join again; a kick is what keeps someone out.
    DisconnectVoice {
        guild_id: Id,
        user_pubkey: String,
    },
    MoveVoice {
        user_pubkey: String,
        from_channel_id: Id,
        channel_id: Id,
    },
    SetGuildAccent {
        guild_id: Id,
        #[serde(default)]
        accent: Option<String>,
    },
    /// Operator only. Answered by `ServerAgents`.
    FetchServerAgents,
    /// Operator only. Without `pubkey` it creates one. `api_key` is written
    /// and never read back; `None` keeps the saved one.
    SaveServerAgent {
        #[serde(default)]
        pubkey: Option<String>,
        spec: ServerAgentSpec,
        #[serde(default)]
        api_key: Option<String>,
        /// Written to the agent's profile; `None` leaves it as it is.
        #[serde(default)]
        look: Option<AgentLook>,
    },
    /// Operator only. Uninstalls it everywhere and forgets its keys.
    DeleteServerAgent {
        pubkey: String,
    },
    /// Manage guild. Answered by `GuildIntegrations`.
    SetAppAccess {
        guild_id: Id,
        bot_pubkey: String,
        access: AppAccess,
    },
    /// Operator only. Answered by `ServerSettings`.
    FetchServerSettings,
    /// Operator only. Pinned fields are kept as the launch configuration set them.
    SetServerSettings {
        settings: ServerSettings,
    },
    /// Operator only. Answered by `ServerApps`.
    FetchServerApps,
    /// Operator only.
    SetAppsPolicy {
        policy: AppsPolicy,
    },
    /// Operator only. What `AppsPolicy::Approved` lets guilds install.
    SetAppApproved {
        pubkey: String,
        approved: bool,
    },
    /// Operator only. A ban also removes the app from every guild.
    SetAppBanned {
        pubkey: String,
        banned: bool,
    },
    /// Answered by `OfferedAgents`.
    FetchOfferedAgents,
    InstallBot {
        guild_id: Id,
        bot_pubkey: String,
        name: String,
        permissions: Vec<Permission>,
        intents: Vec<Intent>,
        /// The app's signed manifest event, as JSON. With it the server pins
        /// what was approved; permissions and intents must lie within it.
        #[serde(default)]
        manifest: Option<String>,
    },
    /// Bot only. A signed manifest event; a newer version than a guild pinned
    /// applies at once if it asks for no more, else waits for an admin.
    RegisterManifest {
        event: String,
    },
    ApproveAppUpdate {
        guild_id: Id,
        bot_pubkey: String,
    },
    FetchAppManifest {
        bot_pubkey: String,
    },
    /// Bot only, answering `BundleWanted`: the app's own activity bundle. Who
    /// sends the bytes does not matter; the hash a guild approved does.
    OfferActivityBundle {
        data_url: String,
    },
    /// Manage guild. The bytes must hash to the approved or pending manifest's
    /// `activity.sha256`.
    UploadActivityBundle {
        guild_id: Id,
        bot_pubkey: String,
        data_url: String,
    },
    FetchGuildActivities {
        guild_id: Id,
    },
    /// Starts a joinable instance in a channel. Starting or joining another
    /// one leaves the instance you were in.
    ActivityStart {
        channel_id: Id,
        app: String,
    },
    ActivityJoin {
        instance_id: Id,
        role: ActivityRole,
    },
    ActivityLeave {
        instance_id: Id,
    },
    /// Players and the app's bot only. `to` reaches one participant; without
    /// it, everyone in the instance but the sender. `data` is opaque JSON text.
    ActivitySend {
        instance_id: Id,
        #[serde(default)]
        to: Option<String>,
        data: String,
    },
    FetchActivityInstances {
        channel_id: Id,
    },
    /// Every instance in the guild's channels this member can see.
    FetchGuildActivityInstances {
        guild_id: Id,
    },
    UninstallBot {
        guild_id: Id,
        bot_pubkey: String,
    },
    FetchIntegrations {
        guild_id: Id,
    },
    /// Bot only. Replaces whatever the bot declared before.
    RegisterCommands {
        commands: Vec<BotCommand>,
    },
    InvokeCommand {
        guild_id: Id,
        channel_id: Id,
        bot_pubkey: String,
        command: String,
        #[serde(default)]
        args: Vec<CommandArg>,
        /// From a bot: the invocation it is handling, which carries the chain
        /// and the person whose permission the call is also held to.
        #[serde(default)]
        parent: Option<Id>,
    },
    /// Bot only. Reaches whoever invoked, once, and is never stored. `data` is
    /// JSON text for an app that called, so it need not parse prose.
    RespondToCommand {
        invocation_id: Id,
        content: String,
        #[serde(default)]
        data: Option<String>,
    },
    /// Manage guild. The curators whose app blocklists this guild follows;
    /// none is followed unless an admin adds it.
    SetGuildBlocklists {
        guild_id: Id,
        curators: Vec<String>,
    },
    /// A curator's signed list, fetched from relays by a client. Kept only if
    /// some guild here follows that curator, and only if newer.
    UploadBlocklist {
        event: String,
    },
    /// Manage guild. Which installed apps this one may call.
    SetAppCalls {
        guild_id: Id,
        bot_pubkey: String,
        may_call: Vec<String>,
    },
    /// Manage guild. How an installed app looks in this guild only. An empty
    /// name goes back to the app's own; pictures are data URLs or held `media:`.
    SetAppLook {
        guild_id: Id,
        bot_pubkey: String,
        name: String,
        look: GuildLook,
    },
    CreateRole {
        guild_id: Id,
        name: String,
        #[serde(default)]
        color: Option<String>,
        permissions: Vec<Permission>,
    },
    UpdateRole {
        guild_id: Id,
        role_id: Id,
        name: String,
        #[serde(default)]
        color: Option<String>,
        permissions: Vec<Permission>,
    },
    DeleteRole {
        guild_id: Id,
        role_id: Id,
    },
    AssignRole {
        guild_id: Id,
        role_id: Id,
        user_pubkey: String,
    },
    UnassignRole {
        guild_id: Id,
        role_id: Id,
        user_pubkey: String,
    },
    AdjustXp {
        guild_id: Id,
        user_pubkey: String,
        change: XpChange,
    },
    SetGuildVisibility {
        guild_id: Id,
        visibility: GuildVisibility,
    },
    CreateInvite {
        guild_id: Id,
        #[serde(default)]
        rotate: bool,
        #[serde(default)]
        expires_in_secs: Option<u64>,
        #[serde(default)]
        max_uses: Option<u32>,
    },
    UpdateUsername {
        username: String,
    },
    /// The channels whose position changed, each at most once. A never-reordered
    /// guild has every channel at 0, so its first reorder names them all.
    ReorderChannels {
        guild_id: Id,
        positions: Vec<(Id, u32)>,
    },
    /// Every role of the guild, top first. The whole list rather than a move,
    /// so two managers dragging at once cannot leave two roles on one position.
    ReorderRoles {
        guild_id: Id,
        order: Vec<Id>,
    },
    JoinByInvite {
        code: String,
        #[serde(default)]
        accept: bool,
        #[serde(default)]
        pow_nonce: Option<String>,
    },
    KickMember {
        guild_id: Id,
        user_pubkey: String,
    },
    BanMember {
        guild_id: Id,
        user_pubkey: String,
    },
    UnbanMember {
        guild_id: Id,
        user_pubkey: String,
    },
    FetchBans {
        guild_id: Id,
        #[serde(default)]
        after: Option<String>,
        #[serde(default)]
        limit: Option<u16>,
    },
    LeaveGuild {
        guild_id: Id,
    },
    CreateChannel {
        #[serde(default)]
        user_limit: u16,
        guild_id: Id,
        name: String,
        kind: ChannelKind,
        #[serde(default)]
        topic: Option<String>,
        #[serde(default)]
        divider: DividerStyle,
    },
    /// Changes only what it names: every `None` keeps the channel's current value,
    /// so two edits in flight cannot undo each other.
    UpdateChannel {
        channel_id: Id,
        #[serde(default)]
        divider: Option<DividerStyle>,
        #[serde(default)]
        name: Option<String>,
        /// `Some("")` clears the topic.
        #[serde(default)]
        topic: Option<String>,
        #[serde(default)]
        read_only: Option<bool>,
        #[serde(default)]
        position: Option<u32>,
        #[serde(default)]
        slowmode_secs: Option<u32>,
        #[serde(default)]
        user_limit: Option<u16>,
        #[serde(default)]
        markdown: Option<bool>,
    },
    DeleteChannel {
        channel_id: Id,
    },
    DeleteMessage {
        channel_id: Id,
        message_id: Id,
    },
    /// Only the author's own, and only where they could still post it.
    EditMessage {
        channel_id: Id,
        message_id: Id,
        content: String,
    },
    TransferOwnership {
        guild_id: Id,
        new_owner_pubkey: String,
    },
    SetGuildProfile {
        guild_id: Id,
        /// Alone among these fields, `None` keeps the current name rather than
        /// clearing it — a guild with no name is not a state that exists.
        #[serde(default)]
        name: Option<String>,
        #[serde(default)]
        description: Option<String>,
        #[serde(default)]
        icon_image: Option<String>,
        #[serde(default)]
        banner: Option<String>,
    },
    SetGuildRetention {
        guild_id: Id,
        #[serde(default)]
        days: Option<u32>,
    },
    SetJoinGate {
        guild_id: Id,
        gate: JoinGate,
        #[serde(default)]
        rules: Option<String>,
    },
    SetPanicMode {
        guild_id: Id,
        on: bool,
    },
    /// Operators only. `None` returns everyone to the system guilds.
    SetDefaultGuild {
        #[serde(default)]
        guild_id: Option<Id>,
    },
    SetGuildLeveling {
        guild_id: Id,
        leveling: Leveling,
    },
    FetchAuditLog {
        guild_id: Id,
    },
    FetchCatalog {
        #[serde(default)]
        offset: u32,
        #[serde(default)]
        limit: u32,
    },
    SetScreenShare {
        channel_id: Id,
        sharing: bool,
    },
    SetScreenWatching {
        sharers: Vec<String>,
    },
    SetCameraWatching {
        cameras: Vec<String>,
    },
    JoinVoice {
        channel_id: Id,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        preferences: Option<VoicePreferences>,
    },
    LeaveVoice,
    RefreshMediaToken {
        channel_id: Id,
        route_revision: u32,
        kind: MediaTokenKind,
        request_id: u64,
    },
    VoiceConnectionReport {
        channel_id: Id,
        route_revision: u32,
        connected: bool,
    },
    ConnectionRouteReport {
        channel_id: Id,
        gateway: String,
        voice_send: Option<String>,
        voice_receive: Option<String>,
    },
    SetVoiceMute {
        muted: bool,
        deafened: bool,
    },
    SetSpeaking {
        speaking: bool,
    },
    ShareMediaKey {
        channel_id: Id,
        to: String,
        epoch: u32,
        blob: String,
    },
    /// Publishes on the webview's existing screen-room identity. Do not "fix"
    /// this by minting a `#camera` one — see trap 10 in `CLAUDE.md`.
    SetCamera {
        on: bool,
    },
}

/// A STUN or TURN server a client hands its ICE agent, in the shape
/// `RTCIceServer` takes. A host behind NAT gets one from the rendezvous so
/// friends reach its SFU through the relay; the relay sees only ciphertext.
#[derive(Debug, Serialize, Deserialize, Clone, PartialEq, Eq, Default)]
pub struct IceServer {
    pub urls: Vec<String>,
    #[serde(default)]
    pub username: String,
    #[serde(default)]
    pub credential: String,
}

/// The URLs alone, for a log line: the credentials never leave the client.
pub fn ice_urls(servers: &[IceServer]) -> Vec<&str> {
    servers
        .iter()
        .flat_map(|s| s.urls.iter().map(String::as_str))
        .collect()
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "op", content = "d", rename_all = "snake_case")]
pub enum ServerMessage {
    FileUploadResult {
        request_id: Id,
        error: Option<String>,
    },
    MessagePin {
        channel_id: Id,
        message_id: Id,
        pinned: bool,
    },
    MessageSearchResults {
        channel_id: Id,
        request_id: Id,
        messages: Vec<Message>,
    },
    GuildStickers {
        guild_id: Id,
        stickers: Vec<GuildEmoji>,
    },
    Hello {
        nonce: String,
        /// Set by a Gromi gateway; a Discordia one leaves it out and checks only the old login domain.
        #[serde(default)]
        gromi: bool,
    },
    Ready {
        #[serde(default)]
        chat_tools: bool,
        #[serde(default)]
        polls: bool,
        #[serde(default)]
        events: bool,
        #[serde(default)]
        image_previews: bool,
        #[serde(default)]
        progressive_image_uploads: bool,
        #[serde(default)]
        media_token_refresh: bool,
        #[serde(default)]
        mobile_presence_updates: bool,
        user: User,
        guilds: Vec<Guild>,
        channels: Vec<Channel>,
        members: Vec<Member>,
        voice_states: Vec<VoiceState>,
        #[serde(default)]
        catalog: Vec<GuildSummary>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        catalog_total: Option<u32>,
        #[serde(default)]
        profiles: Vec<Profile>,
        #[serde(default)]
        roles: Vec<Role>,
        #[serde(default)]
        emojis: Vec<GuildEmoji>,
        #[serde(default)]
        sounds: Vec<GuildSound>,
        #[serde(default)]
        activities: Vec<UserActivity>,
        #[serde(default)]
        bot_commands: Vec<BotCommandSet>,
        #[serde(default)]
        operator: bool,
        /// The guild a connection opens when it has none of its own to return to.
        #[serde(default)]
        default_guild: Option<Id>,
        #[serde(default)]
        server: ServerInfo,
        /// Newest message time (ms) per text channel with any. Read marks are
        /// the client's alone; this is what it compares them against.
        #[serde(default)]
        latest_messages: std::collections::HashMap<Id, i64>,
    },
    GuildEmojis {
        guild_id: Id,
        emojis: Vec<GuildEmoji>,
    },
    GuildSounds {
        guild_id: Id,
        sounds: Vec<GuildSound>,
    },
    SoundPlayed {
        channel_id: Id,
        user_pubkey: String,
        sound_id: Id,
    },
    EmojiBlobs {
        blobs: Vec<EmojiBlob>,
    },
    ImagePreviews {
        blobs: Vec<ImagePreviewBlob>,
    },
    MessageHistory {
        channel_id: Id,
        messages: Vec<Message>,
    },
    MessageCreate(Message),
    GuildJoined {
        guild: Guild,
        channels: Vec<Channel>,
        members: Vec<Member>,
        #[serde(default)]
        roles: Vec<Role>,
        #[serde(default)]
        emojis: Vec<GuildEmoji>,
        #[serde(default)]
        sounds: Vec<GuildSound>,
        #[serde(default)]
        voice_states: Vec<VoiceState>,
        #[serde(default)]
        latest_messages: std::collections::HashMap<Id, i64>,
    },
    GuildDelete {
        guild_id: Id,
    },
    GuildCatalog {
        guilds: Vec<GuildSummary>,
        #[serde(default)]
        offset: u32,
        #[serde(default)]
        total: u32,
    },
    ProfileUpdate(Profile),
    ActivityUpdate(UserActivity),
    MemberJoin(Member),
    MemberLeave {
        guild_id: Id,
        user_pubkey: String,
    },
    MemberUpdate(Member),
    MemberRemove {
        guild_id: Id,
        user_pubkey: String,
    },
    GuildRoles {
        guild_id: Id,
        roles: Vec<Role>,
    },
    GuildInvite {
        guild_id: Id,
        code: String,
        #[serde(default)]
        expires_at_ms: Option<i64>,
        #[serde(default)]
        max_uses: Option<u32>,
        #[serde(default)]
        uses: u32,
    },
    GuildBans {
        guild_id: Id,
        #[serde(default)]
        after: Option<String>,
        #[serde(default)]
        next: Option<String>,
        users: Vec<User>,
    },
    /// Moderators with a cached page need the same delta as the caller.
    GuildBanUpdate {
        guild_id: Id,
        user: User,
        banned: bool,
    },
    JoinChallenge {
        guild_id: Id,
        #[serde(default)]
        guild_name: Option<String>,
        gate: JoinGate,
        #[serde(default)]
        rules: Option<String>,
        #[serde(default)]
        pow_challenge: Option<String>,
        #[serde(default)]
        pow_difficulty: Option<u32>,
        #[serde(default)]
        invite_code: Option<String>,
    },
    AuditLog {
        guild_id: Id,
        entries: Vec<AuditEntry>,
    },
    ChannelCreate(Channel),
    ChannelUpdate(Channel),
    ChannelDelete {
        guild_id: Id,
        channel_id: Id,
    },
    MessageDelete {
        channel_id: Id,
        message_id: Id,
    },
    /// Also sent to an editor whose edit was refused, carrying what is stored,
    /// so a client that showed the edit early puts the message back.
    MessageUpdate {
        channel_id: Id,
        message_id: Id,
        content: String,
        #[serde(default)]
        edited_at: Option<DateTime<Utc>>,
    },
    /// One person's toggle, not the list: the list grows with every member who
    /// reacts, and each toggle sent it whole to the room.
    ReactionUpdate {
        channel_id: Id,
        message_id: Id,
        emoji: String,
        user_pubkey: String,
        added: bool,
    },
    /// The whole list as this receiver may see it: an event hosted in a
    /// channel they cannot see is left out (trap 30).
    GuildEvents {
        guild_id: Id,
        events: Vec<GuildEvent>,
    },
    /// `mine` rides only the copy sent to the voter: an anonymous poll tells nobody else.
    PollUpdate {
        channel_id: Id,
        message_id: Id,
        counts: Vec<u32>,
        #[serde(default)]
        voters: Vec<Vec<String>>,
        #[serde(default)]
        closed_at: Option<DateTime<Utc>>,
        #[serde(default)]
        mine: Option<Vec<u8>>,
    },
    TypingUpdate {
        channel_id: Id,
        user_pubkey: String,
        username: String,
    },
    GuildUpdate(Guild),
    DefaultGuild {
        #[serde(default)]
        guild_id: Option<Id>,
    },
    /// Only ever sent to operators.
    ServerSettings {
        view: ServerSettingsView,
    },
    /// To everyone, whenever the operator changes it.
    ServerInfo(ServerInfo),
    /// Only ever sent to operators.
    ServerAgents {
        agents: Vec<ServerAgentView>,
    },
    /// Only ever sent to operators: every app in every guild, and the rules.
    ServerApps {
        policy: AppsPolicy,
        approved: Vec<String>,
        banned: Vec<String>,
        installs: Vec<ServerAppInstall>,
    },
    OfferedAgents {
        agents: Vec<OfferedAgent>,
    },
    GuildIntegrations {
        guild_id: Id,
        bots: Vec<BotInstall>,
    },
    /// The latest manifest event this host has seen from that bot, if any.
    AppManifestEvent {
        bot_pubkey: String,
        event: Option<String>,
    },
    /// To an app's bot: a guild approved this bundle and the host lacks it.
    BundleWanted {
        sha256: String,
    },
    /// To an app's bot: a guild uninstalled it. `remaining` lists the guilds
    /// here that still have it, so an app serving many hosts knows when to leave.
    AppUninstalled {
        guild_id: Id,
        #[serde(default)]
        remaining: Vec<Id>,
    },
    /// Activities whose bundle this host holds, for any member.
    GuildActivities {
        guild_id: Id,
        activities: Vec<GuildActivity>,
    },
    /// To a guild's managers: who it follows and what each curator lists.
    GuildBlocklists {
        guild_id: Id,
        curators: Vec<String>,
        lists: Vec<AppBlocklist>,
    },
    /// Every instance running in a channel, to everyone who can see it.
    ActivityInstances {
        channel_id: Id,
        instances: Vec<ActivityInstance>,
    },
    /// The reply to `FetchGuildActivityInstances`: it replaces what the client
    /// held for every channel of that guild, so a game that ended is dropped.
    GuildActivityInstances {
        guild_id: Id,
        instances: Vec<ActivityInstance>,
    },
    /// To the socket that sent `ActivityStart`, so it binds its window to the
    /// instance it made rather than guessing among a channel's instances.
    ActivityStarted {
        instance: ActivityInstance,
    },
    ActivityEvent {
        instance_id: Id,
        from: String,
        data: String,
    },
    BotCommands(BotCommandSet),
    CommandInvoked(Invocation),
    CommandResponse {
        invocation_id: Id,
        bot_pubkey: String,
        channel_id: Id,
        content: String,
        #[serde(default)]
        data: Option<String>,
    },
    ScreenShareState {
        channel_id: Id,
        sharers: Vec<String>,
    },
    VoiceStateUpdate(VoiceState),
    MediaKey {
        channel_id: Id,
        from: String,
        epoch: u32,
        blob: String,
    },
    VoiceToken {
        channel_id: Id,
        livekit_url: String,
        #[serde(default)]
        voice_location: Option<String>,
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        alternate_urls: Vec<String>,
        #[serde(default)]
        route_revision: u32,
        token: String,
        #[serde(default)]
        ice_servers: Vec<IceServer>,
    },
    VoiceRouteChanged {
        livekit_url: String,
        reason: String,
    },
    ConnectionRouteUpdate {
        channel_id: Id,
        user_pubkey: String,
        gateway: String,
        voice_send: Option<String>,
        voice_receive: Option<String>,
    },
    MediaToken {
        channel_id: Id,
        route_revision: u32,
        kind: MediaTokenKind,
        request_id: u64,
        token: String,
        #[serde(default)]
        ice_servers: Vec<IceServer>,
    },
    ScreenToken {
        channel_id: Id,
        livekit_url: String,
        #[serde(default)]
        route_revision: u32,
        token: String,
        #[serde(default)]
        audio_token: String,
        #[serde(default)]
        video_token: String,
        #[serde(default)]
        viewer_token: String,
        #[serde(default)]
        ice_servers: Vec<IceServer>,
    },
    Error {
        message: String,
    },
}

#[cfg(test)]
mod identify_wire_tests {
    use super::ClientMessage;

    #[test]
    fn join_challenges_accept_legacy_messages_and_round_trip_guild_names() {
        let old = serde_json::json!({ "op": "join_challenge", "d": {
            "guild_id": "00000000-0000-0000-0000-000000000001",
            "gate": "rules", "rules": "Be nice.", "invite_code": "private-invite"
        }});
        let legacy: super::ServerMessage = serde_json::from_value(old.clone()).unwrap();
        assert!(matches!(
            legacy,
            super::ServerMessage::JoinChallenge {
                guild_name: None,
                ..
            }
        ));
        let mut named = old;
        named["d"]["guild_name"] = serde_json::json!("Private community");
        let challenge: super::ServerMessage = serde_json::from_value(named.clone()).unwrap();
        assert!(
            matches!(&challenge, super::ServerMessage::JoinChallenge { guild_name: Some(name), .. } if name == "Private community")
        );
        let encoded = serde_json::to_value(challenge).unwrap();
        assert_eq!(encoded["d"]["guild_name"], named["d"]["guild_name"]);
        assert_eq!(encoded["d"]["invite_code"], named["d"]["invite_code"]);
    }

    #[test]
    fn older_voice_tokens_have_no_alternatives_and_use_the_initial_route() {
        let old = serde_json::json!({ "op": "voice_token", "d": {
            "channel_id": "00000000-0000-0000-0000-000000000001",
            "livekit_url": "ws://host:7880", "token": "voice" } });
        let token: super::ServerMessage = serde_json::from_value(old).unwrap();
        assert!(matches!(token, super::ServerMessage::VoiceToken {
            alternate_urls, route_revision: 0, .. } if alternate_urls.is_empty()));
    }

    #[test]
    fn legacy_voice_states_have_no_reported_screen_viewers() {
        let old = serde_json::json!({
            "user_pubkey": "alice", "guild_id": "00000000-0000-0000-0000-000000000001",
            "channel_id": null, "muted": false, "deafened": false, "speaking": false
        });
        let state: super::VoiceState = serde_json::from_value(old).unwrap();
        assert!(state.screen_watching.is_empty());
    }

    #[test]
    fn ready_negotiates_chat_tools_without_breaking_legacy_hosts() {
        let mut frame = serde_json::json!({
            "op": "ready",
            "d": { "user": { "pubkey": "alice", "username": "Alice" },
                "guilds": [], "channels": [], "members": [], "voice_states": [] }
        });
        let legacy: super::ServerMessage = serde_json::from_value(frame.clone()).unwrap();
        assert!(matches!(
            legacy,
            super::ServerMessage::Ready {
                chat_tools: false,
                image_previews: false,
                progressive_image_uploads: false,
                media_token_refresh: false,
                mobile_presence_updates: false,
                polls: false,
                ..
            }
        ));
        frame["d"]["chat_tools"] = serde_json::json!(true);
        frame["d"]["image_previews"] = serde_json::json!(true);
        frame["d"]["progressive_image_uploads"] = serde_json::json!(true);
        frame["d"]["media_token_refresh"] = serde_json::json!(true);
        frame["d"]["mobile_presence_updates"] = serde_json::json!(true);
        frame["d"]["polls"] = serde_json::json!(true);
        let current: super::ServerMessage = serde_json::from_value(frame).unwrap();
        assert!(matches!(
            current,
            super::ServerMessage::Ready {
                chat_tools: true,
                image_previews: true,
                progressive_image_uploads: true,
                media_token_refresh: true,
                mobile_presence_updates: true,
                polls: true,
                ..
            }
        ));
    }

    #[test]
    fn a_poll_is_trimmed_bounded_and_has_no_two_answers_alike() {
        let answers = |a: &[&str]| a.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        assert_eq!(
            super::validate_poll("  Lunch?  ", &answers(&[" Pizza\n night ", "Tacos"])),
            Ok(("Lunch?".to_string(), answers(&["Pizza night", "Tacos"])))
        );
        assert!(super::validate_poll("", &answers(&["a", "b"])).is_err());
        assert!(super::validate_poll("q", &answers(&["only"])).is_err());
        assert!(super::validate_poll("q", &answers(&["a", " "])).is_err());
        assert!(super::validate_poll("q", &answers(&["Yes", "yes"])).is_err());
        let eleven: Vec<String> = (0..11).map(|i| i.to_string()).collect();
        assert!(super::validate_poll("q", &eleven).is_err());
        let long = "x".repeat(super::POLL_OPTION_CHARS + 1);
        assert!(super::validate_poll("q", &[long, "b".into()]).is_err());
        let question = "é".repeat(super::POLL_QUESTION_CHARS);
        assert!(super::validate_poll(&question, &answers(&["a", "b"])).is_ok());
    }

    #[test]
    fn choices_are_sorted_unique_in_range_and_single_unless_multiple() {
        assert_eq!(
            super::normalize_choices(&[2, 0, 2], 3, true),
            Ok(vec![0, 2])
        );
        assert_eq!(super::normalize_choices(&[], 3, false), Ok(vec![]));
        assert!(super::normalize_choices(&[3], 3, true).is_err());
        assert!(super::normalize_choices(&[0, 1], 3, false).is_err());
        assert_eq!(super::normalize_choices(&[1, 1], 3, false), Ok(vec![1]));
    }

    fn event(repeat: super::EventRepeat, start: &str, hours: i64) -> super::GuildEvent {
        let starts_at: chrono::DateTime<chrono::Utc> = start.parse().unwrap();
        super::GuildEvent {
            id: uuid::Uuid::nil(),
            guild_id: uuid::Uuid::nil(),
            name: "Game night".into(),
            description: String::new(),
            starts_at,
            ends_at: starts_at + chrono::Duration::hours(hours),
            channel_id: None,
            repeat,
            cover: None,
            created_by: "a".into(),
            all_day: false,
        }
    }

    fn at(s: &str) -> chrono::DateTime<chrono::Utc> {
        s.parse().unwrap()
    }

    #[test]
    fn a_one_off_event_is_upcoming_then_live_then_gone() {
        let e = event(super::EventRepeat::Never, "2026-11-20T20:00:00Z", 2);
        assert_eq!(
            e.occurrence(at("2026-11-19T00:00:00Z")).map(|o| o.0),
            Some(e.starts_at)
        );
        assert!(!e.is_live(at("2026-11-20T19:59:59Z")));
        assert!(e.is_live(at("2026-11-20T21:59:59Z")));
        assert!(!e.is_live(at("2026-11-20T22:00:00Z")));
        assert_eq!(e.occurrence(at("2026-11-20T22:00:00Z")), None);
    }

    #[test]
    fn a_repeating_event_moves_to_its_current_or_next_run() {
        let weekly = event(super::EventRepeat::Weekly, "2026-11-02T20:00:00Z", 2);
        assert_eq!(
            weekly.occurrence(at("2026-11-17T12:00:00Z")).map(|o| o.0),
            Some(at("2026-11-23T20:00:00Z"))
        );
        assert!(weekly.is_live(at("2026-11-16T21:00:00Z")));
        let daily = event(super::EventRepeat::Daily, "2026-11-01T09:00:00Z", 1);
        assert_eq!(
            daily.occurrence(at("2026-11-17T09:30:00Z")),
            Some((at("2026-11-17T09:00:00Z"), at("2026-11-17T10:00:00Z")))
        );
        let monthly = event(super::EventRepeat::Monthly, "2026-01-31T18:00:00Z", 3);
        assert_eq!(
            monthly.occurrence(at("2026-02-15T00:00:00Z")).map(|o| o.0),
            Some(at("2026-02-28T18:00:00Z")),
            "a month without the 31st takes its last day"
        );
        let birthday = event(super::EventRepeat::Yearly, "2028-02-29T00:00:00Z", 24);
        assert_eq!(
            birthday.occurrence(at("2030-06-01T00:00:00Z")).map(|o| o.0),
            Some(at("2031-02-28T00:00:00Z")),
            "a leap-day birthday falls on the 28th in other years"
        );
        assert!(birthday.is_live(at("2032-02-29T12:00:00Z")));
        let yearly = event(super::EventRepeat::Yearly, "2020-11-17T00:00:00Z", 24);
        assert_eq!(
            yearly.occurrence(at("2026-11-18T00:00:00Z")).map(|o| o.0),
            Some(at("2027-11-17T00:00:00Z")),
            "the day after this year's run, the next is a year on"
        );
    }

    #[test]
    fn a_draft_is_trimmed_and_each_run_ends_before_the_next() {
        let draft = |repeat, hours| super::EventDraft {
            name: "  Game   night ".into(),
            description: " bring snacks ".into(),
            starts_at: at("2026-11-20T20:00:00Z"),
            ends_at: at("2026-11-20T20:00:00Z") + chrono::Duration::hours(hours),
            channel_id: None,
            repeat,
            cover: None,
            all_day: false,
        };
        let ok = draft(super::EventRepeat::Never, 3).validated().unwrap();
        assert_eq!(
            (ok.name.as_str(), ok.description.as_str()),
            ("Game night", "bring snacks")
        );
        assert!(draft(super::EventRepeat::Never, 0).validated().is_err());
        assert!(draft(super::EventRepeat::Daily, 25).validated().is_err());
        assert!(
            draft(super::EventRepeat::Weekly, 7 * 24 + 1)
                .validated()
                .is_err()
        );
        let mut blank = draft(super::EventRepeat::Never, 1);
        blank.name = "   ".into();
        assert!(blank.validated().is_err());
    }

    #[test]
    fn a_message_without_a_poll_reads_and_writes_as_before() {
        let json = serde_json::json!({
            "id": uuid::Uuid::nil(), "channel_id": uuid::Uuid::nil(),
            "author": { "pubkey": "a", "username": "A" },
            "content": "hi", "created_at": "2026-11-17T00:00:00Z"
        });
        let message: super::Message = serde_json::from_value(json).unwrap();
        assert_eq!(message.poll, None);
        assert!(!serde_json::to_string(&message).unwrap().contains("poll"));
        let open = super::Poll {
            counts: vec![1, 2],
            ..Default::default()
        };
        let now = chrono::Utc::now();
        assert!(open.is_open(now));
        assert_eq!(open.total(), 3);
        let ended = super::Poll {
            closes_at: Some(now),
            ..Default::default()
        };
        assert!(!ended.is_open(now));
    }

    #[test]
    fn a_server_info_without_push_still_parses() {
        let mut frame = serde_json::json!({ "op": "server_info", "d": { "name": "Casa" } });
        let legacy: super::ServerMessage = serde_json::from_value(frame.clone()).unwrap();
        assert!(
            matches!(legacy, super::ServerMessage::ServerInfo(ref info) if info.push.is_none())
        );
        frame["d"]["push"] = serde_json::json!(super::push::DEFAULT_PUSH_RELAY);
        let current: super::ServerMessage = serde_json::from_value(frame).unwrap();
        assert!(matches!(current, super::ServerMessage::ServerInfo(ref info)
            if info.push.as_deref() == Some(super::push::DEFAULT_PUSH_RELAY)));

        let ready = serde_json::json!({
            "op": "ready",
            "d": { "user": { "pubkey": "alice", "username": "Alice" },
                "guilds": [], "channels": [], "members": [], "voice_states": [],
                "server": { "name": null } }
        });
        let legacy: super::ServerMessage = serde_json::from_value(ready).unwrap();
        assert!(
            matches!(legacy, super::ServerMessage::Ready { ref server, .. } if server.push.is_none())
        );
    }

    #[test]
    fn push_registration_and_attention_round_trip() {
        let cases = [
            (
                ClientMessage::RegisterPush {
                    handle: "h".into(),
                    key: "k".into(),
                },
                r#"{"op":"register_push","d":{"handle":"h","key":"k"}}"#,
            ),
            (
                ClientMessage::UnregisterPush { handle: "h".into() },
                r#"{"op":"unregister_push","d":{"handle":"h"}}"#,
            ),
            (
                ClientMessage::SetAttention { attended: false },
                r#"{"op":"set_attention","d":{"attended":false}}"#,
            ),
        ];
        for (msg, wire) in cases {
            assert_eq!(serde_json::to_string(&msg).unwrap(), wire);
            let back: ClientMessage = serde_json::from_str(wire).unwrap();
            assert_eq!(serde_json::to_string(&back).unwrap(), wire);
        }
    }

    #[test]
    fn older_voice_grants_without_ice_servers_still_parse() {
        let old = serde_json::json!({
            "op": "voice_token",
            "d": { "channel_id": "00000000-0000-0000-0000-000000000001", "livekit_url": "wss://sfu", "token": "main" }
        });
        let grant: super::ServerMessage = serde_json::from_value(old).expect("legacy grant parses");
        assert!(
            matches!(grant, super::ServerMessage::VoiceToken { ice_servers, .. } if ice_servers.is_empty())
        );
    }

    #[test]
    fn older_screen_grants_without_an_external_viewer_still_parse() {
        let old = serde_json::json!({
            "op": "screen_token",
            "d": { "channel_id": "00000000-0000-0000-0000-000000000001", "livekit_url": "wss://sfu", "token": "main", "audio_token": "audio", "video_token": "video" }
        });
        let grant: super::ServerMessage = serde_json::from_value(old).expect("legacy grant parses");
        assert!(
            matches!(grant, super::ServerMessage::ScreenToken { viewer_token, .. } if viewer_token.is_empty())
        );
    }

    #[test]
    fn older_members_default_to_desktop_presence() {
        let member: super::Member = serde_json::from_value(serde_json::json!({
            "user": { "pubkey": "alice", "username": "Alice" },
            "guild_id": super::Id::nil(), "online": true
        }))
        .unwrap();
        assert!(member.online);
        assert!(!member.mobile);
    }

    #[test]
    fn an_identify_without_a_version_still_parses() {
        let old = r#"{
            "op": "identify",
            "d": {
                "username": "alice",
                "pubkey": "ab",
                "signature": "cd",
                "bot": false
            }
        }"#;
        let msg: ClientMessage =
            serde_json::from_str(old).expect("an older client's handshake still parses");
        match msg {
            ClientMessage::Identify {
                username,
                client_version,
                mobile,
                ..
            } => {
                assert_eq!(username, "alice", "the fields that were there survive");
                assert!(!mobile, "older clients keep desktop presence");
                assert!(
                    client_version.is_empty(),
                    "an absent version is empty — 'it did not say', not a version"
                );
            }
            other => panic!("parsed as {other:?}"),
        }
    }
}

#[cfg(test)]
mod voice_join_tests {
    use super::*;

    #[test]
    fn older_voice_joins_parse_without_preferences() {
        let channel_id = Id::new_v4();
        let json = serde_json::to_string(&ClientMessage::JoinVoice {
            channel_id,
            preferences: None,
        })
        .unwrap();
        assert!(!json.contains("preferences"));
        match serde_json::from_str::<ClientMessage>(&json).unwrap() {
            ClientMessage::JoinVoice {
                channel_id: received,
                preferences,
            } => {
                assert_eq!(received, channel_id);
                assert_eq!(preferences, None);
            }
            other => panic!("unexpected frame: {other:?}"),
        }
    }
}

#[cfg(test)]
mod origin_tests {
    use super::*;

    #[test]
    fn every_spelling_of_one_gateway_is_one_origin() {
        assert_eq!(
            dial_origin("ws://Example.COM/gateway").as_deref(),
            Some("example.com:80")
        );
        assert_eq!(
            dial_origin("wss://example.com").as_deref(),
            Some("example.com:443")
        );
        assert_eq!(
            dial_origin("ws://192.168.0.5:9000/gateway").as_deref(),
            Some("192.168.0.5:9000")
        );
        assert_eq!(
            dial_origin("http://[::1]:9000").as_deref(),
            Some("[::1]:9000")
        );
        assert_eq!(
            dial_origin("example.com:9000"),
            None,
            "a scheme is required"
        );
    }

    #[test]
    fn an_operator_may_write_a_bare_host() {
        assert_eq!(
            host_origin("Chat.Example.com", 9000).as_deref(),
            Some("chat.example.com:9000")
        );
        assert_eq!(
            host_origin("chat.example.com:443", 9000).as_deref(),
            Some("chat.example.com:443")
        );
        assert_eq!(
            host_origin("wss://chat.example.com", 9000).as_deref(),
            Some("chat.example.com:443")
        );
        assert_eq!(host_origin("[::1]", 9000).as_deref(), Some("[::1]:9000"));
        assert_eq!(host_origin("", 9000), None);
    }

    #[test]
    fn a_quic_origin_is_case_insensitive() {
        assert_eq!(quic_origin(" ABCDEF "), "quic:abcdef");
    }

    #[test]
    fn a_share_string_round_trips_and_tolerates_sloppy_input() {
        let key = "ab".repeat(32);
        let addrs = vec![
            "192.168.1.5:4433".to_string(),
            "https://relay.example/".into(),
        ];
        let share = format_quic_share(&key, &addrs);
        assert_eq!(
            share,
            format!("quic://{key}@192.168.1.5:4433;https://relay.example/")
        );
        assert_eq!(
            parse_quic_share(&format!(
                "  {} ",
                share
                    .to_uppercase()
                    .replace("HTTPS://RELAY.EXAMPLE/", "https://relay.example/")
            )),
            Some(QuicShare {
                key: key.clone(),
                addrs: addrs.clone()
            })
        );
        assert_eq!(
            parse_quic_share(&format!("quic://{key}")),
            Some(QuicShare {
                key: key.clone(),
                addrs: vec![]
            }),
            "a bare key is a share that needs a relay"
        );
        assert_eq!(parse_quic_share("quic://@1.2.3.4:1"), None);
        assert_eq!(parse_quic_share("quic://not a key@1.2.3.4:1"), None);
        assert_eq!(parse_quic_share("ws://1.2.3.4:9000"), None);
    }

    #[test]
    fn private_addresses_are_told_from_public_ones() {
        for ip in [
            "192.168.1.1",
            "10.0.0.1",
            "172.16.0.1",
            "100.64.0.1",
            "127.0.0.1",
            "169.254.1.1",
            "::1",
            "fd00::1",
            "fe80::1",
        ] {
            assert!(is_private_ip(ip.parse().unwrap()), "{ip}");
        }
        for ip in ["203.0.113.5", "8.8.8.8", "100.128.0.1", "2001:db8::1"] {
            assert!(!is_private_ip(ip.parse().unwrap()), "{ip}");
        }
    }

    #[test]
    fn the_payload_separates_its_fields() {
        let a = identify_payload("n", "host:1", "pk", "user");
        let b = identify_payload("n", "host:1p", "k", "user");
        assert_ne!(
            a, b,
            "moving a byte across a field boundary changes the payload"
        );
        assert!(a.starts_with(IDENTIFY_DOMAIN.as_bytes()));
    }

    #[test]
    fn a_discordia_gateway_gets_the_login_it_can_check() {
        let old: ServerMessage =
            serde_json::from_str(r#"{"op":"hello","d":{"nonce":"n"}}"#).unwrap();
        let ServerMessage::Hello { gromi, .. } = old else {
            panic!("a Hello")
        };
        assert!(!gromi, "a Discordia Hello has no flag");
        assert!(
            identify_payload_for(gromi, "n", "o", "pk", "u")
                .starts_with(LEGACY_IDENTIFY_DOMAIN.as_bytes())
        );
        assert_eq!(
            identify_payload_for(true, "n", "o", "pk", "u"),
            identify_payload("n", "o", "pk", "u")
        );
    }
}

#[cfg(test)]
mod leveling_tests {
    use super::*;

    fn tier(xp: u64, name: &str) -> LevelTier {
        LevelTier {
            emoji: default_tier_emoji(),
            xp,
            name: name.into(),
            color: None,
        }
    }

    #[test]
    fn every_rank_has_an_emoji() {
        let saved: LevelTier =
            serde_json::from_value(serde_json::json!({ "xp": 10, "name": "Regular" })).unwrap();
        assert_eq!(
            saved.emoji, DEFAULT_TIER_EMOJI,
            "a rank saved before emoji had one"
        );
        let l = sanitize_leveling(Leveling {
            tiers: vec![
                LevelTier {
                    emoji: "  ".into(),
                    ..tier(10, "Blank")
                },
                LevelTier {
                    emoji: ":wave:".into(),
                    ..tier(20, "Waver")
                },
            ],
            ..Leveling::default()
        });
        assert_eq!(l.tiers[0].emoji, DEFAULT_TIER_EMOJI);
        assert_eq!(l.tiers[1].emoji, ":wave:");
    }

    #[test]
    fn tiers_are_sorted_and_a_repeated_threshold_keeps_one() {
        let l = sanitize_leveling(Leveling {
            tiers: vec![
                tier(100, "Veteran"),
                tier(0, "Newcomer"),
                tier(100, "Ghost"),
            ],
            ..Default::default()
        });
        assert_eq!(
            l.tiers.iter().map(|t| t.name.as_str()).collect::<Vec<_>>(),
            ["Newcomer", "Veteran"]
        );
    }

    #[test]
    fn a_nameless_tier_is_dropped_rather_than_drawn_blank() {
        let l = sanitize_leveling(Leveling {
            tiers: vec![tier(0, "  "), tier(10, "Regular")],
            ..Default::default()
        });
        assert_eq!(l.tiers.len(), 1);
        assert_eq!(l.tiers[0].name, "Regular");
    }

    #[test]
    fn a_member_wears_the_highest_rank_reached() {
        let l = sanitize_leveling(Leveling {
            tiers: vec![
                tier(0, "Newcomer"),
                tier(50, "Regular"),
                tier(500, "Veteran"),
            ],
            ..Default::default()
        });
        assert_eq!(l.tier_at(0).map(|t| t.name.as_str()), Some("Newcomer"));
        assert_eq!(l.tier_at(49).map(|t| t.name.as_str()), Some("Newcomer"));
        assert_eq!(l.tier_at(50).map(|t| t.name.as_str()), Some("Regular"));
        assert_eq!(l.tier_at(9_000).map(|t| t.name.as_str()), Some("Veteran"));
    }

    #[test]
    fn with_ranks_only_a_new_rank_is_announced() {
        let ranked = sanitize_leveling(Leveling {
            tiers: vec![tier(50, "Soldado"), tier(200, "Teniente")],
            ..Default::default()
        });
        assert!(ranked.is_level_up(49, 50), "first rank reached");
        assert!(ranked.is_level_up(199, 200));
        assert!(
            ranked.is_level_up(10, 300),
            "two ranks in one award is one post"
        );
        assert!(
            !ranked.is_level_up(205, 215),
            "level 7 starts at 210 but the rank is unchanged"
        );
        assert!(!ranked.is_level_up(0, 40), "below the first rank");

        let plain = Leveling::default();
        assert!(plain.is_level_up(205, 215));
        assert!(!plain.is_level_up(199, 200));
    }

    #[test]
    fn a_first_tier_above_zero_leaves_the_bottom_unnamed() {
        let l = sanitize_leveling(Leveling {
            tiers: vec![tier(50, "Regular")],
            ..Default::default()
        });
        assert_eq!(l.tier_at(5), None);
        assert_eq!(l.label_at(5), "Lv1", "unranked falls back to the number");
        assert_eq!(
            l.label_at(30),
            "Lv3",
            "and keeps counting up under the tier"
        );
        assert_eq!(l.label_at(50), "Regular");
    }

    #[test]
    fn an_unnamed_guild_still_labels_by_level() {
        let l = Leveling::default();
        assert_eq!(l.label_at(0), "Lv1");
        assert_eq!(l.label_at(30), "Lv3");
    }

    #[test]
    fn an_empty_allowlist_earns_everywhere_and_a_full_one_does_not() {
        let only = Id::new_v4();
        let other = Id::new_v4();
        let open = Leveling::default();
        assert!(open.channel_earns(other));

        let closed = sanitize_leveling(Leveling {
            channels: vec![only],
            ..Default::default()
        });
        assert!(closed.channel_earns(only));
        assert!(!closed.channel_earns(other));
    }

    #[test]
    fn amounts_and_cooldowns_are_capped_not_rejected() {
        let l = sanitize_leveling(Leveling {
            per_message: 10_000,
            cooldown_secs: 999_999,
            ..Default::default()
        });
        assert_eq!(l.per_message, MAX_XP_PER_ACTION);
        assert_eq!(l.cooldown_secs, MAX_XP_COOLDOWN);
    }

    #[test]
    fn a_colour_the_client_cannot_draw_is_dropped() {
        let l = sanitize_leveling(Leveling {
            tiers: vec![
                LevelTier {
                    emoji: default_tier_emoji(),
                    xp: 0,
                    name: "Fine".into(),
                    color: Some("#abc".into()),
                },
                LevelTier {
                    emoji: default_tier_emoji(),
                    xp: 10,
                    name: "Bad".into(),
                    color: Some("red; content: evil".into()),
                },
            ],
            ..Default::default()
        });
        assert_eq!(l.tiers[0].color.as_deref(), Some("#abc"));
        assert_eq!(l.tiers[1].color, None);
    }

    #[test]
    fn a_level_up_fills_each_word_once_and_pings_the_person() {
        let l = Leveling {
            level_up_message: "{user} is {level} ({rankEmoji} {rank}) {nope} {".into(),
            tiers: vec![tier(0, "Recruit"), tier(10, "Regular")],
            ..Default::default()
        };
        let text = l.level_up_text("{level}", 10);
        assert_eq!(
            text,
            format!("@{{level}} is 2 ({DEFAULT_TIER_EMOJI} Regular) {{nope}} {{")
        );
        let plain = Leveling {
            level_up_message: "{level}{rankEmoji}".into(),
            ..Default::default()
        };
        assert_eq!(
            plain.level_up_text("bob", 30),
            "3",
            "the curve, and no rank to draw"
        );
        assert!(mentions_name(
            &Leveling::default().level_up_text("bob", 0),
            "bob"
        ));
    }

    #[test]
    fn a_blank_level_up_message_is_the_default_and_a_long_one_is_cut() {
        let blank = sanitize_leveling(Leveling {
            level_up_message: "  \n ".into(),
            ..Default::default()
        });
        assert_eq!(blank.level_up_message, DEFAULT_LEVEL_UP_MESSAGE);
        let long = sanitize_leveling(Leveling {
            level_up_message: "x".repeat(MAX_LEVEL_UP_MESSAGE * 2),
            ..Default::default()
        });
        assert_eq!(long.level_up_message.chars().count(), MAX_LEVEL_UP_MESSAGE);
        let old: Leveling = serde_json::from_str("{}").unwrap();
        assert_eq!(old.level_up_post, LevelUpPost::Off);
        assert_eq!(old.level_up_message, DEFAULT_LEVEL_UP_MESSAGE);
    }
}

#[cfg(test)]
mod command_tests {
    use super::*;

    fn key(c: char) -> String {
        std::iter::repeat_n(c, 64).collect()
    }

    fn lechear() -> BotCommand {
        BotCommand::new("lechear", "Lechear")
            .option(CommandOption::choice(
                "game",
                "Juego",
                &[("smash", "Smash"), ("cod", "CoD")],
            ))
            .option(CommandOption::members("targets", "A quién", 1, 3))
            .option(CommandOption::integer("kills", "Kills", 0, 30).optional())
    }

    #[test]
    fn a_declaration_is_cleaned_not_trusted() {
        let mut cmd = lechear();
        cmd.label = " Lech\u{202E}ear ".into();
        cmd.options[1].kind = OptionKind::Members { min: 1, max: 200 };
        let out = validate_commands(vec![cmd]).unwrap();
        assert_eq!(out[0].label, "Lechear");
        assert_eq!(
            out[0].options[1].kind,
            OptionKind::Members {
                min: 1,
                max: MAX_COMMAND_MEMBERS
            }
        );
    }

    #[test]
    fn a_malformed_declaration_is_refused_whole() {
        assert!(validate_commands(vec![BotCommand::new("Ping!", "Ping")]).is_err());
        assert!(validate_commands(vec![BotCommand::new("ping", "  ")]).is_err());
        assert!(
            validate_commands(vec![BotCommand::new("a", "A"), BotCommand::new("a", "B")]).is_err()
        );
        let backwards = BotCommand::new("n", "N").option(CommandOption::integer("x", "X", 5, 1));
        assert!(validate_commands(vec![backwards]).is_err());
        let too_many: Vec<_> = (0..=MAX_BOT_COMMANDS)
            .map(|i| BotCommand::new(&format!("c{i}"), "C"))
            .collect();
        assert!(validate_commands(too_many).is_err());
    }

    #[test]
    fn args_come_back_in_option_order_and_deduplicated() {
        let cmd = lechear();
        let args = vec![
            CommandArg {
                id: "targets".into(),
                value: ArgValue::Members(vec![key('a'), key('a'), key('b')]),
            },
            CommandArg {
                id: "game".into(),
                value: ArgValue::Choice("cod".into()),
            },
        ];
        let out = check_args(&cmd, args).unwrap();
        assert_eq!(out[0].id, "game");
        assert_eq!(out[1].value, ArgValue::Members(vec![key('a'), key('b')]));
        assert_eq!(out.len(), 2, "an optional option left out stays out");
    }

    #[test]
    fn args_outside_the_declaration_are_refused() {
        let cmd = lechear();
        let game = CommandArg {
            id: "game".into(),
            value: ArgValue::Choice("smash".into()),
        };
        let one = CommandArg {
            id: "targets".into(),
            value: ArgValue::Members(vec![key('a')]),
        };
        let refused = [
            vec![one.clone()],
            vec![
                game.clone(),
                CommandArg {
                    id: "targets".into(),
                    value: ArgValue::Members(vec![]),
                },
            ],
            vec![
                CommandArg {
                    id: "game".into(),
                    value: ArgValue::Choice("r6".into()),
                },
                one.clone(),
            ],
            vec![
                game.clone(),
                one.clone(),
                CommandArg {
                    id: "kills".into(),
                    value: ArgValue::Integer(31),
                },
            ],
            vec![
                game.clone(),
                one.clone(),
                CommandArg {
                    id: "kills".into(),
                    value: ArgValue::Text("3".into()),
                },
            ],
            vec![
                game.clone(),
                one.clone(),
                CommandArg {
                    id: "extra".into(),
                    value: ArgValue::Integer(1),
                },
            ],
            vec![
                game.clone(),
                CommandArg {
                    id: "targets".into(),
                    value: ArgValue::Members(vec!["nobody".into()]),
                },
            ],
            vec![game.clone(), game.clone(), one.clone()],
        ];
        for args in refused {
            assert!(check_args(&cmd, args.clone()).is_err(), "accepted {args:?}");
        }
    }

    fn per_game() -> BotCommand {
        BotCommand::new("lechear", "Lechear")
            .option(CommandOption::choice(
                "game",
                "Juego",
                &[("smash", "Smash"), ("cod", "CoD"), ("generica", "Genérica")],
            ))
            .option(CommandOption::members("targets", "A quién", 1, 3))
            .option(
                CommandOption::integer("players", "Jugadores", 1, 8)
                    .shown_when("game", &["smash", "generica"]),
            )
            .option(
                CommandOption::integer("kills", "Kills", 1, 30)
                    .optional()
                    .shown_when("game", &["cod"]),
            )
    }

    fn arg(id: &str, value: ArgValue) -> CommandArg {
        CommandArg {
            id: id.into(),
            value,
        }
    }

    #[test]
    fn a_repeated_dependency_value_is_kept_once() {
        let mut cmd = per_game();
        let repeated: Vec<&str> = std::iter::repeat_n("cod", 10_000)
            .chain(["smash", "cod"])
            .collect();
        cmd.options[3] = cmd.options[3].clone().shown_when("game", &repeated);
        let out = validate_commands(vec![cmd]).unwrap().remove(0);
        assert_eq!(
            out.options[3].when.as_ref().unwrap().any_of,
            ["cod", "smash"]
        );
    }

    #[test]
    fn a_dependent_option_is_required_only_while_shown() {
        let cmd = validate_commands(vec![per_game()]).unwrap().remove(0);
        let targets = arg("targets", ArgValue::Members(vec![key('a')]));
        let smash = arg("game", ArgValue::Choice("smash".into()));
        let cod = arg("game", ArgValue::Choice("cod".into()));

        assert!(
            check_args(&cmd, vec![smash.clone(), targets.clone()]).is_err(),
            "players is asked for smash"
        );
        let ok = check_args(
            &cmd,
            vec![
                smash.clone(),
                targets.clone(),
                arg("players", ArgValue::Integer(4)),
            ],
        )
        .unwrap();
        assert_eq!(ok.len(), 3);

        let ok = check_args(&cmd, vec![cod.clone(), targets.clone()]).unwrap();
        assert_eq!(
            ok.len(),
            2,
            "players is not asked for cod, and kills is optional"
        );
        assert!(
            check_args(
                &cmd,
                vec![cod, targets.clone(), arg("players", ArgValue::Integer(4))]
            )
            .is_err(),
            "an answer to a hidden option is refused"
        );
        assert!(
            check_args(
                &cmd,
                vec![smash, targets, arg("kills", ArgValue::Integer(3))]
            )
            .is_err()
        );
    }

    #[test]
    fn a_dependency_must_name_values_of_an_earlier_choice() {
        let later = BotCommand::new("x", "X")
            .option(CommandOption::integer("n", "N", 1, 2).shown_when("game", &["a"]))
            .option(CommandOption::choice("game", "Game", &[("a", "A")]));
        let not_a_choice = BotCommand::new("x", "X")
            .option(CommandOption::integer("game", "Game", 1, 2))
            .option(CommandOption::integer("n", "N", 1, 2).shown_when("game", &["1"]));
        let unknown_value = BotCommand::new("x", "X")
            .option(CommandOption::choice("game", "Game", &[("a", "A")]))
            .option(CommandOption::integer("n", "N", 1, 2).shown_when("game", &["b"]));
        let nothing = BotCommand::new("x", "X")
            .option(CommandOption::choice("game", "Game", &[("a", "A")]))
            .option(CommandOption::integer("n", "N", 1, 2).shown_when("game", &[]));
        for cmd in [later, not_a_choice, unknown_value, nothing] {
            assert!(
                validate_commands(vec![cmd.clone()]).is_err(),
                "accepted {cmd:?}"
            );
        }
    }

    #[test]
    fn an_option_without_a_dependency_serialises_as_before() {
        let json = serde_json::to_string(&CommandOption::integer("n", "N", 1, 2)).unwrap();
        assert!(
            !json.contains("when"),
            "a signed manifest's bytes must not move: {json}"
        );
    }

    #[test]
    fn an_invocation_reads_its_members_by_name() {
        let inv = Invocation {
            id: Id::nil(),
            guild_id: Id::nil(),
            channel_id: Id::nil(),
            invoker: User {
                pubkey: key('c'),
                username: "c".into(),
            },
            command: "lechear".into(),
            args: vec![CommandArg {
                id: "targets".into(),
                value: ArgValue::Members(vec![key('a')]),
            }],
            users: vec![User {
                pubkey: key('a'),
                username: "ana".into(),
            }],
            via: vec![key('c')],
        };
        assert_eq!(inv.members("targets")[0].username, "ana");
        assert!(inv.text("targets").is_none());
    }

    #[test]
    fn the_wire_shape_is_tagged() {
        let json = serde_json::to_value(ClientMessage::InvokeCommand {
            guild_id: Id::nil(),
            channel_id: Id::nil(),
            bot_pubkey: key('a'),
            command: "ping".into(),
            args: vec![CommandArg {
                id: "n".into(),
                value: ArgValue::Integer(3),
            }],
            parent: None,
        })
        .unwrap();
        assert_eq!(json["op"], "invoke_command");
        assert_eq!(json["d"]["args"][0]["value"]["type"], "integer");
        let kind = serde_json::to_value(OptionKind::Members { min: 1, max: 2 }).unwrap();
        assert_eq!(kind["type"], "members");
    }
}

#[cfg(test)]
mod mention_tests {
    use super::mentions_name;

    #[test]
    fn a_mention_is_the_whole_name_as_its_own_word() {
        assert!(mentions_name("hey @john doe, look", "John Doe"));
        assert!(mentions_name("@John Doe", "John Doe"));
        assert!(!mentions_name("@John Doer", "John Doe"));
        assert!(!mentions_name("mail@John Doe", "John Doe"));
        assert!(mentions_name("hi @alex.", "alex"));
        assert!(!mentions_name("hi @alex.b", "alex"));
        assert!(!mentions_name("hi @ñ", "n"));
    }
}

#[cfg(test)]
mod agent_manifest_tests {
    use super::{AgentInfo, AppManifest, validate_manifest};

    fn manifest(agent: Option<AgentInfo>) -> AppManifest {
        AppManifest {
            name: "Helper".into(),
            description: String::new(),
            icon: String::new(),
            version: 1,
            permissions: vec![],
            intents: vec![],
            commands: vec![],
            activity: None,
            agent,
        }
    }

    fn info(provider: &str, model: &str) -> Option<AgentInfo> {
        Some(AgentInfo {
            provider: provider.into(),
            model: model.into(),
        })
    }

    #[test]
    fn a_new_place_for_what_the_agent_reads_is_approved_again() {
        let old = manifest(info("Anthropic", "claude-opus-5-5"));
        assert!(!old.widens(&manifest(info("Anthropic", "claude-opus-5-5"))));
        assert!(old.widens(&manifest(info("OpenRouter", "claude-opus-5-5"))));
        assert!(old.widens(&manifest(info("Anthropic", "claude-haiku-5-5"))));
        assert!(manifest(None).widens(&manifest(info("Anthropic", "m"))));
        assert!(!old.widens(&manifest(None)));
    }

    #[test]
    fn an_agent_must_say_where_it_sends_text() {
        assert!(validate_manifest(manifest(info(" ", "m"))).is_err());
        assert!(validate_manifest(manifest(info("p", ""))).is_err());
        let ok = validate_manifest(manifest(info(" Anthropic ", "claude-opus-5-5"))).unwrap();
        assert_eq!(ok.agent, info("Anthropic", "claude-opus-5-5"));
    }
}

#[cfg(test)]
mod sound_emoji_tests {
    use super::sound_emoji;

    #[test]
    fn a_sound_emoji_is_a_glyph_or_a_shortcode() {
        assert_eq!(sound_emoji(" 🦁 ").as_deref(), Some("🦁"));
        assert_eq!(sound_emoji("❤️").as_deref(), Some("❤️"));
        assert_eq!(sound_emoji(":lion_2:").as_deref(), Some(":lion_2:"));
        for bad in ["", "lion", ":Lion:", "🦁 🦁", "🦁🦁🦁🦁🦁🦁🦁🦁🦁", "\u{7}"]
        {
            assert_eq!(sound_emoji(bad), None, "{bad:?}");
        }
    }
}
