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

#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Record)]
pub struct RelayCount {
    pub up: u32,
    pub total: u32,
}

#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct Session {
    pub server: KnownServer,
    pub is_operator: bool,
}

#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct Guild {
    pub id: String,
    pub name: String,
    pub icon: Option<String>,
    pub icon_image: Option<String>,
    pub owner_pubkey: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum ChannelKind {
    Text,
    Voice,
    Category,
    Divider,
}

#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct Channel {
    pub id: String,
    pub guild_id: String,
    pub name: String,
    pub kind: ChannelKind,
    pub topic: Option<String>,
    pub position: u32,
}

#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct Member {
    pub pubkey: String,
    pub name: String,
    pub online: bool,
    pub mobile: bool,
    pub bot: bool,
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

#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct ReplyPreview {
    pub message_id: String,
    pub author_pubkey: String,
    pub author_name: String,
    pub author_color: String,
    pub excerpt: String,
}

#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct Reaction {
    pub emoji: String,
    pub count: u32,
    pub mine: bool,
    /// The other reactors' resolved names, at most `REACTORS_NAMED`, for the label.
    pub others: Vec<String>,
}

/// `LevelTier`, drawn as its emoji beside the name.
#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct Rank {
    pub name: String,
    pub emoji: String,
}

/// `nostr::delivery::Delivery`: an outgoing DM's relay state.
#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum Delivery {
    Pending,
    Accepted,
    Failed,
}

#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct CustomEmoji {
    pub shortcode: String,
    /// The picture's `media:` sentinel.
    pub media: String,
}

#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct UnicodeEmoji {
    pub glyph: String,
    pub name: String,
}

/// Someone `@` can complete to: `username` is what a mention spells.
#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct MentionCandidate {
    pub pubkey: String,
    pub username: String,
    pub display_name: String,
}

/// A picture or a file: never bytes, only its `media:` sentinel (trap 3).
#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct MediaItem {
    pub sentinel: String,
    pub name: Option<String>,
    pub size: Option<u64>,
    pub width: Option<u32>,
    pub height: Option<u32>,
    pub image: bool,
    pub upload_pending: bool,
    pub sticker: bool,
    pub expires_at_ms: Option<i64>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum RowKind {
    Message,
    Poll,
    /// Posted by the server as an event starts; the content is the event's name.
    EventNotice,
    VoiceInvite,
}

#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct MessageRow {
    pub id: String,
    pub channel_id: String,
    pub kind: RowKind,
    pub author_pubkey: String,
    pub author_name: String,
    pub author_color: String,
    pub created_at_ms: i64,
    pub edited_at_ms: Option<i64>,
    /// As sent, invite link and all: what Copy copies and an edit starts from.
    pub text: String,
    pub content: Vec<FlatNode>,
    pub roots: u32,
    pub markdown: bool,
    /// Only emoji, few enough to draw large (`emoji::jumbo`).
    pub jumbo: bool,
    /// Names here with a space that this message mentions (`spaced_mentions`).
    pub spaced_mentions: Vec<String>,
    pub mentions_me: bool,
    pub bot: bool,
    pub rank: Option<Rank>,
    /// What a reply to this row quotes (`reply_excerpt`).
    pub reply_excerpt: String,
    pub reply: Option<ReplyPreview>,
    pub reactions: Vec<Reaction>,
    pub media: Vec<MediaItem>,
    /// A voice invite's end: the row goes then.
    pub expires_at_ms: Option<i64>,
    pub edited: bool,
    pub pinned: bool,
    pub delivery: Option<Delivery>,
    /// An edit sent and not yet confirmed (`pending_edits`).
    pub edit_pending: bool,
    pub mine: bool,
    pub can_edit: bool,
    pub can_delete: bool,
    pub can_pin: bool,
}

#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct ChatWindow {
    pub channel_id: String,
    pub channel_name: String,
    pub topic: Option<String>,
    pub is_dm: bool,
    /// `channel_unread` holds it: viewing it should mark it read.
    pub unread: bool,
    pub loading: bool,
    pub has_older: bool,
    pub can_send: bool,
    pub typing: Vec<String>,
    pub unread_from: Option<String>,
    pub rows: Vec<MessageRow>,
    /// The four the message menu offers, a guild emoji as `:code:` (`quick_reactions`).
    pub quick_reactions: Vec<String>,
    /// The guild's emoji; a DM's saved ones are not projected yet.
    pub custom_emoji: Vec<CustomEmoji>,
    pub gifs: bool,
    pub stickers: bool,
}

const REACTORS_NAMED: usize = 12;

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
}

pub(crate) fn found_identity(found: &crate::identity::FoundIdentity) -> FoundIdentity {
    FoundIdentity {
        pubkey: found.pubkey.clone(),
        npub: crate::identity::npub_of(&found.pubkey),
        display_name: found.display_name.clone(),
    }
}

pub(crate) fn identity(id: &crate::identity::Identity) -> Identity {
    Identity {
        pubkey: id.pubkey.clone(),
        npub: id.npub(),
        display_name: id.display_name.clone(),
        has_phrase: matches!(id.source, crate::identity::IdentitySource::Phrase(_)),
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

pub(crate) fn guilds(s: &AppState) -> Vec<Guild> {
    s.guilds
        .iter()
        .map(|g| Guild {
            id: g.id.to_string(),
            name: g.name.clone(),
            icon: g.icon.clone(),
            icon_image: g.icon_image.clone(),
            owner_pubkey: g.owner_pubkey.clone(),
        })
        .collect()
}

/// Ordered by position, then name.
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
            kind: match c.kind {
                crate::protocol::ChannelKind::Text => ChannelKind::Text,
                crate::protocol::ChannelKind::Voice => ChannelKind::Voice,
                crate::protocol::ChannelKind::Category => ChannelKind::Category,
                crate::protocol::ChannelKind::Divider => ChannelKind::Divider,
            },
            topic: c.topic.clone(),
            position: c.position,
        })
        .collect()
}

pub(crate) fn members(s: &AppState, guild_id: Id) -> Vec<Member> {
    s.members
        .iter()
        .filter(|m| m.guild_id == guild_id)
        .map(|m| Member {
            pubkey: m.user.pubkey.clone(),
            name: s.display_name(&m.user.pubkey),
            online: m.online,
            mobile: m.mobile,
            bot: m.bot,
        })
        .collect()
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

pub(crate) fn message_row(s: &AppState, m: &crate::protocol::Message) -> MessageRow {
    let guild_id = crate::chat_view::guild_of(s, m.channel_id);
    let markdown = s
        .channels
        .iter()
        .find(|c| c.id == m.channel_id)
        .is_some_and(|c| c.markdown);
    let invite = crate::features::parse_voice_invite(&m.content).is_some();
    let shown = if invite {
        crate::features::strip_voice_invite(&m.content)
    } else {
        m.content.clone()
    };
    let (content, roots) = flatten(&markup_parse::parse(&shown, markdown));
    let powers = crate::chat_view::row_powers(s, m, guild_id);
    let me = s.self_user.as_ref().map(|u| u.pubkey.as_str());
    let extra = s.dm_emoji.get(&m.id);
    let jumbo = crate::emoji::jumbo(&shown, |code| {
        guild_id.is_some_and(|g| s.emoji_image(g, code).is_some())
            || extra.is_some_and(|e| e.iter().any(|(c, url)| c == code && !url.is_empty()))
    });
    let mut media = Vec::new();
    if let Some(image) = &m.image {
        let meta = m.image_metadata.as_ref();
        media.push(MediaItem {
            sentinel: image.clone(),
            name: meta.and_then(|x| x.name.clone()),
            size: None,
            width: meta.and_then(|x| x.width),
            height: meta.and_then(|x| x.height),
            image: true,
            upload_pending: meta.is_some_and(|x| x.upload_pending),
            sticker: meta.is_some_and(|x| x.sticker),
            expires_at_ms: None,
        });
    }
    if let Some(file) = &m.attachment {
        media.push(MediaItem {
            sentinel: file.media.clone(),
            name: Some(file.name.clone()),
            size: Some(file.bytes),
            width: None,
            height: None,
            image: false,
            upload_pending: false,
            sticker: false,
            expires_at_ms: file.expires_ms,
        });
    }
    MessageRow {
        id: m.id.to_string(),
        channel_id: m.channel_id.to_string(),
        kind: if m.event_notice.is_some() {
            RowKind::EventNotice
        } else if m.poll.is_some() {
            RowKind::Poll
        } else if invite {
            RowKind::VoiceInvite
        } else {
            RowKind::Message
        },
        author_pubkey: m.author.pubkey.clone(),
        author_name: s.display_name_or(&m.author.pubkey, &m.author.username),
        author_color: crate::chat_view::name_color(s, guild_id, &m.author.pubkey),
        created_at_ms: m.created_at.timestamp_millis(),
        edited_at_ms: m.edited_at.map(|at| at.timestamp_millis()),
        text: m.content.clone(),
        content,
        roots,
        markdown,
        jumbo,
        spaced_mentions: crate::chat_view::spaced_mentions(s, &shown, m.channel_id),
        mentions_me: s
            .self_user
            .as_ref()
            .is_some_and(|u| crate::protocol::mentions_name(&m.content, &u.username)),
        bot: guild_id.is_some_and(|g| {
            s.members
                .iter()
                .any(|x| x.guild_id == g && x.user.pubkey == m.author.pubkey && x.bot)
        }),
        rank: guild_id
            .and_then(|g| crate::chat_view::rank_of(s, g, &m.author.pubkey))
            .map(|tier| Rank {
                name: tier.name,
                emoji: tier.emoji,
            }),
        reply_excerpt: crate::chat_view::reply_excerpt(&shown, m.image.is_some()),
        reply: crate::chat_view::shown_quote(m).map(|q| ReplyPreview {
            message_id: q.message_id.to_string(),
            author_pubkey: q.author_pubkey.clone(),
            author_name: s.display_name_or(&q.author_pubkey, &q.author_username),
            author_color: crate::chat_view::name_color(s, guild_id, &q.author_pubkey),
            excerpt: q.excerpt.clone(),
        }),
        reactions: m
            .reactions
            .iter()
            .map(|r| Reaction {
                emoji: r.emoji.clone(),
                count: r.users.len() as u32,
                mine: me.is_some_and(|pk| r.users.iter().any(|u| u == pk)),
                others: r
                    .users
                    .iter()
                    .filter(|u| Some(u.as_str()) != me)
                    .take(REACTORS_NAMED)
                    .map(|u| s.display_name(u))
                    .collect(),
            })
            .collect(),
        media,
        expires_at_ms: crate::features::voice_invite_link::message_expiry(m)
            .map(|at| at.saturating_mul(1000)),
        edited: m.edited_at.is_some(),
        pinned: m.pinned,
        delivery: s.dm_delivery.get(&m.id).map(|d| match d {
            crate::nostr::delivery::Delivery::Pending => Delivery::Pending,
            crate::nostr::delivery::Delivery::Accepted => Delivery::Accepted,
            crate::nostr::delivery::Delivery::Failed => Delivery::Failed,
        }),
        edit_pending: s.pending_edits.contains(&m.id),
        mine: powers.mine,
        can_edit: powers.can_edit,
        can_delete: powers.can_delete,
        can_pin: powers.can_pin,
    }
}

pub(crate) fn chat_window(
    s: &AppState,
    settings: &crate::settings::ClientSettings,
    channel_id: Id,
    me: Option<&str>,
) -> ChatWindow {
    let dm = s.dm_of(channel_id);
    let channel = s.channels.iter().find(|c| c.id == channel_id);
    let held = s
        .messages
        .get(&channel_id)
        .map(Vec::as_slice)
        .unwrap_or_default();
    let customs = crate::chat_view::guild_of(s, channel_id)
        .map(|g| s.emojis_of(g))
        .unwrap_or_default();
    let mark = s
        .unread_from
        .filter(|(id, _)| *id == channel_id)
        .map(|(_, mark)| mark);
    ChatWindow {
        channel_id: channel_id.to_string(),
        channel_name: match (dm, channel) {
            (Some(dm), _) => s.display_name(&dm.other_pubkey),
            (None, Some(c)) => c.name.clone(),
            (None, None) => String::new(),
        },
        topic: channel.and_then(|c| c.topic.clone()),
        is_dm: dm.is_some(),
        unread: s.channel_unread.contains(&channel_id),
        loading: crate::chat_view::history_loading(s, channel_id, dm.is_some(), false),
        has_older: if dm.is_some() {
            !s.dm_older.exhausted
        } else {
            crate::chat_view::has_older_page(false, held.len())
        },
        can_send: dm.is_some()
            || (crate::chat_view::server_takes_messages(s)
                && !crate::chat_view::composer_locked(s, channel_id)),
        typing: s.typers_in(channel_id),
        unread_from: crate::chat_view::first_unread(held, mark, me).map(|id| id.to_string()),
        rows: held.iter().map(|m| message_row(s, m)).collect(),
        quick_reactions: crate::chat_view::quick_reactions(&settings.recent_emoji, customs, |_| {
            String::new()
        })
        .into_iter()
        .map(|(emoji, _)| emoji)
        .collect(),
        custom_emoji: customs
            .iter()
            .map(|e| CustomEmoji {
                shortcode: e.shortcode.clone(),
                media: e.image.clone(),
            })
            .collect(),
        gifs: crate::giphy::available(),
        stickers: dm.is_none() && s.server_chat_tools,
    }
}

pub(crate) fn unicode_emoji() -> Vec<UnicodeEmoji> {
    crate::emoji::EMOJIS
        .iter()
        .map(|(glyph, name)| UnicodeEmoji {
            glyph: (*glyph).to_string(),
            name: (*name).to_string(),
        })
        .collect()
}

/// The guild's members, or a DM's two people; the composer ranks them.
pub(crate) fn mention_candidates(s: &AppState, channel_id: Id) -> Vec<MentionCandidate> {
    let candidate = |pubkey: &str, username: &str| MentionCandidate {
        pubkey: pubkey.to_string(),
        username: username.to_string(),
        display_name: s.display_name_or(pubkey, username),
    };
    if let Some(dm) = s.dm_of(channel_id) {
        let other = s.display_name(&dm.other_pubkey);
        return s
            .self_user
            .iter()
            .map(|u| candidate(&u.pubkey, &u.username))
            .chain(std::iter::once(candidate(&dm.other_pubkey, &other)))
            .collect();
    }
    let Some(guild_id) = crate::chat_view::guild_of(s, channel_id) else {
        return Vec::new();
    };
    s.members
        .iter()
        .filter(|m| m.guild_id == guild_id)
        .map(|m| candidate(&m.user.pubkey, &m.user.username))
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
    }
}

/// Who is in a voice channel. Only a channel the server let us see is held, and
/// only its viewers are sent who is in it (trap 30), so an unknown one is empty.
pub(crate) fn voice_occupants(s: &AppState, channel_id: Id) -> Vec<VoiceOccupant> {
    let Some(channel) = s.channels.iter().find(|c| c.id == channel_id) else {
        return Vec::new();
    };
    let me = s.self_user.as_ref().map(|u| u.pubkey.as_str());
    let same_channel = s.connected_voice_channel() == Some(channel_id);
    let sharers = s.screen_shares.get(&channel_id);
    s.voice_states
        .iter()
        .filter(|v| v.channel_id == Some(channel_id))
        .map(|v| VoiceOccupant {
            pubkey: v.user_pubkey.clone(),
            name: s.display_name(&v.user_pubkey),
            is_self: me == Some(v.user_pubkey.as_str()),
            speaking: v.speaking,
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
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::protocol::Message;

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
            let row = message_row(&s, &m);
            assert_eq!(row.content[0].kind, first, "markdown {markdown}");
        }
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
        let row = message_row(&s, &m);
        assert_eq!(row.author_name, "me-on-server");
        assert!(row.mine && row.can_edit && row.can_delete && !row.can_pin);
        assert_eq!(row.reactions[0].count, 2);
        assert!(row.reactions[0].mine);
        assert_eq!(row.kind, RowKind::Message);

        let theirs = Message {
            channel_id: channel,
            ..message(&"ef".repeat(32), "yo")
        };
        let row = message_row(&s, &theirs);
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
        let window = chat_window(&s, &Default::default(), channel, Some(&me));
        assert_eq!(window.channel_name, "general");
        assert_eq!(window.topic.as_deref(), Some("hello"));
        assert_eq!(window.unread_from, Some(newer.id.to_string()));
        assert_eq!(window.rows.len(), 2);
        assert!(!window.can_send, "not Ready yet");
        assert!(!window.has_older);
    }

    fn member(s: &mut AppState, channel: Id, pubkey: &str, username: &str, bot: bool) {
        let guild = crate::chat_view::guild_of(s, channel).unwrap();
        s.members.push(
            serde_json::from_value(serde_json::json!({
                "user": {"pubkey": pubkey, "username": username},
                "guild_id": guild, "online": true, "bot": bot,
            }))
            .unwrap(),
        );
    }

    #[test]
    fn a_row_carries_what_the_chat_page_draws_besides_its_markup() {
        let (me, bot) = ("cd".repeat(32), "ef".repeat(32));
        let (mut s, channel) = with_channel(false);
        s.self_user =
            serde_json::from_value(serde_json::json!({"pubkey": me, "username": "Ana Maria"}))
                .unwrap();
        member(&mut s, channel, &me, "Ana Maria", false);
        member(&mut s, channel, &bot, "helper", true);
        let mut m = Message {
            channel_id: channel,
            ..message(&bot, "hey   @Ana Maria\n\nhow are you")
        };
        m.reactions = vec![crate::protocol::Reaction {
            emoji: "👍".into(),
            users: vec![me.clone(), bot.clone()],
        }];
        s.pending_edits.insert(m.id);
        let row = message_row(&s, &m);
        assert_eq!(row.text, m.content);
        assert_eq!(row.reply_excerpt, "hey @Ana Maria how are you");
        assert!(row.mentions_me && row.bot && row.edit_pending);
        assert_eq!(row.spaced_mentions, ["Ana Maria"]);
        assert_eq!(row.reactions[0].others, ["helper"]);
        assert_eq!(
            (row.delivery, row.edited_at_ms, row.rank),
            (None, None, None)
        );
        assert!(!row.jumbo && !row.markdown);
        assert!(
            message_row(
                &s,
                &Message {
                    channel_id: channel,
                    ..message(&me, "🔥")
                }
            )
            .jumbo
        );
    }

    #[test]
    fn a_window_offers_the_default_reactions_and_the_guild_as_mention_candidates() {
        let (me, other) = ("cd".repeat(32), "ef".repeat(32));
        let (mut s, channel) = with_channel(false);
        member(&mut s, channel, &me, "ana", false);
        member(&mut s, channel, &other, "bruno", false);
        let settings = crate::settings::ClientSettings {
            recent_emoji: vec!["🚀".into()],
            ..Default::default()
        };
        let window = chat_window(&s, &settings, channel, Some(&me));
        assert_eq!(
            window.quick_reactions,
            [
                "🚀",
                crate::chat_view::QUICK_REACTIONS[0],
                crate::chat_view::QUICK_REACTIONS[1],
                crate::chat_view::QUICK_REACTIONS[2]
            ]
        );
        assert!(!window.is_dm && !window.unread && window.custom_emoji.is_empty());
        let names: Vec<_> = mention_candidates(&s, channel)
            .into_iter()
            .map(|c| c.username)
            .collect();
        assert_eq!(names, ["ana", "bruno"]);
        assert!(mention_candidates(&s, Id::new_v4()).is_empty());
        let emoji = unicode_emoji();
        assert!(
            emoji
                .iter()
                .any(|e| e.glyph == "👍" && e.name == "thumbsup")
        );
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
        assert!(voice_occupants(&s, Id::new_v4()).is_empty(), "trap 30");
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
        let list = voice_occupants(&s, channel);
        assert_eq!(list.len(), 2);
        let peer = list.iter().find(|o| o.pubkey == "peer").unwrap();
        assert_eq!(peer.name, "Pat");
        assert!(!peer.is_self && peer.streaming && peer.mobile && peer.camera);
        assert!(peer.muted && peer.speaking && !peer.deafened);
        assert_eq!((peer.volume, peer.health), (150, None));
        assert!(
            list.iter()
                .any(|o| o.pubkey == "me" && o.is_self && !o.streaming)
        );

        s.voice.force(crate::state::CallState::Connected(channel));
        let list = voice_occupants(&s, channel);
        let peer = list.iter().find(|o| o.pubkey == "peer").unwrap();
        assert_eq!(peer.health, Some(Health::Good));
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
}
