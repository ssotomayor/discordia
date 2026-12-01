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
    pub excerpt: String,
}

#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct Reaction {
    pub emoji: String,
    pub count: u32,
    pub mine: bool,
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
    pub content: Vec<FlatNode>,
    pub roots: u32,
    pub reply: Option<ReplyPreview>,
    pub reactions: Vec<Reaction>,
    pub media: Vec<MediaItem>,
    pub edited: bool,
    pub pinned: bool,
    pub pending: bool,
    pub failed: bool,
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
    pub loading: bool,
    pub has_older: bool,
    pub can_send: bool,
    pub typing: Vec<String>,
    pub unread_from: Option<String>,
    pub rows: Vec<MessageRow>,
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
    let delivery = s.dm_delivery.get(&m.id).copied();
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
        content,
        roots,
        reply: crate::chat_view::shown_quote(m).map(|q| ReplyPreview {
            message_id: q.message_id.to_string(),
            author_pubkey: q.author_pubkey.clone(),
            author_name: s.display_name_or(&q.author_pubkey, &q.author_username),
            excerpt: q.excerpt.clone(),
        }),
        reactions: m
            .reactions
            .iter()
            .map(|r| Reaction {
                emoji: r.emoji.clone(),
                count: r.users.len() as u32,
                mine: me.is_some_and(|pk| r.users.iter().any(|u| u == pk)),
            })
            .collect(),
        media,
        edited: m.edited_at.is_some(),
        pinned: m.pinned,
        pending: delivery == Some(crate::nostr::delivery::Delivery::Pending)
            || s.pending_edits.contains(&m.id)
            || m.image_metadata.as_ref().is_some_and(|x| x.upload_pending),
        failed: delivery == Some(crate::nostr::delivery::Delivery::Failed),
        mine: powers.mine,
        can_edit: powers.can_edit,
        can_delete: powers.can_delete,
        can_pin: powers.can_pin,
    }
}

pub(crate) fn chat_window(s: &AppState, channel_id: Id, me: Option<&str>) -> ChatWindow {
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
    ChatWindow {
        channel_id: channel_id.to_string(),
        channel_name: match (dm, channel) {
            (Some(dm), _) => s.display_name(&dm.other_pubkey),
            (None, Some(c)) => c.name.clone(),
            (None, None) => String::new(),
        },
        topic: channel.and_then(|c| c.topic.clone()),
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
    }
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
        let window = chat_window(&s, channel, Some(&me));
        assert_eq!(window.channel_name, "general");
        assert_eq!(window.topic.as_deref(), Some("hello"));
        assert_eq!(window.unread_from, Some(newer.id.to_string()));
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
}
