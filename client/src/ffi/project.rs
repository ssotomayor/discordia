//! Snapshot records for the front end, each a pure projection of the core's state.
//! Names follow `android-native/.../model/Models.kt`, so the Kotlin adapter only maps.

use crate::features::markup_parse::{self, Node};
use crate::protocol::Id;
use crate::state::AppState;

#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct FoundIdentity {
    pub pubkey: String,
    pub npub: String,
    pub display_name: String,
}

#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct Identity {
    pub pubkey: String,
    pub npub: String,
    pub display_name: String,
    pub has_phrase: bool,
    /// The account's own picture before any server's; resolved with `Core::media`.
    pub avatar: Option<String>,
}

/// A key made but not saved: the core holds its secret until `confirm_identity`.
#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct IdentityDraft {
    pub pubkey: String,
    pub phrase: String,
    pub suggested_name: String,
}

#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct KnownGuild {
    pub id: String,
    pub name: String,
    pub icon: Option<String>,
    /// A `media:` sentinel, resolved with `Core::media`.
    pub icon_image: Option<String>,
}

#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct KnownServer {
    pub key: String,
    pub label: String,
    pub route: String,
    pub guilds: Vec<KnownGuild>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum ConnectionStatus {
    Connecting,
    Reconnecting,
    Ready,
    Disconnected,
}

#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct RelayCount {
    pub up: u32,
    pub total: u32,
    pub links: Vec<RelayLink>,
}

/// A configured DM relay, and whether it is connected now.
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct RelayLink {
    pub url: String,
    pub connected: bool,
}

#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct Session {
    pub server: KnownServer,
    pub is_operator: bool,
}

/// What a guild's menu offers; the server checks each again (trap 5).
#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Record)]
pub struct GuildAbilities {
    pub manage_channels: bool,
    pub invite: bool,
    pub manage_guild: bool,
    pub manage_roles: bool,
    pub owner: bool,
    pub can_be_default: bool,
    pub is_default: bool,
    pub can_delete: bool,
    /// Owned by the server, not a person: it can be neither left nor transferred.
    pub system: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum MemberSort {
    Name,
    Level,
    Role,
    Rank,
}

#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct LevelTier {
    pub xp: u64,
    pub name: String,
    /// ARGB.
    pub color: Option<i64>,
    /// A character, or a guild emoji's `:code:`.
    pub emoji: String,
    /// The picture, when `emoji` is a code the guild has.
    pub emoji_media: Option<String>,
}

/// Tiers ascend by xp (`sanitize_leveling`).
#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct Leveling {
    pub enabled: bool,
    pub tiers: Vec<LevelTier>,
    pub member_sort: MemberSort,
}

#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct Guild {
    pub id: String,
    pub name: String,
    pub icon: Option<String>,
    pub icon_image: Option<String>,
    /// A `media:` sentinel, drawn above the channel list as `channels.rs` does.
    pub banner: Option<String>,
    pub owner_pubkey: String,
    /// The guild's own accent, ARGB; whether it applies is `workspace_accent`'s (trap 21).
    pub accent: Option<i64>,
    pub unread: bool,
    pub mentions: u32,
    pub muted: bool,
    /// The live event's name, shortened, when the events are held.
    pub live_event: Option<String>,
    pub leveling: Leveling,
    pub can: GuildAbilities,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum ChannelKind {
    Text,
    Voice,
    Category,
    Divider,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum DividerStyle {
    Title,
    Centered,
}

/// Role ids and lowercase-hex keys (trap 30). `visible` and `min_level` as
/// `protocol::ChannelAccess` has them.
#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct ChannelAccess {
    pub roles: Vec<String>,
    pub users: Vec<String>,
    #[uniffi(default = false)]
    pub visible: bool,
    #[uniffi(default = None)]
    pub min_level: Option<u32>,
}

/// `muted` counts a muted guild; `own_mute` is the channel's own flag, which its menu toggles.
#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct Channel {
    pub id: String,
    pub guild_id: String,
    pub name: String,
    pub kind: ChannelKind,
    pub topic: Option<String>,
    pub position: u32,
    pub read_only: bool,
    pub markdown: bool,
    pub divider: DividerStyle,
    pub access: Option<ChannelAccess>,
    pub unread: bool,
    pub mentions: u32,
    pub muted: bool,
    pub own_mute: bool,
}

/// Only the rows whose slot changes.
#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct ChannelPosition {
    pub channel_id: String,
    pub position: u32,
}

/// Lower `position` ranks higher.
#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct Role {
    pub id: String,
    pub name: String,
    /// ARGB.
    pub color: Option<i64>,
    pub position: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum Presence {
    Online,
    Away,
    Dnd,
    Offline,
}

/// Self-declared (trap 39): shown, never trusted.
#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct AgentLabel {
    pub provider: String,
    pub model: String,
}

/// What the member menu may offer; the server checks each again (trap 5).
#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Record)]
pub struct MemberAbilities {
    pub kick: bool,
    pub ban: bool,
    pub roles: bool,
    pub disconnect: bool,
    pub adjust_xp: bool,
}

/// A guild member; `name` is resolved (trap 8), `username` is what the list sorts by.
#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct Member {
    pub pubkey: String,
    pub name: String,
    pub online: bool,
    pub mobile: bool,
    pub bot: bool,
    pub username: String,
    pub presence: Presence,
    pub roles: Vec<String>,
    pub xp: u64,
    /// `Lv{n}` beside the name, when it separates someone and no rank is worn.
    pub level_badge: Option<u32>,
    /// The rank's emoji the name wears.
    pub rank: Option<Rank>,
    /// The crown, already off when the owner hides it.
    pub owner: bool,
    pub operator: bool,
    pub agent: Option<AgentLabel>,
    pub subtitle: Option<String>,
    pub subtitle_is_activity: bool,
    pub in_call: bool,
    pub voice_muted: bool,
    pub voice_deafened: bool,
    pub is_self: bool,
    pub can: MemberAbilities,
    pub avatar: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum SectionKind {
    /// Online, under a rank (`MemberSort::Rank`).
    Rank,
    /// Online, under their highest role (`MemberSort::Role`).
    Role,
    /// Online with no rank or role to group them by.
    Online,
    Offline,
}

/// One run of the member list, in the order the desktop draws it.
#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct MemberSection {
    pub kind: SectionKind,
    /// The rank's or role's name.
    pub title: Option<String>,
    pub emoji: Option<String>,
    pub pubkeys: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct Selection {
    pub dm_mode: bool,
    pub guild_id: Option<String>,
    pub channel_id: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum NodeKind {
    Text,
    Bold,
    Italic,
    Underline,
    Strike,
    Spoiler,
    Code,
    Link,
    Paragraph,
    Heading,
    Quote,
    List,
    Item,
    CodeBlock,
    Rule,
}

/// One node of a message's markup, in a flat arena: a row's first `roots` nodes
/// are its top level, and a node's children are `first_child..first_child + child_count`.
#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct FlatNode {
    pub kind: NodeKind,
    /// `Text`, `Code` and `CodeBlock` carry their text.
    pub text: Option<String>,
    /// A `Link`'s target when it is a web address; otherwise the text shows and nothing opens.
    pub href: Option<String>,
    /// A `Heading`'s level.
    pub level: Option<u8>,
    /// An ordered `List`'s first number.
    pub start: Option<u64>,
    pub first_child: u32,
    pub child_count: u32,
}

/// `LevelTier` as a name wears it: its emoji follows the name.
#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct Rank {
    pub name: String,
    pub emoji: String,
    /// The picture, when `emoji` is a code the guild has.
    pub emoji_media: Option<String>,
}

#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct ReplyPreview {
    pub message_id: String,
    pub author_pubkey: String,
    pub author_name: String,
    /// ARGB.
    pub name_color: i64,
    pub excerpt: String,
}

/// One emoji's pill; `others` are the other reactors' names, at most twelve.
#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct ReactionChip {
    pub emoji: String,
    pub count: u32,
    pub mine: bool,
    pub others: Vec<String>,
}

/// `Message::image` with its metadata; never bytes, only its `media:` sentinel (trap 3).
#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct ImageRef {
    pub media: String,
    pub width: Option<u32>,
    pub height: Option<u32>,
    pub name: Option<String>,
    pub upload_pending: bool,
    pub sticker: bool,
}

#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct FileRef {
    pub name: String,
    pub media: String,
    pub bytes: u64,
    pub expires_at_millis: Option<i64>,
}

/// An encrypted DM picture: it has no sentinel; `Core::dm_image` has its bytes.
/// `accepted` is whether its conversation is in my inbox, the only standing that loads.
#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct DmImage {
    pub file_bytes: Option<u64>,
    pub status: super::social::DmImageStatus,
    pub mine: bool,
    pub accepted: bool,
    pub name: Option<String>,
    pub width: Option<u32>,
    pub height: Option<u32>,
    pub view_once: bool,
    pub uploading: bool,
    /// The upload's or the load's failure, in the client's English.
    pub failed: Option<String>,
    /// Ours only: the caption goes out after the picture.
    pub pending_caption: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum MessageCard {
    Poll,
    /// Posted by the server as an event starts; the content is the event's name.
    EventNotice,
    /// Posted by the server, not a person: no author to draw, and the
    /// content's mention is what rings.
    LevelUp,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum Delivery {
    Pending,
    Accepted,
    Failed,
}

#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct MessageRow {
    pub id: String,
    pub channel_id: String,
    pub author_pubkey: String,
    pub author_name: String,
    /// ARGB: the rank's colour, else the key's signature colour.
    pub name_color: i64,
    pub rank: Option<Rank>,
    pub bot: bool,
    pub created_at_millis: i64,
    pub edited_at_millis: Option<i64>,
    /// As sent: what Copy copies and an edit starts from.
    pub content: String,
    /// The text as drawn, parsed: a voice invite's link is taken out.
    pub nodes: Vec<FlatNode>,
    pub roots: u32,
    pub markdown: bool,
    pub jumbo: bool,
    pub spaced_mentions: Vec<String>,
    pub mentions_me: bool,
    pub reply_excerpt: String,
    /// `None` while the quote waits for its original.
    pub reply: Option<ReplyPreview>,
    pub reactions: Vec<ReactionChip>,
    pub image: Option<ImageRef>,
    pub attachment: Option<FileRef>,
    pub dm_image: Option<DmImage>,
    pub direct_file_name: Option<String>,
    pub direct_file_can_accept: bool,
    /// A call-history entry: the row draws only this.
    pub call: Option<super::social::CallRecord>,
    pub card: Option<MessageCard>,
    /// The poll card's reading when `card` is `Poll`.
    pub poll: Option<super::polls::PollCard>,
    /// An event notice's host as `EventNoticeCard` names it; `None` when I cannot see it.
    pub event_host: Option<String>,
    pub voice_invite: bool,
    /// The voice invitation's card when `voice_invite`; `follow_voice_invite` joins it.
    pub voice_invite_card: Option<super::invites::VoiceInviteCard>,
    pub pinned: bool,
    /// An outgoing DM's relay state.
    pub delivery: Option<Delivery>,
    pub edit_pending: bool,
    /// A voice invite's end: the row goes then.
    pub expires_at_millis: Option<i64>,
    pub mine: bool,
    pub can_edit: bool,
    pub can_delete: bool,
    pub can_pin: bool,
    pub can_bookmark: bool,
    pub bookmarked: bool,
    /// The GIPHY rendition to draw instead of the text, when the text is one GIPHY link.
    pub gif: Option<String>,
}

#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct CustomEmoji {
    pub shortcode: String,
    pub media: String,
    /// Where it came from.
    pub guild_id: Option<String>,
    pub guild_name: String,
    /// My own name for it, when I saved it.
    pub saved_as: Option<String>,
}

/// `emojis::Group`, in the crate's order.
#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum EmojiGroup {
    SmileysAndEmotion,
    PeopleAndBody,
    AnimalsAndNature,
    FoodAndDrink,
    TravelAndPlaces,
    Activities,
    Objects,
    Symbols,
    Flags,
}

#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct UnicodeEmoji {
    pub glyph: String,
    pub name: String,
    pub group: EmojiGroup,
}

#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct MentionCandidate {
    pub pubkey: String,
    pub username: String,
    pub display_name: String,
    pub avatar: Option<String>,
}

#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct ChatWindow {
    pub channel_id: String,
    /// The channel's name, or the DM peer's resolved name (trap 8).
    pub name: String,
    pub topic: Option<String>,
    pub is_dm: bool,
    /// A DM's other person, whom the header's call button rings.
    pub dm_peer: Option<String>,
    pub loading: bool,
    /// A DM while its relays replay: messages may still arrive above or below.
    pub syncing: bool,
    /// Oldest first.
    pub rows: Vec<MessageRow>,
    pub avatars: std::collections::HashMap<String, String>,
    pub has_older: bool,
    pub loading_older: bool,
    pub first_unread_id: Option<String>,
    pub unread: bool,
    pub typing: Vec<String>,
    pub can_send: bool,
    /// Four emoji, a custom one as `:code:`.
    pub quick_reactions: Vec<String>,
    /// The guild's emoji, or my saved ones in a DM.
    pub custom_emoji: Vec<CustomEmoji>,
    pub gifs: bool,
    pub stickers: bool,
    /// The attach menu offers a poll: a guild channel of a server that takes them.
    pub polls: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum VoicePhase {
    Idle,
    Connecting,
    Connected,
    Error,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum Health {
    Excellent,
    Good,
    Poor,
    Lost,
}

/// My side of a voice channel call: the voice bar.
#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct Voice {
    pub channel_id: Option<String>,
    /// A join sent and not yet answered; may differ from `channel_id` during a move.
    pub joining_channel_id: Option<String>,
    pub channel_name: Option<String>,
    pub guild_name: Option<String>,
    pub phase: VoicePhase,
    pub muted: bool,
    pub deafened: bool,
    pub speaking: bool,
    pub occupants: u32,
    pub ping_ms: Option<u32>,
    pub health: Option<Health>,
    pub bitrate_kbps: u32,
    /// The call's failure, else the microphone's, in the client's English.
    pub error: Option<String>,
    pub camera_on: bool,
    pub camera_starting: bool,
    pub sharing: bool,
    pub soundboard_open: bool,
    /// A DM call is running: the guild call strip and joining are off.
    pub dm_call: bool,
}

#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct VoiceOccupant {
    pub pubkey: String,
    pub name: String,
    pub is_self: bool,
    pub speaking: bool,
    pub muted: bool,
    pub deafened: bool,
    pub camera: bool,
    pub streaming: bool,
    pub mobile: bool,
    /// Only for someone in my own call.
    pub health: Option<Health>,
    pub volume: u32,
    pub locally_muted: bool,
    pub channel_id: String,
    pub watching_screen: bool,
    pub watching_camera: bool,
    /// The sound they just played, while its chip shows.
    pub recent_sound: Option<String>,
    pub avatar: Option<String>,
    /// Their voice track's stats in my call (`media_stats` keeps them polled).
    pub stats: Option<super::TrackStats>,
    /// Disconnect from voice is offered (Disconnect Members, never the guild's owner).
    pub can_disconnect: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum CallPhase {
    Incoming,
    Switching,
    Ringing,
    Connecting,
    Connected,
    Reconnecting,
}

#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct DmCall {
    pub call_id: String,
    pub peer: String,
    pub peer_name: String,
    pub phase: CallPhase,
    /// Unix milliseconds the call first connected.
    pub since: Option<i64>,
    pub microphone_error: Option<String>,
    /// This device's volume for the peer, 0 to 200, and whether I muted them.
    pub peer_volume: u32,
    pub peer_muted: bool,
    pub peer_avatar: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum ServerReach {
    Checking,
    Up,
    Down,
    /// Ours: opening it starts it on this machine.
    Local,
}

/// What the rail needs beyond the guilds. A server absent from `reach` is not checked yet.
#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct RailState {
    pub dm_unread: u32,
    /// The `KnownServer::key` a switch is underway to.
    pub switching_to: Option<String>,
    pub reach: std::collections::HashMap<String, ServerReach>,
    /// `Down`'s reason, in the client's English.
    pub down_reason: std::collections::HashMap<String, String>,
}

/// What switching would end, asked before it does.
#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct SwitchPrompt {
    pub label: String,
    /// The call's channel name, or "voice" when it is not known.
    pub call_channel: Option<String>,
    /// Set when this machine hosts the server: how many others would be dropped.
    pub hosting_others: Option<u32>,
}

/// `guild_name` absent means the server's own rules.
#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct RulesPrompt {
    pub guild_name: Option<String>,
    pub rules: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum DmStanding {
    Inbox,
    Request,
    Ignored,
    Blocked,
}

/// A conversation in the DM list; `name` resolved at read (trap 8).
#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct DmRow {
    pub channel_id: String,
    pub peer_pubkey: String,
    pub name: String,
    pub unread: u32,
    pub muted: bool,
    /// The last message as one plain line.
    pub preview: Option<String>,
    /// The last message's time, by its sender's clock corrected (trap 18).
    pub last_at_millis: Option<i64>,
    pub standing: DmStanding,
    pub is_contact: bool,
    pub avatar: Option<String>,
    /// `None` until a message is held.
    pub last: Option<super::social::DmLast>,
}

/// Where someone stands on a guild's bar. `rank` is the reached tier's name, else
/// the bar is on `level`; `next_rank` or `next_level` names what `target` reaches.
#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct LevelProgress {
    pub level: u32,
    pub rank: Option<String>,
    /// ARGB.
    pub rank_color: Option<i64>,
    pub xp: u64,
    pub target: Option<u64>,
    pub next_level: Option<u32>,
    pub next_rank: Option<String>,
    pub percent: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum ActivityKind {
    Playing,
    Listening,
    Watching,
    Competing,
}

/// Self-reported by the person's client (trap 19).
#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct ActivityInfo {
    pub kind: ActivityKind,
    pub name: String,
    pub details: Option<String>,
    pub state: Option<String>,
    pub started_millis: Option<i64>,
}

/// Self-asserted (trap 20): drawn "self-reported", gating nothing.
#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Record)]
pub struct GlobalXp {
    pub xp: u64,
    pub servers: u32,
}

/// `roles` and `progress` are the selected guild's, absent beside a DM.
#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct ProfileCard {
    pub pubkey: String,
    pub name: String,
    pub presence: Presence,
    pub custom_status: Option<String>,
    pub activity: Option<ActivityInfo>,
    pub bio: Option<String>,
    pub roles: Vec<Role>,
    pub progress: Option<LevelProgress>,
    pub global: Option<GlobalXp>,
    pub is_self: bool,
    pub is_contact: bool,
    pub avatar: Option<String>,
    pub banner: Option<String>,
}

/// The account row: my name on this server, my key, and where I stand in the selected guild.
#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct MyAccount {
    pub pubkey: String,
    pub name: String,
    pub npub: String,
    pub progress: LevelProgress,
    pub avatar: Option<String>,
}

/// `giphy::Gif`: `preview` is the small rendition built from `id`.
#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct Gif {
    pub id: String,
    pub title: String,
    pub preview: String,
    pub width: u32,
    pub height: u32,
}

#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct Sticker {
    pub id: String,
    pub shortcode: String,
    pub media: String,
}

/// The selected guild's stickers; `can_manage` is `ManageEmojis`, `max_bytes` the file policy's.
#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct StickerShelf {
    pub guild_id: Option<String>,
    pub stickers: Vec<Sticker>,
    pub can_manage: bool,
    pub max_bytes: u64,
}

/// A picked or pasted file the core read and holds until it is sent or replaced.
#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct AttachmentDraft {
    pub path: String,
    /// `None` for a paste.
    pub name: Option<String>,
    pub bytes: u64,
    pub image: bool,
}

pub(crate) fn found_identity(found: &crate::identity::FoundIdentity) -> FoundIdentity {
    FoundIdentity {
        pubkey: found.pubkey.clone(),
        npub: crate::identity::npub_of(&found.pubkey),
        display_name: found.display_name.clone(),
    }
}

/// `s` is the signed-in account's state, when there is one.
pub(crate) fn identity(id: &crate::identity::Identity, s: Option<&AppState>) -> Identity {
    Identity {
        pubkey: id.pubkey.clone(),
        npub: id.npub(),
        display_name: id.display_name.clone(),
        has_phrase: matches!(id.source, crate::identity::IdentitySource::Phrase(_)),
        avatar: s.and_then(|s| picture(s, &id.pubkey, false, true)),
    }
}

/// A person's picture as `Avatar` draws it: a `media:` sentinel, or a data URL
/// for the account's own; `Core::media` resolves either.
pub(super) fn picture(s: &AppState, pubkey: &str, banner: bool, account: bool) -> Option<String> {
    crate::member_list::picture_address(s, pubkey, banner, account).map(str::to_owned)
}

/// A guild emoji or sticker names its blob bare; a sentinel says what it is (trap 3).
pub(crate) fn emoji_media(s: &AppState, guild_id: Id, emoji: &str) -> Option<String> {
    match crate::emoji::split_shortcodes(emoji).as_slice() {
        [crate::emoji::Piece::Shortcode(code)] => s.emoji_address(guild_id, code).map(sentinel),
        _ => None,
    }
}

pub(crate) fn sentinel(image: &str) -> String {
    if image.starts_with("media:") || image.starts_with("data:") {
        image.to_string()
    } else {
        format!("media:{image}")
    }
}

pub(crate) fn draft(id: &crate::identity::Identity) -> IdentityDraft {
    let phrase = match &id.source {
        crate::identity::IdentitySource::Phrase(phrase) => phrase.clone(),
        crate::identity::IdentitySource::Nsec(_) => String::new(),
    };
    IdentityDraft {
        pubkey: id.pubkey.clone(),
        phrase,
        suggested_name: id.display_name.clone(),
    }
}

pub(crate) fn known_server(server: &crate::known_servers::KnownServer) -> KnownServer {
    KnownServer {
        key: server.key(),
        label: server.label(),
        route: server.route(),
        guilds: server
            .guilds
            .iter()
            .map(|g| KnownGuild {
                id: g.id.to_string(),
                name: g.name.clone(),
                icon: g.icon.clone(),
                icon_image: g.icon_image.clone(),
            })
            .collect(),
    }
}

pub(crate) fn status(s: &AppState) -> ConnectionStatus {
    match s.status {
        crate::state::ConnectionStatus::Connecting => ConnectionStatus::Connecting,
        crate::state::ConnectionStatus::Reconnecting => ConnectionStatus::Reconnecting,
        crate::state::ConnectionStatus::Ready => ConnectionStatus::Ready,
        crate::state::ConnectionStatus::Disconnected => ConnectionStatus::Disconnected,
    }
}

pub(crate) fn relays(s: &AppState, configured: &[String]) -> RelayCount {
    RelayCount {
        up: configured
            .iter()
            .filter(|r| s.nostr_relays_up.contains(*r))
            .count() as u32,
        total: configured.len() as u32,
        links: configured
            .iter()
            .map(|url| RelayLink {
                url: url.clone(),
                connected: s.nostr_relays_up.contains(url),
            })
            .collect(),
    }
}

/// `known` is the saved list: a server is listed once it has been Ready.
pub(crate) fn session(
    s: &AppState,
    mode: &crate::state::SessionMode,
    known: &[crate::known_servers::KnownServer],
) -> Session {
    let key = crate::known_servers::server_key(mode);
    let server = known
        .iter()
        .find(|k| k.key() == key)
        .cloned()
        .unwrap_or_else(|| crate::known_servers::KnownServer::new(mode.clone()));
    Session {
        server: known_server(&server),
        is_operator: s.is_operator,
    }
}

fn leveling(s: &AppState, guild_id: Id, rules: &crate::protocol::Leveling) -> Leveling {
    Leveling {
        enabled: rules.enabled,
        tiers: rules
            .tiers
            .iter()
            .map(|t| LevelTier {
                xp: t.xp,
                name: t.name.clone(),
                color: t.color.as_deref().and_then(argb),
                emoji_media: emoji_media(s, guild_id, &t.emoji),
                emoji: t.emoji.clone(),
            })
            .collect(),
        member_sort: match rules.member_sort {
            crate::protocol::MemberSort::Name => MemberSort::Name,
            crate::protocol::MemberSort::Level => MemberSort::Level,
            crate::protocol::MemberSort::Role => MemberSort::Role,
            crate::protocol::MemberSort::Rank => MemberSort::Rank,
        },
    }
}

/// In rail order: the saved order, then the ones I own.
pub(crate) fn guilds(s: &AppState, order: &[Id], now: chrono::DateTime<chrono::Utc>) -> Vec<Guild> {
    crate::rail::rail_order(s, order)
        .iter()
        .map(|g| {
            let powers = crate::rail::guild_powers(s, g.id);
            Guild {
                id: g.id.to_string(),
                name: g.name.clone(),
                icon: g.icon.clone(),
                icon_image: g.icon_image.clone(),
                banner: g.banner.clone(),
                owner_pubkey: g.owner_pubkey.clone(),
                accent: g.accent.as_deref().and_then(argb),
                unread: s.guild_has_unread(g.id),
                mentions: s.guild_mention_count(g.id),
                muted: s.guild_muted(g.id),
                live_event: s
                    .guild_events
                    .get(&g.id)
                    .and_then(|events| events.iter().find(|e| e.is_live(now)))
                    .map(|e| crate::rail::shortened(&e.name, crate::rail::LIVE_NAME_CHARS)),
                leveling: leveling(s, g.id, &s.leveling_of(g.id)),
                can: GuildAbilities {
                    manage_channels: powers.manage_channels,
                    invite: powers.invite,
                    manage_guild: powers.manage_guild,
                    manage_roles: powers.manage_roles,
                    owner: powers.is_owner,
                    can_be_default: powers.can_be_default,
                    is_default: powers.is_default,
                    can_delete: powers.can_delete,
                    system: powers.is_system,
                },
            }
        })
        .collect()
}

fn channel_kind(kind: crate::protocol::ChannelKind) -> ChannelKind {
    match kind {
        crate::protocol::ChannelKind::Text => ChannelKind::Text,
        crate::protocol::ChannelKind::Voice => ChannelKind::Voice,
        crate::protocol::ChannelKind::Category => ChannelKind::Category,
        crate::protocol::ChannelKind::Divider => ChannelKind::Divider,
    }
}

pub(crate) fn protocol_kind(kind: ChannelKind) -> crate::protocol::ChannelKind {
    match kind {
        ChannelKind::Text => crate::protocol::ChannelKind::Text,
        ChannelKind::Voice => crate::protocol::ChannelKind::Voice,
        ChannelKind::Category => crate::protocol::ChannelKind::Category,
        ChannelKind::Divider => crate::protocol::ChannelKind::Divider,
    }
}

pub(crate) fn protocol_divider(style: DividerStyle) -> crate::protocol::DividerStyle {
    match style {
        DividerStyle::Title => crate::protocol::DividerStyle::Title,
        DividerStyle::Centered => crate::protocol::DividerStyle::Centered,
    }
}

/// Only what the server sent, which is what we may see (trap 30); by position, then name.
pub(crate) fn channels(s: &AppState, guild_id: Id) -> Vec<Channel> {
    let mut list: Vec<&crate::protocol::Channel> = s
        .channels
        .iter()
        .filter(|c| c.guild_id == guild_id)
        .collect();
    list.sort_by(|a, b| {
        a.position
            .cmp(&b.position)
            .then_with(|| a.name.cmp(&b.name))
    });
    list.into_iter()
        .map(|c| Channel {
            id: c.id.to_string(),
            guild_id: c.guild_id.to_string(),
            name: c.name.clone(),
            kind: channel_kind(c.kind),
            topic: c.topic.clone(),
            position: c.position,
            read_only: c.read_only,
            markdown: c.markdown,
            divider: match c.divider {
                crate::protocol::DividerStyle::Title => DividerStyle::Title,
                crate::protocol::DividerStyle::Centered => DividerStyle::Centered,
            },
            access: c.access.as_ref().map(|a| ChannelAccess {
                roles: a.roles.iter().map(Id::to_string).collect(),
                users: a.users.clone(),
                visible: a.visible,
                min_level: a.min_level,
            }),
            unread: s.channel_shows_unread(c.id),
            mentions: s.channel_mention_count(c.id),
            muted: s.is_muted(c.id),
            own_mute: s.channel_muted(c.id),
        })
        .collect()
}

/// By position, as `roles_of` holds them.
pub(crate) fn roles(s: &AppState, guild_id: Id) -> Vec<Role> {
    let mut held: Vec<&crate::protocol::Role> = s.roles_of(guild_id).iter().collect();
    held.sort_by_key(|r| r.position);
    held.into_iter().map(role).collect()
}

fn role(r: &crate::protocol::Role) -> Role {
    Role {
        id: r.id.to_string(),
        name: r.name.clone(),
        color: r.color.as_deref().and_then(argb),
        position: r.position,
    }
}

fn presence(wire: &str) -> Presence {
    match wire {
        "away" => Presence::Away,
        "dnd" => Presence::Dnd,
        "offline" => Presence::Offline,
        _ => Presence::Online,
    }
}

fn member(s: &AppState, m: &crate::protocol::Member) -> Member {
    let me = s.self_user.as_ref().map(|u| u.pubkey.as_str());
    let rules = s.leveling_of(m.guild_id);
    let (owner, operator) = crate::member_list::crown_and_operator(s, m);
    let (kick, ban, roles, disconnect) = crate::member_list::member_menu_permissions(s, m);
    let voice = crate::member_list::voice_here(&s.voice_states, m.guild_id, &m.user.pubkey);
    let subtitle = crate::member_list::subtitle(s, &m.user.pubkey);
    Member {
        pubkey: m.user.pubkey.clone(),
        name: s.display_name(&m.user.pubkey),
        online: m.online,
        mobile: m.mobile,
        bot: m.bot,
        username: m.user.username.clone(),
        presence: presence(s.presence_of(&m.user.pubkey)),
        roles: m.roles.iter().map(Id::to_string).collect(),
        xp: m.xp,
        level_badge: crate::member_list::level_badge(&rules, m.xp),
        rank: crate::chat_view::rank_of(s, m.guild_id, &m.user.pubkey).map(|t| Rank {
            name: t.name,
            emoji_media: emoji_media(s, m.guild_id, &t.emoji),
            emoji: t.emoji,
        }),
        owner,
        operator,
        agent: m.agent.as_ref().map(|a| AgentLabel {
            provider: a.provider.clone(),
            model: a.model.clone(),
        }),
        subtitle_is_activity: subtitle.as_ref().is_some_and(|(_, activity)| *activity),
        subtitle: subtitle.map(|(line, _)| line),
        in_call: voice.is_some(),
        voice_muted: voice.is_some_and(|v| v.muted),
        voice_deafened: voice.is_some_and(|v| v.deafened),
        is_self: me == Some(m.user.pubkey.as_str()),
        can: MemberAbilities {
            kick,
            ban,
            roles,
            disconnect,
            adjust_xp: crate::member_list::can_adjust_xp(s, m),
        },
        avatar: picture(s, &m.user.pubkey, false, false),
    }
}

/// In the member list's order (`members_of`).
pub(crate) fn members(s: &AppState, guild_id: Id) -> Vec<Member> {
    s.members_of(guild_id)
        .into_iter()
        .map(|m| member(s, m))
        .collect()
}

pub(crate) fn member_sections(s: &AppState, guild_id: Id) -> Vec<MemberSection> {
    let (runs, offline) = crate::member_list::sections(s, guild_id);
    let keys = |run: Vec<crate::protocol::Member>| run.into_iter().map(|m| m.user.pubkey).collect();
    let mut out: Vec<MemberSection> = runs
        .into_iter()
        .map(|(heading, run)| match heading {
            crate::member_list::Run::Rank(t) => MemberSection {
                kind: SectionKind::Rank,
                title: Some(t.name),
                emoji: Some(t.emoji),
                pubkeys: keys(run),
            },
            crate::member_list::Run::Role(_, name) => MemberSection {
                kind: SectionKind::Role,
                title: Some(name),
                emoji: None,
                pubkeys: keys(run),
            },
            crate::member_list::Run::Online => MemberSection {
                kind: SectionKind::Online,
                title: None,
                emoji: None,
                pubkeys: keys(run),
            },
        })
        .collect();
    if !offline.is_empty() {
        out.push(MemberSection {
            kind: SectionKind::Offline,
            title: None,
            emoji: None,
            pubkeys: keys(offline),
        });
    }
    out
}

pub(crate) fn level_progress(rules: &crate::protocol::Leveling, xp: u64) -> LevelProgress {
    let p = crate::leveling::progress(rules, xp);
    let level = crate::protocol::level_progress(xp).0;
    let ranked = rules.enabled && !rules.tiers.is_empty();
    LevelProgress {
        level,
        rank: ranked
            .then(|| rules.tier_at(xp).map(|t| t.name.clone()))
            .flatten(),
        rank_color: p.color.as_deref().and_then(argb),
        xp,
        target: p.target,
        next_level: (!ranked && p.target.is_some()).then_some(level + 1),
        next_rank: ranked.then_some(p.next).flatten(),
        percent: p.pct,
    }
}

pub(crate) fn profile_card(s: &AppState, pubkey: String, embedded: bool) -> ProfileCard {
    let facts = crate::member_list::card_facts(s, pubkey, embedded);
    let guild = s.selected_guild.filter(|_| !embedded);
    let xp = guild
        .and_then(|gid| {
            s.members
                .iter()
                .find(|m| m.guild_id == gid && m.user.pubkey == facts.pubkey)
        })
        .map_or(0, |m| m.xp);
    ProfileCard {
        name: facts.name,
        presence: presence(&facts.status),
        custom_status: facts.custom_status,
        activity: s.activity_of(&facts.pubkey).map(|a| ActivityInfo {
            kind: match a.kind {
                crate::protocol::ActivityKind::Playing => ActivityKind::Playing,
                crate::protocol::ActivityKind::Listening => ActivityKind::Listening,
                crate::protocol::ActivityKind::Watching => ActivityKind::Watching,
                crate::protocol::ActivityKind::Competing => ActivityKind::Competing,
            },
            name: a.name.clone(),
            details: a.details.clone(),
            state: a.state.clone(),
            started_millis: a.started_ms,
        }),
        bio: facts.bio,
        roles: facts.roles.iter().map(role).collect(),
        progress: guild.map(|gid| level_progress(&s.leveling_of(gid), xp)),
        global: facts.global.map(|g| GlobalXp {
            xp: g.xp,
            servers: g.servers,
        }),
        is_self: facts.is_self,
        is_contact: facts.is_contact,
        avatar: picture(s, &facts.pubkey, false, false),
        banner: picture(s, &facts.pubkey, true, false),
        pubkey: facts.pubkey,
    }
}

/// Null outside a session: the name is the server's.
pub(crate) fn my_account(s: &AppState) -> Option<MyAccount> {
    let me = s.self_user.as_ref()?;
    let xp = s
        .selected_guild
        .and_then(|gid| {
            s.members
                .iter()
                .find(|m| m.guild_id == gid && m.user.pubkey == me.pubkey)
        })
        .map_or(0, |m| m.xp);
    let rules = s
        .selected_guild
        .map(|gid| s.leveling_of(gid))
        .unwrap_or_default();
    Some(MyAccount {
        pubkey: me.pubkey.clone(),
        name: s.display_name(&me.pubkey),
        npub: crate::identity::npub_of(&me.pubkey),
        progress: level_progress(&rules, xp),
        avatar: picture(s, &me.pubkey, false, true),
    })
}

fn standing(st: crate::dm_standing::DmStanding) -> DmStanding {
    match st {
        crate::dm_standing::DmStanding::Inbox => DmStanding::Inbox,
        crate::dm_standing::DmStanding::Request => DmStanding::Request,
        crate::dm_standing::DmStanding::Ignored => DmStanding::Ignored,
        crate::dm_standing::DmStanding::Blocked => DmStanding::Blocked,
    }
}

pub(super) fn dm_avatar(s: &AppState, peer: &str) -> Option<String> {
    picture(s, peer, false, false).or_else(|| {
        // A profile with no avatar is a deletion, not a reason to restore an old picture.
        (!s.profiles.contains_key(peer)
            && s.account_pictures
                .as_ref()
                .is_none_or(|(owner, _)| owner != peer)
            && crate::protocol::is_canonical_pubkey(peer))
        .then(|| format!("cached-avatar:{peer}"))
    })
}

/// `dms_by_recency` for one standing: the Inbox is the DM list, Request the requests.
pub(crate) fn dms(s: &AppState, of: crate::dm_standing::DmStanding, now: i64) -> Vec<DmRow> {
    s.dms_by_recency(of)
        .into_iter()
        .map(|dm| {
            let last = s.dm_last_message(dm.channel_id);
            DmRow {
                channel_id: dm.channel_id.to_string(),
                name: s.display_name(&dm.other_pubkey),
                unread: s.dm_unread(dm.channel_id),
                muted: s.channel_muted(dm.channel_id),
                preview: last.map(|m| markup_parse::plain(&m.content)),
                last_at_millis: last.map(|m| m.created_at.timestamp_millis()),
                standing: standing(s.dm_standing(&dm.other_pubkey)),
                is_contact: s.contacts.contains(&dm.other_pubkey),
                avatar: dm_avatar(s, &dm.other_pubkey),
                last: super::social::dm_last(s, dm.channel_id, now),
                peer_pubkey: dm.other_pubkey,
            }
        })
        .collect()
}

pub(crate) fn rail(
    s: &AppState,
    probes: &std::collections::HashMap<String, crate::rail::Probe>,
    switching_to: Option<String>,
) -> RailState {
    use crate::net::Reach;
    use crate::rail::Probe;
    let mut reach = std::collections::HashMap::new();
    let mut down_reason = std::collections::HashMap::new();
    for (key, probe) in probes {
        let shown = match probe {
            Probe::Checking => ServerReach::Checking,
            Probe::Done(Reach::Up { .. }) => ServerReach::Up,
            Probe::Done(Reach::Local) => ServerReach::Local,
            Probe::Done(Reach::Down(why)) => {
                down_reason.insert(key.clone(), why.clone());
                ServerReach::Down
            }
        };
        reach.insert(key.clone(), shown);
    }
    RailState {
        dm_unread: s.dm_unread_total(),
        switching_to,
        reach,
        down_reason,
    }
}

pub(crate) fn switch_prompt(s: &AppState, label: String) -> SwitchPrompt {
    let cost = crate::rail::cost_of(s);
    SwitchPrompt {
        label,
        call_channel: cost.call,
        hosting_others: cost.hosting.map(|n| n as u32),
    }
}

pub(crate) fn rules_prompt(s: &AppState) -> Option<RulesPrompt> {
    s.rules_prompt.as_ref().map(|p| RulesPrompt {
        guild_name: p.guild_name.clone(),
        rules: p.rules.clone(),
    })
}

pub(crate) fn selection(s: &AppState) -> Selection {
    Selection {
        dm_mode: s.dm_mode,
        guild_id: s.selected_guild.map(|g| g.to_string()),
        channel_id: s.selected_channel.map(|c| c.to_string()),
    }
}

/// Breadth first, so every node's children sit next to each other.
pub(crate) fn flatten(nodes: &[Node]) -> (Vec<FlatNode>, u32) {
    fn shape(node: &Node) -> (FlatNode, &[Node]) {
        let flat = |kind, text: Option<&str>| FlatNode {
            kind,
            text: text.map(str::to_owned),
            href: None,
            level: None,
            start: None,
            first_child: 0,
            child_count: 0,
        };
        match node {
            Node::Text(t) => (flat(NodeKind::Text, Some(t)), &[]),
            Node::Code(t) => (flat(NodeKind::Code, Some(t)), &[]),
            Node::CodeBlock(t) => (flat(NodeKind::CodeBlock, Some(t)), &[]),
            Node::Rule => (flat(NodeKind::Rule, None), &[]),
            Node::Bold(c) => (flat(NodeKind::Bold, None), c),
            Node::Italic(c) => (flat(NodeKind::Italic, None), c),
            Node::Underline(c) => (flat(NodeKind::Underline, None), c),
            Node::Strike(c) => (flat(NodeKind::Strike, None), c),
            Node::Spoiler(c) => (flat(NodeKind::Spoiler, None), c),
            Node::Paragraph(c) => (flat(NodeKind::Paragraph, None), c),
            Node::Quote(c) => (flat(NodeKind::Quote, None), c),
            Node::Item(c) => (flat(NodeKind::Item, None), c),
            Node::Link(href, c) => (
                FlatNode {
                    href: href.clone(),
                    ..flat(NodeKind::Link, None)
                },
                c,
            ),
            Node::Heading(level, c) => (
                FlatNode {
                    level: Some(*level),
                    ..flat(NodeKind::Heading, None)
                },
                c,
            ),
            Node::List(start, c) => (
                FlatNode {
                    start: *start,
                    ..flat(NodeKind::List, None)
                },
                c,
            ),
        }
    }
    let mut out: Vec<FlatNode> = Vec::new();
    let mut queue: Vec<&[Node]> = Vec::new();
    for node in nodes {
        let (flat, children) = shape(node);
        out.push(flat);
        queue.push(children);
    }
    let mut at = 0;
    while at < out.len() {
        let children = queue[at];
        out[at].first_child = out.len() as u32;
        out[at].child_count = children.len() as u32;
        for node in children {
            let (flat, grand) = shape(node);
            out.push(flat);
            queue.push(grand);
        }
        at += 1;
    }
    (out, nodes.len() as u32)
}

/// A CSS colour as ARGB: `#rgb`, `#rrggbb` or the `hsl()` the signature colours use.
pub(crate) fn argb(css: &str) -> Option<i64> {
    let css = css.trim();
    let rgb = if let Some(hex) = css.strip_prefix('#') {
        if !crate::protocol::is_hex_color(css) {
            return None;
        }
        let wide: String = if hex.len() == 3 {
            hex.chars().flat_map(|c| [c, c]).collect()
        } else {
            hex.to_string()
        };
        u32::from_str_radix(&wide, 16).ok()?
    } else {
        let inner = css.strip_prefix("hsl(")?.strip_suffix(')')?;
        let mut parts = inner.split(',').map(|p| p.trim().trim_end_matches('%'));
        let h: f64 = parts.next()?.parse().ok()?;
        let sat: f64 = parts.next()?.parse::<f64>().ok()? / 100.0;
        let light: f64 = parts.next()?.parse::<f64>().ok()? / 100.0;
        let c = (1.0 - (2.0 * light - 1.0).abs()) * sat;
        let x = c * (1.0 - ((h / 60.0) % 2.0 - 1.0).abs());
        let m = light - c / 2.0;
        let (r, g, b) = match (h.rem_euclid(360.0) / 60.0) as u32 {
            0 => (c, x, 0.0),
            1 => (x, c, 0.0),
            2 => (0.0, c, x),
            3 => (0.0, x, c),
            4 => (x, 0.0, c),
            _ => (c, 0.0, x),
        };
        let byte = |v: f64| ((v + m) * 255.0).round().clamp(0.0, 255.0) as u32;
        (byte(r) << 16) | (byte(g) << 8) | byte(b)
    };
    Some(0xFF00_0000_i64 | i64::from(rgb))
}

fn color_or_signature(color: Option<&str>, pubkey: &str) -> i64 {
    color
        .and_then(argb)
        .or_else(|| argb(&crate::identity::signature_accent(pubkey)))
        .unwrap_or(0xFF00_0000)
}

fn dm_image(
    s: &AppState,
    m: &crate::protocol::Message,
    image: &crate::nostr::dm_image::Image,
) -> DmImage {
    use crate::nostr::dm_image::Status;
    let d = &image.descriptor;
    let me = s
        .self_user
        .as_ref()
        .map(|u| u.pubkey.as_str())
        .unwrap_or_default();
    DmImage {
        file_bytes: d.is_file().then(|| d.size.saturating_sub(16) as u64),
        status: super::social::dm_image_status(image.status()),
        mine: m.author.pubkey == me,
        accepted: crate::dm_image_view::allowed(s, image.channel_id),
        name: d.name.clone(),
        width: d.width,
        height: d.height,
        view_once: d.view_once,
        uploading: matches!(image.status(), Status::Uploading),
        failed: match image.status() {
            Status::UploadFailed(why) | Status::Failed(why) => Some(why.clone()),
            _ => None,
        },
        pending_caption: image.pending_caption().map(str::to_owned),
    }
}

/// What a conversation's rows need beyond the state: who is reading, and the bookmarks.
pub(crate) struct RowContext<'a> {
    pub bookmarks: Option<&'a crate::bookmarks::State>,
}

pub(crate) fn message_row(
    s: &AppState,
    m: &crate::protocol::Message,
    cx: &RowContext,
) -> MessageRow {
    let guild_id = crate::chat_view::guild_of(s, m.channel_id);
    let markdown = s
        .channels
        .iter()
        .find(|c| c.id == m.channel_id)
        .is_some_and(|c| c.markdown);
    let direct_file = s
        .dm_of(m.channel_id)
        .and_then(|_| crate::dm_transfer::Invitation::from_message(&m.content));
    let content = if direct_file.is_some() {
        crate::dm_transfer::INVITATION_LABEL
    } else {
        &m.content
    };
    let link = crate::features::parse_voice_invite(content);
    let invite = link.is_some();
    let shown = if invite {
        crate::features::strip_voice_invite(content)
    } else {
        content.to_owned()
    };
    let (nodes, roots) = flatten(&markup_parse::parse(&shown, markdown));
    let powers = crate::chat_view::row_powers(s, m, guild_id);
    let me = s.self_user.as_ref().map(|u| u.pubkey.as_str());
    let rank = guild_id.and_then(|gid| crate::chat_view::rank_of(s, gid, &m.author.pubkey));
    let conversation = crate::bookmarks::Conversation::of(s, m.channel_id);
    let bookmarks = cx.bookmarks.filter(|b| b.loaded && !b.busy);
    MessageRow {
        id: m.id.to_string(),
        channel_id: m.channel_id.to_string(),
        author_pubkey: m.author.pubkey.clone(),
        author_name: s.display_name_or(&m.author.pubkey, &m.author.username),
        name_color: color_or_signature(
            rank.as_ref().and_then(|r| r.color.as_deref()),
            &m.author.pubkey,
        ),
        rank: rank.map(|r| Rank {
            name: r.name,
            emoji_media: guild_id.and_then(|g| emoji_media(s, g, &r.emoji)),
            emoji: r.emoji,
        }),
        bot: m.author_bot,
        created_at_millis: m.created_at.timestamp_millis(),
        edited_at_millis: m.edited_at.map(|t| t.timestamp_millis()),
        content: content.to_owned(),
        nodes,
        roots,
        markdown,
        jumbo: crate::chat_view::jumbo(s, &m.content, m.channel_id, m.id),
        spaced_mentions: crate::chat_view::spaced_mentions(s, &m.content, m.channel_id),
        mentions_me: crate::chat_view::mentions_me(s, m),
        reply_excerpt: markup_parse::plain(&crate::chat_view::reply_excerpt(
            &shown,
            m.image.is_some(),
        )),
        reply: crate::chat_view::shown_quote(m).map(|q| ReplyPreview {
            message_id: q.message_id.to_string(),
            author_pubkey: q.author_pubkey.clone(),
            author_name: s.display_name_or(&q.author_pubkey, &q.author_username),
            name_color: argb(&crate::chat_view::name_color(s, guild_id, &q.author_pubkey))
                .unwrap_or(0xFF00_0000),
            excerpt: markup_parse::plain(&q.excerpt),
        }),
        reactions: m
            .reactions
            .iter()
            .map(|r| {
                let (mine, others) = crate::chat_view::reactor_names(s, &r.users, me);
                ReactionChip {
                    emoji: r.emoji.clone(),
                    count: r.users.len() as u32,
                    mine,
                    others,
                }
            })
            .collect(),
        image: m.image.as_ref().map(|image| {
            let meta = m.image_metadata.as_ref();
            ImageRef {
                media: image.clone(),
                width: meta.and_then(|x| x.width),
                height: meta.and_then(|x| x.height),
                name: meta.and_then(|x| x.name.clone()),
                upload_pending: meta.is_some_and(|x| x.upload_pending),
                sticker: meta.is_some_and(|x| x.sticker),
            }
        }),
        attachment: m.attachment.as_ref().map(|file| FileRef {
            name: file.name.clone(),
            media: file.media.clone(),
            bytes: file.bytes,
            expires_at_millis: file.expires_ms,
        }),
        dm_image: s.dm_images.get(&m.id).map(|image| dm_image(s, m, image)),
        direct_file_can_accept: direct_file.is_some()
            && me != Some(m.author.pubkey.as_str())
            && crate::dm_image_view::allowed(s, m.channel_id),
        direct_file_name: direct_file.map(|invitation| invitation.name),
        call: super::social::row_call(s, m, chrono::Utc::now().timestamp()),
        card: if m.event_notice.is_some() {
            Some(MessageCard::EventNotice)
        } else if m.level_up.is_some() {
            Some(MessageCard::LevelUp)
        } else if m.poll.is_some() {
            Some(MessageCard::Poll)
        } else {
            None
        },
        poll: super::polls::poll_card(s, m, chrono::Utc::now()),
        event_host: m
            .event_notice
            .as_ref()
            .and_then(|notice| crate::guild_events::host_label(s, notice.channel_id)),
        voice_invite: invite,
        voice_invite_card: link
            .as_ref()
            .map(|link| super::invites::voice_invite_card(s, link)),
        pinned: m.pinned,
        delivery: s.dm_delivery.get(&m.id).map(|d| match d {
            crate::nostr::delivery::Delivery::Pending => Delivery::Pending,
            crate::nostr::delivery::Delivery::Accepted => Delivery::Accepted,
            crate::nostr::delivery::Delivery::Failed => Delivery::Failed,
        }),
        edit_pending: s.pending_edits.contains(&m.id),
        expires_at_millis: crate::features::message_expiry(m).map(|at| at * 1000),
        mine: powers.mine,
        can_edit: powers.can_edit,
        can_delete: powers.can_delete,
        can_pin: powers.can_pin,
        can_bookmark: bookmarks.is_some() && conversation.is_some(),
        bookmarked: bookmarks.zip(conversation.as_ref()).is_some_and(|(b, c)| {
            b.messages
                .iter()
                .any(|saved| &saved.conversation == c && saved.id == m.id)
        }),
        gif: crate::giphy::message_gif(&m.content).map(|id| crate::giphy::embed_url(&id)),
    }
}

// Inline avatars can exceed a MiB. UniFFI would allocate a separate JVM string per row.
pub(super) fn row_avatars(
    s: &AppState,
    rows: &[MessageRow],
) -> std::collections::HashMap<String, String> {
    let mut avatars = std::collections::HashMap::new();
    for row in rows {
        for key in std::iter::once(&row.author_pubkey)
            .chain(row.reply.iter().map(|reply| &reply.author_pubkey))
        {
            if !avatars.contains_key(key)
                && let Some(avatar) = picture(s, key, false, false)
            {
                avatars.insert(key.clone(), avatar);
            }
        }
    }
    avatars
}

pub(crate) fn chat_window(
    s: &AppState,
    settings: &crate::settings::ClientSettings,
    channel_id: Id,
    me: Option<&str>,
    cx: &RowContext,
) -> ChatWindow {
    let dm = s.dm_of(channel_id);
    let channel = s.channels.iter().find(|c| c.id == channel_id);
    let held = s
        .messages
        .get(&channel_id)
        .map(Vec::as_slice)
        .unwrap_or_default();
    let mark = s
        .unread_from
        .filter(|(id, _)| *id == channel_id)
        .map(|(_, mark)| mark);
    let customs = crate::compose::guild_emojis_of(s, channel_id).0;
    let rows: Vec<_> = held.iter().map(|m| message_row(s, m, cx)).collect();
    ChatWindow {
        channel_id: channel_id.to_string(),
        name: match (dm, channel) {
            (Some(dm), _) => s.display_name(&dm.other_pubkey),
            (None, Some(c)) => c.name.clone(),
            (None, None) => String::new(),
        },
        topic: channel.and_then(|c| c.topic.clone()),
        is_dm: dm.is_some(),
        dm_peer: dm.map(|d| d.other_pubkey.clone()),
        loading: crate::chat_view::history_loading(s, channel_id, dm.is_some(), false),
        syncing: dm.is_some() && s.dm_syncing,
        avatars: row_avatars(s, &rows),
        rows,
        has_older: if dm.is_some() {
            !s.dm_older.exhausted
        } else {
            crate::chat_view::has_older_page(false, held.len())
        },
        loading_older: dm.is_some() && s.dm_older.loading,
        first_unread_id: crate::chat_view::first_unread(held, mark, me).map(|id| id.to_string()),
        unread: if dm.is_some() {
            s.dm_unread(channel_id) > 0
        } else {
            s.channel_unread.contains(&channel_id)
        },
        typing: s.typers_in(channel_id),
        can_send: dm.is_some()
            || (crate::chat_view::server_takes_messages(s)
                && !crate::chat_view::composer_locked(s, channel_id)),
        quick_reactions: crate::compose::quick_reactions(&settings.recent_emoji, &customs, |_| {
            String::new()
        })
        .into_iter()
        .map(|(emoji, _)| emoji)
        .collect(),
        custom_emoji: customs.iter().map(|e| custom_emoji(s, e)).collect(),
        gifs: crate::giphy::available(),
        stickers: dm.is_none() && s.server_chat_tools,
        polls: crate::poll_card::polls_allowed(s, dm.is_some()),
    }
}

pub(crate) fn custom_emoji(s: &AppState, e: &crate::protocol::GuildEmoji) -> CustomEmoji {
    let saved = s.saved_emoji_of(&e.image);
    CustomEmoji {
        shortcode: e.shortcode.clone(),
        media: sentinel(&e.image),
        guild_id: Some(e.guild_id.to_string()),
        guild_name: s
            .guilds
            .iter()
            .find(|g| g.id == e.guild_id)
            .map(|g| g.name.clone())
            .or_else(|| saved.map(|x| x.guild_name.clone()))
            .unwrap_or_default(),
        saved_as: saved.map(|x| x.shortcode.clone()),
    }
}

pub(crate) fn unicode_emoji() -> Vec<UnicodeEmoji> {
    use emojis::Group;
    crate::compose::EMOJI_TABLE
        .iter()
        .map(|(glyph, name, group)| UnicodeEmoji {
            glyph: glyph.to_string(),
            name: name.to_string(),
            group: match group {
                Group::SmileysAndEmotion => EmojiGroup::SmileysAndEmotion,
                Group::PeopleAndBody => EmojiGroup::PeopleAndBody,
                Group::AnimalsAndNature => EmojiGroup::AnimalsAndNature,
                Group::FoodAndDrink => EmojiGroup::FoodAndDrink,
                Group::TravelAndPlaces => EmojiGroup::TravelAndPlaces,
                Group::Activities => EmojiGroup::Activities,
                Group::Objects => EmojiGroup::Objects,
                Group::Symbols => EmojiGroup::Symbols,
                Group::Flags => EmojiGroup::Flags,
            },
        })
        .collect()
}

pub(crate) fn mention_candidates(s: &AppState, channel_id: Id) -> Vec<MentionCandidate> {
    crate::compose::mention_candidates(s, channel_id)
        .into_iter()
        .map(|(pubkey, username)| MentionCandidate {
            display_name: s.display_name(&pubkey),
            avatar: picture(s, &pubkey, false, false),
            pubkey,
            username,
        })
        .collect()
}

fn health(h: crate::state::ConnectionHealth) -> Health {
    match h {
        crate::state::ConnectionHealth::Excellent => Health::Excellent,
        crate::state::ConnectionHealth::Good => Health::Good,
        crate::state::ConnectionHealth::Poor => Health::Poor,
        crate::state::ConnectionHealth::Lost => Health::Lost,
    }
}

pub(crate) fn voice(s: &AppState) -> Voice {
    let channel = s.voice.channel_id();
    let held = channel.and_then(|cid| s.channels.iter().find(|c| c.id == cid));
    let me = s.self_user.as_ref().map(|u| u.pubkey.as_str());
    let connected = s.connected_voice_channel().is_some();
    Voice {
        channel_id: channel.map(|c| c.to_string()),
        joining_channel_id: s.voice.joining_channel_id().map(|c| c.to_string()),
        channel_name: held.map(|c| c.name.clone()),
        guild_name: held
            .and_then(|c| s.guilds.iter().find(|g| g.id == c.guild_id))
            .map(|g| g.name.clone()),
        phase: match s.voice.phase() {
            crate::state::VoicePhase::Idle => VoicePhase::Idle,
            crate::state::VoicePhase::Connecting => VoicePhase::Connecting,
            crate::state::VoicePhase::Connected => VoicePhase::Connected,
            crate::state::VoicePhase::Error => VoicePhase::Error,
        },
        muted: s.voice.muted(),
        deafened: s.voice.deafened(),
        speaking: s.voice.speaking,
        occupants: channel.map_or(0, |cid| {
            s.voice_states
                .iter()
                .filter(|v| v.channel_id == Some(cid))
                .count() as u32
        }),
        ping_ms: s.voice_ping_ms,
        health: me
            .and_then(|me| s.voice_quality.get(me).copied())
            .filter(|_| connected)
            .map(health),
        bitrate_kbps: s.voice_bitrate_kbps,
        error: s.voice.error().map(str::to_string),
        camera_on: s.camera.is_on(),
        camera_starting: s.camera.is_starting(),
        sharing: s.screen_share.is_live(),
        soundboard_open: s.soundboard_open,
        dm_call: s.dm_call.is_some(),
    }
}

/// Who is in a voice channel. Only a channel the server let us see is held, and
/// only its viewers are sent who is in it (trap 30), so an unknown one is empty.
pub(crate) fn voice_occupants(
    s: &AppState,
    channel_id: Id,
    now: std::time::Instant,
) -> Vec<VoiceOccupant> {
    let Some(channel) = s.channels.iter().find(|c| c.id == channel_id) else {
        return Vec::new();
    };
    let me = s.self_user.as_ref().map(|u| u.pubkey.as_str());
    let same_channel = s.connected_voice_channel() == Some(channel_id);
    let sharers = s.screen_shares.get(&channel_id);
    let watched = s.screen_viewing.sharers();
    s.voice_states
        .iter()
        .filter(|v| v.channel_id == Some(channel_id))
        .map(|v| VoiceOccupant {
            pubkey: v.user_pubkey.clone(),
            name: s.display_name(&v.user_pubkey),
            is_self: me == Some(v.user_pubkey.as_str()),
            speaking: crate::state::rings(
                same_channel,
                v.speaking,
                s.user_muted.contains(&v.user_pubkey),
            ),
            muted: v.muted,
            deafened: v.deafened,
            camera: v.camera_on,
            streaming: sharers.is_some_and(|list| list.contains(&v.user_pubkey)),
            mobile: s.members.iter().any(|m| {
                m.guild_id == channel.guild_id && m.user.pubkey == v.user_pubkey && m.mobile
            }),
            health: s
                .voice_quality
                .get(&v.user_pubkey)
                .copied()
                .filter(|_| same_channel)
                .map(health),
            volume: s.user_volumes.get(&v.user_pubkey).copied().unwrap_or(100),
            locally_muted: s.user_muted.contains(&v.user_pubkey),
            channel_id: channel_id.to_string(),
            watching_screen: watched.contains(&v.user_pubkey),
            watching_camera: s.cameras_watching.contains(&v.user_pubkey),
            recent_sound: s
                .recent_sounds
                .get(&v.user_pubkey)
                .filter(|(_, at)| now < *at + crate::voice_controls::CHIP_SHOWN_FOR)
                .map(|(name, _)| name.clone()),
            avatar: picture(s, &v.user_pubkey, false, false),
            stats: s
                .voice_stats
                .get(&v.user_pubkey)
                .map(|t| super::diagnostics::track_stats(s.display_name(&v.user_pubkey), *t)),
            can_disconnect: crate::voice_controls::disconnect_guild(s, &v.user_pubkey).is_some(),
        })
        .collect()
}

pub(crate) type CallSince = Option<(uuid::Uuid, i64)>;

/// When the call on screen first connected, carried from the last look.
pub(crate) fn call_since(
    last: CallSince,
    view: Option<&crate::features::dm_call_view::CallView>,
    now_ms: i64,
) -> CallSince {
    let view = view?;
    match last {
        Some((id, at)) if id == view.call_id => Some((id, at)),
        _ if view.phase == crate::features::dm_call_view::Phase::Connected => {
            Some((view.call_id, now_ms))
        }
        _ => None,
    }
}

pub(crate) fn dm_call(s: &AppState, since: CallSince) -> Option<DmCall> {
    use crate::features::dm_call_view::Phase;
    let call = s.dm_call.as_ref()?;
    Some(DmCall {
        call_id: call.call_id.to_string(),
        peer: call.peer.clone(),
        peer_name: s.display_name(&call.peer),
        phase: match call.phase {
            Phase::Incoming => CallPhase::Incoming,
            Phase::Switching => CallPhase::Switching,
            Phase::Ringing => CallPhase::Ringing,
            Phase::Connecting => CallPhase::Connecting,
            Phase::Connected => CallPhase::Connected,
            Phase::Reconnecting => CallPhase::Reconnecting,
        },
        since: since
            .filter(|(id, _)| *id == call.call_id)
            .map(|(_, at)| at),
        microphone_error: call.microphone_error.clone(),
        peer_volume: s
            .user_volumes
            .get(&call.peer)
            .copied()
            .unwrap_or(100)
            .min(200),
        peer_muted: s.user_muted.contains(&call.peer),
        peer_avatar: picture(s, &call.peer, false, false),
    })
}

pub(crate) fn sticker_shelf(s: &AppState) -> StickerShelf {
    let Some(gid) = s.selected_guild.filter(|_| !s.dm_mode) else {
        return StickerShelf {
            guild_id: None,
            stickers: Vec::new(),
            can_manage: false,
            max_bytes: s.file_policy().max_sticker_bytes,
        };
    };
    StickerShelf {
        guild_id: Some(gid.to_string()),
        stickers: s
            .guild_stickers
            .get(&gid)
            .map(|list| {
                list.iter()
                    .map(|x| Sticker {
                        id: x.id.to_string(),
                        shortcode: x.shortcode.clone(),
                        media: sentinel(&x.image),
                    })
                    .collect()
            })
            .unwrap_or_default(),
        can_manage: s.can(gid, crate::protocol::Permission::ManageEmojis),
        max_bytes: s.file_policy().max_sticker_bytes,
    }
}

pub(crate) fn gif(g: crate::giphy::Gif) -> Gif {
    Gif {
        id: g.id,
        title: g.title,
        preview: g.preview,
        width: g.width,
        height: g.height,
    }
}

/// Every occupant of every voice channel held, channel by channel in guild order.
pub(crate) fn all_voice_occupants(s: &AppState, now: std::time::Instant) -> Vec<VoiceOccupant> {
    let mut voice: Vec<&crate::protocol::Channel> = s
        .channels
        .iter()
        .filter(|c| c.kind == crate::protocol::ChannelKind::Voice)
        .collect();
    voice.sort_by(|a, b| (a.guild_id, a.position, &a.name).cmp(&(b.guild_id, b.position, &b.name)));
    voice
        .into_iter()
        .flat_map(|c| voice_occupants(s, c.id, now))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::protocol::Message;

    const NO_BOOKMARKS: RowContext = RowContext { bookmarks: None };

    fn message(author: &str, content: &str) -> Message {
        serde_json::from_value(serde_json::json!({
            "id": Id::new_v4(),
            "channel_id": Id::nil(),
            "author": {"pubkey": author, "username": "typed-name"},
            "content": content,
            "created_at": "2026-11-30T10:00:00Z",
        }))
        .unwrap()
    }

    #[test]
    fn a_window_transfers_inline_avatars_once_even_for_quote_only_authors() {
        let mut s = AppState::empty();
        let avatar = format!("data:image/png;base64,{}", "A".repeat(1_451_660));
        for (key, image) in [("pat", avatar.as_str()), ("lee", "media:lee.png")] {
            s.profiles.insert(
                key.into(),
                crate::protocol::Profile {
                    pubkey: key.into(),
                    avatar: Some(image.into()),
                    ..Default::default()
                },
            );
        }
        let channel = Id::new_v4();
        let quote = crate::protocol::ReplyRef {
            message_id: Id::new_v4(),
            author_pubkey: "lee".into(),
            author_username: "Lee".into(),
            excerpt: "hello".into(),
        };
        let rows = (0..100)
            .map(|_| Message {
                channel_id: channel,
                reply_to: Some(quote.clone()),
                ..message("pat", "reply")
            })
            .collect();
        s.messages.insert(channel, rows);
        let window = chat_window(&s, &Default::default(), channel, None, &NO_BOOKMARKS);
        assert_eq!(window.rows.len(), 100);
        assert_eq!(window.avatars.len(), 2);
        assert_eq!(window.avatars["pat"], avatar);
        assert_eq!(window.avatars["lee"], "media:lee.png");
    }

    fn with_channel(markdown: bool) -> (AppState, Id) {
        let mut s = AppState::empty();
        let channel: crate::protocol::Channel = serde_json::from_value(serde_json::json!({
            "id": Id::new_v4(),
            "guild_id": Id::new_v4(),
            "name": "general",
            "kind": "text",
            "topic": "hello",
            "position": 0,
            "markdown": markdown,
        }))
        .unwrap();
        let id = channel.id;
        s.channels.push(channel);
        (s, id)
    }

    #[test]
    fn a_tree_flattens_breadth_first_with_contiguous_children() {
        let nodes = vec![
            Node::Paragraph(vec![
                Node::Text("a ".into()),
                Node::Bold(vec![Node::Text("b".into())]),
            ]),
            Node::Rule,
        ];
        let (flat, roots) = flatten(&nodes);
        assert_eq!(roots, 2);
        assert_eq!(flat[0].kind, NodeKind::Paragraph);
        assert_eq!((flat[0].first_child, flat[0].child_count), (2, 2));
        assert_eq!(flat[1].kind, NodeKind::Rule);
        assert_eq!(flat[1].child_count, 0);
        assert_eq!(flat[2].text.as_deref(), Some("a "));
        assert_eq!(flat[3].kind, NodeKind::Bold);
        assert_eq!((flat[3].first_child, flat[3].child_count), (4, 1));
        assert_eq!(flat[4].text.as_deref(), Some("b"));
    }

    #[test]
    fn a_row_parses_markdown_only_in_a_markdown_channel() {
        for (markdown, first) in [(true, NodeKind::Heading), (false, NodeKind::Text)] {
            let (s, channel) = with_channel(markdown);
            let m = Message {
                channel_id: channel,
                ..message(&"ab".repeat(32), "# title")
            };
            let row = message_row(&s, &m, &NO_BOOKMARKS);
            assert_eq!(row.nodes[0].kind, first, "markdown {markdown}");
        }
    }

    #[test]
    fn an_event_notice_names_its_host_only_when_it_is_seen() {
        let (s, channel) = with_channel(false);
        let mut m = Message {
            channel_id: channel,
            ..message(&"ab".repeat(32), "Game night")
        };
        m.event_notice = Some(crate::protocol::EventNotice {
            event_id: Id::new_v4(),
            channel_id: Some(channel),
        });
        let row = message_row(&s, &m, &NO_BOOKMARKS);
        assert_eq!(row.card, Some(MessageCard::EventNotice));
        assert_eq!(row.event_host.as_deref(), Some("# general"));
        m.event_notice = Some(crate::protocol::EventNotice {
            event_id: Id::new_v4(),
            channel_id: Some(Id::new_v4()),
        });
        assert_eq!(message_row(&s, &m, &NO_BOOKMARKS).event_host, None);
    }

    #[test]
    fn a_row_names_its_author_by_the_roster_and_says_whose_it_is() {
        let me = "cd".repeat(32);
        let (mut s, channel) = with_channel(false);
        s.self_user =
            serde_json::from_value(serde_json::json!({"pubkey": me, "username": "me-on-server"}))
                .unwrap();
        let mut m = Message {
            channel_id: channel,
            ..message(&me, "hi **you**")
        };
        m.reactions = vec![crate::protocol::Reaction {
            emoji: "👍".into(),
            users: vec![me.clone(), "ef".repeat(32)],
        }];
        let row = message_row(&s, &m, &NO_BOOKMARKS);
        assert_eq!(row.author_name, "me-on-server");
        assert!(row.mine && row.can_edit && row.can_delete && !row.can_pin);
        assert_eq!(row.reactions[0].count, 2);
        assert!(row.reactions[0].mine);
        assert_eq!(row.card, None);
        assert_eq!(row.content, "hi **you**");
        assert_eq!(row.reactions[0].others.len(), 1);

        let theirs = Message {
            channel_id: channel,
            ..message(&"ef".repeat(32), "yo")
        };
        let row = message_row(&s, &theirs, &NO_BOOKMARKS);
        assert_eq!(row.author_name, "typed-name");
        assert!(!row.mine && !row.can_edit && !row.can_delete);
    }

    #[test]
    fn a_window_marks_the_first_unread_from_someone_else() {
        let me = "cd".repeat(32);
        let (mut s, channel) = with_channel(false);
        let older = Message {
            channel_id: channel,
            ..message(&"ef".repeat(32), "old")
        };
        let mut newer = Message {
            channel_id: channel,
            ..message(&"ef".repeat(32), "new")
        };
        newer.created_at += chrono::Duration::minutes(5);
        let mark = older.created_at.timestamp_millis();
        s.messages.insert(channel, vec![older, newer.clone()]);
        s.unread_from = Some((channel, mark));
        let settings = crate::settings::ClientSettings::default();
        let window = chat_window(&s, &settings, channel, Some(&me), &NO_BOOKMARKS);
        assert_eq!(window.name, "general");
        assert!(!window.is_dm && window.dm_peer.is_none());
        assert_eq!(window.topic.as_deref(), Some("hello"));
        assert_eq!(window.first_unread_id, Some(newer.id.to_string()));
        assert_eq!(window.quick_reactions.len(), 4);
        assert_eq!(window.rows.len(), 2);
        assert!(!window.can_send, "not Ready yet");
        assert!(!window.has_older);
    }

    #[test]
    fn channels_come_ordered_by_position_then_name() {
        let mut s = AppState::empty();
        let guild = Id::new_v4();
        for (name, position, kind) in [("b", 1, "text"), ("a", 1, "voice"), ("z", 0, "divider")] {
            s.channels.push(
                serde_json::from_value(serde_json::json!({
                    "id": Id::new_v4(), "guild_id": guild, "name": name,
                    "kind": kind, "topic": null, "position": position,
                }))
                .unwrap(),
            );
        }
        let names: Vec<_> = channels(&s, guild)
            .into_iter()
            .map(|c| (c.name, c.kind))
            .collect();
        assert_eq!(
            names,
            [
                ("z".to_string(), ChannelKind::Divider),
                ("a".to_string(), ChannelKind::Voice),
                ("b".to_string(), ChannelKind::Text)
            ]
        );
    }

    fn voice_state(pubkey: &str, guild: Id, channel: Id) -> crate::protocol::VoiceState {
        crate::protocol::VoiceState {
            user_pubkey: pubkey.to_string(),
            guild_id: guild,
            channel_id: Some(channel),
            muted: true,
            deafened: false,
            speaking: true,
            camera_on: true,
            screen_sharing: false,
            screen_watching: Vec::new(),
            camera_watching: Vec::new(),
        }
    }

    fn in_voice() -> (AppState, Id, Id) {
        let (mut s, text) = with_channel(false);
        let guild = s.channels[0].guild_id;
        let voice: crate::protocol::Channel = serde_json::from_value(serde_json::json!({
            "id": Id::new_v4(),
            "guild_id": guild,
            "name": "Lounge",
            "kind": "voice",
            "position": 1,
        }))
        .unwrap();
        let channel = voice.id;
        s.channels.push(voice);
        let _ = text;
        s.self_user = Some(crate::protocol::User {
            pubkey: "me".into(),
            username: "me".into(),
        });
        s.voice_states = vec![
            voice_state("me", guild, channel),
            voice_state("peer", guild, channel),
        ];
        (s, guild, channel)
    }

    #[test]
    fn my_voice_bar_says_where_i_am_and_how_it_goes() {
        let idle = voice(&AppState::empty());
        assert_eq!(idle.phase, VoicePhase::Idle);
        assert!(idle.channel_id.is_none() && idle.error.is_none());

        let (mut s, _, channel) = in_voice();
        s.voice.force(crate::state::CallState::Connected(channel));
        s.voice_ping_ms = Some(42);
        s.voice_quality
            .insert("me".into(), crate::state::ConnectionHealth::Poor);
        let bar = voice(&s);
        assert_eq!(bar.channel_id, Some(channel.to_string()));
        assert_eq!(bar.channel_name.as_deref(), Some("Lounge"));
        assert_eq!(bar.phase, VoicePhase::Connected);
        assert_eq!((bar.occupants, bar.ping_ms), (2, Some(42)));
        assert_eq!(bar.health, Some(Health::Poor));

        s.voice
            .force(crate::state::CallState::Failed("no SFU".into()));
        let failed = voice(&s);
        assert_eq!(failed.phase, VoicePhase::Error);
        assert_eq!(failed.error.as_deref(), Some("no SFU"));
        assert_eq!(
            failed.health, None,
            "a call we are not in has no health of ours"
        );
    }

    #[test]
    fn occupants_are_only_of_a_channel_we_hold_and_health_only_of_our_own_call() {
        let (mut s, guild, channel) = in_voice();
        assert!(
            voice_occupants(&s, Id::new_v4(), std::time::Instant::now()).is_empty(),
            "trap 30"
        );
        s.screen_shares.insert(channel, vec!["peer".into()]);
        s.user_volumes.insert("peer".into(), 150);
        s.voice_quality
            .insert("peer".into(), crate::state::ConnectionHealth::Good);
        s.members.push(
            serde_json::from_value(serde_json::json!({
                "guild_id": guild,
                "user": {"pubkey": "peer", "username": "Pat"},
                "online": true,
                "mobile": true,
            }))
            .unwrap(),
        );
        let list = voice_occupants(&s, channel, std::time::Instant::now());
        assert_eq!(list.len(), 2);
        let peer = list.iter().find(|o| o.pubkey == "peer").unwrap();
        assert_eq!(peer.name, "Pat");
        assert!(!peer.is_self && peer.streaming && peer.mobile && peer.camera);
        assert!(peer.muted && !peer.deafened);
        assert!(
            !peer.speaking,
            "talking in a call I am not in lights nothing"
        );
        assert_eq!((peer.volume, peer.health), (150, None));
        assert!(peer.stats.is_none() && !peer.can_disconnect);
        s.voice_stats
            .insert("peer".into(), crate::state::TrackStats::Unavailable);
        let list = voice_occupants(&s, channel, std::time::Instant::now());
        let peer = list.iter().find(|o| o.pubkey == "peer").unwrap();
        assert_eq!(
            peer.stats,
            Some(super::super::TrackStats::Unavailable { name: "Pat".into() })
        );
        assert!(
            list.iter()
                .any(|o| o.pubkey == "me" && o.is_self && !o.streaming)
        );

        s.voice.force(crate::state::CallState::Connected(channel));
        let list = voice_occupants(&s, channel, std::time::Instant::now());
        let peer = list.iter().find(|o| o.pubkey == "peer").unwrap();
        assert_eq!(peer.health, Some(Health::Good));
        assert!(peer.speaking, "in my call, talking lights the ring");

        s.user_muted.insert("peer".into());
        let list = voice_occupants(&s, channel, std::time::Instant::now());
        let peer = list.iter().find(|o| o.pubkey == "peer").unwrap();
        assert!(!peer.speaking, "nor for someone I muted");
    }

    #[test]
    fn a_call_is_timed_from_when_it_first_connected() {
        use crate::features::dm_call_view::{CallView, Phase};
        let id = uuid::Uuid::new_v4();
        let view = |phase| CallView {
            call_id: id,
            peer: "peer".into(),
            phase,
            microphone_error: None,
        };
        assert_eq!(call_since(None, Some(&view(Phase::Ringing)), 10), None);
        let since = call_since(None, Some(&view(Phase::Connected)), 20);
        assert_eq!(since, Some((id, 20)));
        assert_eq!(
            call_since(since, Some(&view(Phase::Reconnecting)), 30),
            since
        );
        assert_eq!(call_since(since, None, 40), None);
        let other = CallView {
            call_id: uuid::Uuid::new_v4(),
            ..view(Phase::Ringing)
        };
        assert_eq!(call_since(since, Some(&other), 50), None);

        let mut s = AppState::empty();
        assert!(dm_call(&s, since).is_none());
        s.dm_call = Some(view(Phase::Connected));
        let call = dm_call(&s, since).unwrap();
        assert_eq!((call.phase, call.since), (CallPhase::Connected, Some(20)));
        assert_eq!(call.peer, "peer");
    }

    #[test]
    fn colours_become_argb_whatever_css_spelled_them() {
        assert_eq!(argb("#fff"), Some(0xFFFF_FFFF));
        assert_eq!(argb("#102030"), Some(0xFF10_2030));
        assert_eq!(argb("hsl(0, 100%, 50%)"), Some(0xFFFF_0000));
        assert_eq!(argb("hsl(120, 100%, 25%)"), Some(0xFF00_8000));
        assert_eq!(argb("#12345"), None);
        assert_eq!(argb("red"), None);
        assert!(argb(&crate::identity::signature_accent(&"ab".repeat(32))).is_some());
    }

    fn guild_json(id: Id, owner: &str, extra: serde_json::Value) -> crate::protocol::Guild {
        let mut value = serde_json::json!({
            "id": id, "name": format!("g-{id}"), "icon": null, "owner_pubkey": owner,
        });
        value
            .as_object_mut()
            .unwrap()
            .extend(extra.as_object().unwrap().clone());
        serde_json::from_value(value).unwrap()
    }

    fn member_of(guild: Id, pubkey: &str, online: bool, xp: u64) -> crate::protocol::Member {
        serde_json::from_value(serde_json::json!({
            "guild_id": guild,
            "user": {"pubkey": pubkey, "username": format!("user-{pubkey}")},
            "online": online,
            "xp": xp,
        }))
        .unwrap()
    }

    fn me(s: &mut AppState, pubkey: &str) {
        s.self_user = Some(crate::protocol::User {
            pubkey: pubkey.into(),
            username: "me".into(),
        });
    }

    #[test]
    fn guilds_come_in_rail_order_with_what_the_rail_and_menu_need() {
        let mut s = AppState::empty();
        me(&mut s, "me");
        let (mine, theirs, system) = (Id::new_v4(), Id::new_v4(), Id::new_v4());
        s.guilds = vec![
            guild_json(theirs, "them", serde_json::json!({"accent": "#ff0000"})),
            guild_json(system, "", serde_json::json!({})),
            guild_json(mine, "me", serde_json::json!({})),
        ];
        let channel: crate::protocol::Channel = serde_json::from_value(serde_json::json!({
            "id": Id::new_v4(), "guild_id": theirs, "name": "general", "kind": "text", "position": 0,
        }))
        .unwrap();
        s.channel_unread.insert(channel.id);
        s.channel_mentions.insert(channel.id, 2);
        s.channels.push(channel);
        s.set_guild_muted(system, true);

        let rows = guilds(&s, &[system], chrono::Utc::now());
        let ids: Vec<_> = rows.iter().map(|g| g.id.clone()).collect();
        assert_eq!(
            ids,
            [system.to_string(), mine.to_string(), theirs.to_string()],
            "saved order first, then owned"
        );
        let theirs_row = &rows[2];
        assert_eq!(theirs_row.accent, Some(0xFFFF_0000));
        assert!(theirs_row.unread);
        assert_eq!(theirs_row.mentions, 2);
        assert!(!theirs_row.can.owner && !theirs_row.can.manage_channels);
        assert!(rows[0].muted && rows[0].can.system && !rows[0].can.owner);
        let mine_row = &rows[1];
        assert!(mine_row.can.owner && mine_row.can.manage_channels && mine_row.can.can_delete);
        assert!(mine_row.leveling.enabled);
    }

    #[test]
    fn a_channel_row_says_its_own_mute_apart_from_its_guilds() {
        let (mut s, channel) = with_channel(false);
        let guild = s.channels[0].guild_id;
        let voice: crate::protocol::Channel = serde_json::from_value(serde_json::json!({
            "id": Id::new_v4(), "guild_id": guild, "name": "secret", "kind": "voice", "position": 1,
            "access": {"roles": [], "users": ["ab"]},
        }))
        .unwrap();
        s.channels.push(voice);
        s.set_guild_muted(guild, true);
        s.channel_unread.insert(channel);
        let rows = channels(&s, guild);
        assert!(
            rows[0].muted && !rows[0].own_mute,
            "the guild is muted, not the channel"
        );
        assert!(!rows[0].unread, "a muted channel shows no unread");
        assert_eq!(
            rows[1].access,
            Some(ChannelAccess {
                roles: vec![],
                users: vec!["ab".into()],
                visible: false,
                min_level: None,
            })
        );
        s.set_guild_muted(guild, false);
        s.set_channel_muted(channel, true);
        let rows = channels(&s, guild);
        assert!(rows[0].muted && rows[0].own_mute);
    }

    #[test]
    fn members_carry_their_badge_crown_powers_and_call() {
        let mut s = AppState::empty();
        me(&mut s, "me");
        let gid = Id::new_v4();
        s.guilds.push(guild_json(gid, "me", serde_json::json!({})));
        s.members = vec![
            member_of(gid, "me", true, 0),
            member_of(gid, "pat", true, 500),
            member_of(gid, "off", false, 0),
        ];
        s.activities.insert(
            "pat".into(),
            serde_json::from_value(serde_json::json!({"kind": "playing", "name": "Factorio"}))
                .unwrap(),
        );
        s.voice_states.push(crate::protocol::VoiceState {
            user_pubkey: "pat".into(),
            guild_id: gid,
            channel_id: Some(Id::new_v4()),
            muted: true,
            deafened: false,
            speaking: false,
            camera_on: false,
            screen_sharing: false,
            screen_watching: Vec::new(),
            camera_watching: Vec::new(),
        });
        let list = members(&s, gid);
        let pat = list.iter().find(|m| m.pubkey == "pat").unwrap();
        assert_eq!(pat.level_badge, Some(protocol_level(500)));
        assert!(pat.subtitle_is_activity);
        assert!(pat.subtitle.as_deref().unwrap().ends_with("Factorio"));
        assert!(pat.in_call && pat.voice_muted && !pat.voice_deafened);
        assert!(pat.can.kick && pat.can.ban && pat.can.adjust_xp && pat.can.disconnect);
        let mine = list.iter().find(|m| m.pubkey == "me").unwrap();
        assert!(mine.is_self && mine.owner && !mine.can.kick);
        assert_eq!(mine.level_badge, None, "Lv1 separates nobody");

        let sections = member_sections(&s, gid);
        assert_eq!(sections.len(), 2);
        assert_eq!(sections[0].kind, SectionKind::Online);
        assert_eq!(sections[0].pubkeys.len(), 2);
        assert_eq!(
            (sections[1].kind, sections[1].pubkeys.clone()),
            (SectionKind::Offline, vec!["off".to_string()])
        );
    }

    fn protocol_level(xp: u64) -> u32 {
        crate::protocol::level_progress(xp).0
    }

    fn ranked() -> crate::protocol::Leveling {
        let tier = |xp, name: &str| crate::protocol::LevelTier {
            xp,
            name: name.into(),
            color: Some("#00ff00".into()),
            emoji: "🎖".into(),
        };
        crate::protocol::Leveling {
            enabled: true,
            tiers: vec![tier(0, "Novice"), tier(50, "Soldier")],
            member_sort: crate::protocol::MemberSort::Rank,
            ..Default::default()
        }
    }

    #[test]
    fn progress_runs_to_the_next_rank_or_the_next_level() {
        let p = level_progress(&ranked(), 25);
        assert_eq!(p.rank.as_deref(), Some("Novice"));
        assert_eq!(p.rank_color, Some(0xFF00_FF00));
        assert_eq!(
            (p.target, p.next_rank.as_deref(), p.next_level),
            (Some(50), Some("Soldier"), None)
        );
        assert_eq!(p.percent, 50);
        let p = level_progress(&crate::protocol::Leveling::default(), 34);
        assert_eq!((p.level, p.rank.clone(), p.next_level), (3, None, Some(4)));
        assert_eq!(p.target, Some(60));
    }

    #[test]
    fn ranked_members_are_listed_under_their_rank() {
        let mut s = AppState::empty();
        let gid = Id::new_v4();
        s.guilds.push(guild_json(
            gid,
            "owner",
            serde_json::json!({"leveling": serde_json::to_value(ranked()).unwrap()}),
        ));
        s.members = vec![member_of(gid, "a", true, 70), member_of(gid, "b", true, 10)];
        let sections = member_sections(&s, gid);
        let titles: Vec<_> = sections.iter().map(|x| (x.kind, x.title.clone())).collect();
        assert_eq!(
            titles,
            [
                (SectionKind::Rank, Some("Soldier".to_string())),
                (SectionKind::Rank, Some("Novice".to_string()))
            ]
        );
        let a = members(&s, gid)
            .into_iter()
            .find(|m| m.pubkey == "a")
            .unwrap();
        assert_eq!(a.rank.map(|r| r.name).as_deref(), Some("Soldier"));
        assert_eq!(a.level_badge, None, "a ranked member wears no number");
    }

    #[test]
    fn a_profile_card_has_guild_facts_only_outside_a_dm() {
        let mut s = AppState::empty();
        me(&mut s, "me");
        let gid = Id::new_v4();
        s.guilds.push(guild_json(gid, "me", serde_json::json!({})));
        s.selected_guild = Some(gid);
        let role: crate::protocol::Role = serde_json::from_value(serde_json::json!({
            "id": Id::new_v4(), "guild_id": gid, "name": "Mod", "color": "#0000ff",
            "permissions": [], "position": 0,
        }))
        .unwrap();
        let mut pat = member_of(gid, "pat", true, 120);
        pat.roles.push(role.id);
        s.roles.insert(gid, vec![role]);
        s.members = vec![member_of(gid, "me", true, 30), pat];
        s.contacts = s.contacts.clone().with(crate::nostr::nip02::Contact {
            pubkey: "pat".into(),
            relay: None,
            petname: None,
        });
        let card = profile_card(&s, "pat".into(), false);
        assert_eq!(card.roles.len(), 1);
        assert_eq!(card.roles[0].color, Some(0xFF00_00FF));
        assert_eq!(card.progress.as_ref().map(|p| p.xp), Some(120));
        assert!(card.is_contact && !card.is_self);
        let beside_dm = profile_card(&s, "pat".into(), true);
        assert!(beside_dm.roles.is_empty() && beside_dm.progress.is_none());
        assert_eq!(roles(&s, gid).len(), 1);

        let account = my_account(&s).unwrap();
        assert_eq!((account.pubkey.as_str(), account.progress.xp), ("me", 30));
        assert!(my_account(&AppState::empty()).is_none());
    }

    fn with_dm(peer: &str) -> (AppState, Id) {
        let mut s = AppState::empty();
        me(&mut s, &"cd".repeat(32));
        let channel = crate::nostr::nip17::conversation_id(peer);
        s.dms.push(crate::state::DmInfo {
            channel_id: channel,
            other_pubkey: peer.into(),
        });
        (s, channel)
    }

    #[test]
    fn dm_avatar_uses_disk_only_until_the_peer_profile_is_known() {
        let peer = "ab".repeat(32);
        let (mut s, _) = with_dm(&peer);
        s.accept_dm(&peer);
        let avatar = |s: &AppState| {
            dms(s, crate::dm_standing::DmStanding::Inbox, 0)[0]
                .avatar
                .clone()
        };
        assert_eq!(avatar(&s), Some(format!("cached-avatar:{peer}")));
        s.profiles.insert(
            peer.clone(),
            crate::protocol::Profile {
                pubkey: peer.clone(),
                avatar: Some("media:current.png".into()),
                ..Default::default()
            },
        );
        assert_eq!(avatar(&s).as_deref(), Some("media:current.png"));
        s.profiles.get_mut(&peer).unwrap().avatar = None;
        assert_eq!(avatar(&s), None);
    }

    #[test]
    fn the_dm_list_splits_the_inbox_from_requests_with_previews() {
        let peer = "ef".repeat(32);
        let (mut s, channel) = with_dm(&peer);
        let incoming = Message {
            channel_id: channel,
            ..message(&peer, "hello **there**")
        };
        s.messages.insert(channel, vec![incoming]);
        assert!(dms(&s, crate::dm_standing::DmStanding::Inbox, 0).is_empty());
        let requests = dms(&s, crate::dm_standing::DmStanding::Request, 0);
        assert_eq!(requests.len(), 1);
        assert_eq!(requests[0].standing, DmStanding::Request);
        assert_eq!(requests[0].preview.as_deref(), Some("hello there"));

        s.accept_dm(&peer);
        s.change_dm_unread(channel, crate::state::UnreadChange::Arrived);
        let inbox = dms(&s, crate::dm_standing::DmStanding::Inbox, 0);
        assert_eq!((inbox.len(), inbox[0].unread), (1, 1));
        assert_eq!(rail(&s, &Default::default(), None).dm_unread, 1);
        s.mark_dm_read(channel);
        assert_eq!(
            dms(&s, crate::dm_standing::DmStanding::Inbox, 0)[0].unread,
            0
        );
    }

    #[test]
    fn a_dm_window_names_the_peer_and_marks_delivery() {
        let peer = "ef".repeat(32);
        let (mut s, channel) = with_dm(&peer);
        let mine = Message {
            channel_id: channel,
            ..message(&"cd".repeat(32), "sent")
        };
        s.dm_delivery
            .insert(mine.id, crate::nostr::delivery::Delivery::Pending);
        s.messages.insert(channel, vec![mine]);
        s.dm_older.loading = true;
        let settings = crate::settings::ClientSettings::default();
        let window = chat_window(&s, &settings, channel, None, &NO_BOOKMARKS);
        assert!(window.is_dm && window.can_send && window.loading_older && !window.stickers);
        assert_eq!(window.name, s.display_name(&peer));
        assert_eq!(window.dm_peer.as_deref(), Some(peer.as_str()));
        assert_eq!(window.rows[0].delivery, Some(Delivery::Pending));
        assert!(window.rows[0].mine && window.rows[0].can_edit && !window.rows[0].can_pin);
        assert!(!window.rows[0].can_bookmark, "no store loaded");
        let held = crate::bookmarks::State {
            loaded: true,
            ..Default::default()
        };
        let cx = RowContext {
            bookmarks: Some(&held),
        };
        let row = message_row(&s, &s.messages[&channel][0], &cx);
        assert!(row.can_bookmark && !row.bookmarked);

        let candidates = mention_candidates(&s, channel);
        assert_eq!(candidates.len(), 2, "a DM's two people");
        assert!(unicode_emoji().iter().any(|e| e.glyph == "👍"));
    }

    #[test]
    fn the_rail_says_each_probe_and_why_one_is_down() {
        use crate::net::Reach;
        use crate::rail::Probe;
        let probes = std::collections::HashMap::from([
            ("a".to_string(), Probe::Checking),
            ("b".to_string(), Probe::Done(Reach::Down("refused".into()))),
            ("c".to_string(), Probe::Done(Reach::Up { name: None })),
        ]);
        let rail = rail(&AppState::empty(), &probes, Some("b".into()));
        assert_eq!(rail.reach["a"], ServerReach::Checking);
        assert_eq!(rail.reach["b"], ServerReach::Down);
        assert_eq!(rail.down_reason["b"], "refused");
        assert_eq!(rail.reach["c"], ServerReach::Up);
        assert_eq!(rail.switching_to.as_deref(), Some("b"));
    }

    #[test]
    fn a_switch_prompt_names_the_call_it_would_end() {
        let (mut s, _, channel) = in_voice();
        s.voice.force(crate::state::CallState::Connected(channel));
        let prompt = switch_prompt(&s, "Elsewhere".into());
        assert_eq!(prompt.call_channel.as_deref(), Some("Lounge"));
        assert_eq!(prompt.hosting_others, None);
        assert!(rules_prompt(&s).is_none());
        s.rules_prompt = Some(crate::state::RulesPrompt {
            guild_id: Id::new_v4(),
            guild_name: Some("Home".into()),
            rules: "Be kind.".into(),
            invite_code: None,
        });
        assert_eq!(
            rules_prompt(&s),
            Some(RulesPrompt {
                guild_name: Some("Home".into()),
                rules: "Be kind.".into()
            })
        );
    }

    #[test]
    fn emoji_say_where_they_came_from_and_what_i_saved_them_as() {
        let mut s = AppState::empty();
        let gid = Id::new_v4();
        s.guilds
            .push(guild_json(gid, "me", serde_json::json!({"name": "Den"})));
        let e = crate::protocol::GuildEmoji {
            id: Id::new_v4(),
            guild_id: gid,
            shortcode: "lp".into(),
            image: "ab.png".into(),
            added_by: String::new(),
            created_ms: 0,
        };
        s.saved_emoji.push(crate::settings::SavedEmoji {
            shortcode: "mine".into(),
            image: "ab.png".into(),
            guild_id: gid,
            guild_name: "Old name".into(),
            blossom_url: None,
        });
        let row = custom_emoji(&s, &e);
        assert_eq!(row.media, "media:ab.png");
        assert_eq!(
            (row.guild_name.as_str(), row.saved_as.as_deref()),
            ("Den", Some("mine"))
        );
        s.guilds.clear();
        assert_eq!(
            custom_emoji(&s, &e).guild_name,
            "Old name",
            "a guild left behind"
        );
        assert_eq!(sentinel("media:x.png"), "media:x.png");
        s.guild_emojis.insert(gid, vec![e]);
        let media = |emoji| emoji_media(&s, gid, emoji);
        assert_eq!(media(":lp:").as_deref(), Some("media:ab.png"));
        assert_eq!(media("🎖"), None, "a character is drawn as it is");
        assert_eq!(media(":gone:"), None, "a code the guild no longer has");
        assert_eq!(
            emoji_media(&s, Id::new_v4(), ":lp:"),
            None,
            "another guild's"
        );
        assert_eq!(
            sentinel("data:image/png;base64,AA"),
            "data:image/png;base64,AA"
        );

        let table = unicode_emoji();
        assert_eq!(table[0].group, EmojiGroup::SmileysAndEmotion);
        assert_eq!(table.last().unwrap().group, EmojiGroup::Flags);
    }

    #[test]
    fn the_shelf_is_the_selected_guilds_and_says_who_may_manage_it() {
        let mut s = AppState::empty();
        me(&mut s, "me");
        assert!(sticker_shelf(&s).guild_id.is_none());
        let gid = Id::new_v4();
        s.guilds.push(guild_json(gid, "me", serde_json::json!({})));
        s.selected_guild = Some(gid);
        s.guild_stickers.insert(
            gid,
            vec![crate::protocol::GuildEmoji {
                id: Id::new_v4(),
                guild_id: gid,
                shortcode: "wave".into(),
                image: "media:cd.webp".into(),
                added_by: String::new(),
                created_ms: 0,
            }],
        );
        let shelf = sticker_shelf(&s);
        assert_eq!(shelf.guild_id, Some(gid.to_string()));
        assert!(shelf.can_manage);
        assert_eq!(shelf.stickers[0].media, "media:cd.webp");
        assert_eq!(
            shelf.max_bytes,
            crate::protocol::ServerLimits::default().max_sticker_bytes
        );
    }

    #[test]
    fn occupants_say_what_i_watch_and_the_sound_they_just_played() {
        let (mut s, _, channel) = in_voice();
        let now = std::time::Instant::now();
        s.recent_sounds
            .insert("peer".into(), ("airhorn".into(), now));
        s.cameras_watching.insert("peer".into());
        s.screen_viewing.watch("peer");
        let all = all_voice_occupants(&s, now);
        assert_eq!(all.len(), 2);
        let peer = all.iter().find(|o| o.pubkey == "peer").unwrap();
        assert_eq!(peer.channel_id, channel.to_string());
        assert!(peer.watching_camera && peer.watching_screen);
        assert_eq!(peer.recent_sound.as_deref(), Some("airhorn"));
        let later = now + crate::voice_controls::CHIP_SHOWN_FOR;
        let peer = voice_occupants(&s, channel, later)
            .into_iter()
            .find(|o| o.pubkey == "peer")
            .unwrap();
        assert_eq!(peer.recent_sound, None, "the chip is gone");
    }

    #[test]
    fn pictures_are_the_ones_avatar_draws() {
        let mut s = AppState::empty();
        me(&mut s, "me");
        let gid = Id::new_v4();
        s.profiles.insert(
            "pat".into(),
            crate::protocol::Profile {
                pubkey: "pat".into(),
                avatar: Some("media:pat.png".into()),
                banner: Some("media:wide.jpg".into()),
                ..Default::default()
            },
        );
        s.members = vec![member_of(gid, "pat", true, 0)];
        assert_eq!(members(&s, gid)[0].avatar.as_deref(), Some("media:pat.png"));
        let card = profile_card(&s, "pat".into(), true);
        assert_eq!(
            (card.avatar.as_deref(), card.banner.as_deref()),
            (Some("media:pat.png"), Some("media:wide.jpg"))
        );
        let gif = Message {
            channel_id: Id::nil(),
            ..message("pat", &crate::giphy::link("abc123"))
        };
        let row = message_row(&s, &gif, &NO_BOOKMARKS);
        assert_eq!(row.gif, Some(crate::giphy::embed_url("abc123")));
        let avatars = row_avatars(&s, &[row.clone(), row]);
        assert_eq!(avatars.len(), 1);
        assert_eq!(avatars["pat"], "media:pat.png");
    }
}
