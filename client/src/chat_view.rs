//! What the chat decides about a conversation and its rows, apart from drawing them.

use crate::protocol::{ClientMessage, Id, Message, Permission, ReplyRef};
use crate::state::{AppState, ConnectionStatus};

pub(crate) const PAGE_SIZE: usize = 50;
// A WebView page keeps every image and message component alive while any row is near the viewport.
pub(crate) const RENDER_PAGE_SIZE: usize = if cfg!(feature = "ui") { 10 } else { PAGE_SIZE };

/// What a guild send is refused with while the gateway is away.
pub(crate) const RECONNECTING: &str = "The server is reconnecting. Your draft has been kept.";

pub(crate) fn shown_quote(message: &Message) -> Option<&ReplyRef> {
    message
        .reply_to
        .as_ref()
        .filter(|q| !crate::nostr::replies::waiting(q))
}

pub(crate) fn guild_of(s: &AppState, channel_id: Id) -> Option<Id> {
    s.channels
        .iter()
        .find(|c| c.id == channel_id)
        .map(|c| c.guild_id)
}

/// The rank an author has reached here. Their name wears its colour and its
/// emoji follows the name; the key's own colour is for everyone unranked.
pub(crate) fn rank_of(
    s: &AppState,
    guild_id: Id,
    pubkey: &str,
) -> Option<crate::protocol::LevelTier> {
    let rules = s.leveling_of(guild_id);
    let member = s
        .members
        .iter()
        .find(|m| m.guild_id == guild_id && m.user.pubkey == pubkey)?;
    rules
        .enabled
        .then(|| rules.tier_at(member.xp).cloned())
        .flatten()
}

pub(crate) fn name_color(s: &AppState, guild_id: Option<Id>, pubkey: &str) -> String {
    guild_id
        .and_then(|gid| rank_of(s, gid, pubkey))
        .and_then(|r| r.color)
        .unwrap_or_else(|| crate::identity::signature_accent(pubkey))
}

/// What the person may do to a row; the server checks each again (trap 5).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct RowPowers {
    pub mine: bool,
    pub can_edit: bool,
    pub can_delete: bool,
    pub can_pin: bool,
}

pub(crate) fn row_powers(s: &AppState, message: &Message, guild_id: Option<Id>) -> RowPowers {
    let manages = guild_id.is_some_and(|gid| s.can(gid, Permission::ManageMessages));
    let mine =
        s.self_user.as_ref().map(|u| u.pubkey.as_str()) == Some(message.author.pubkey.as_str());
    RowPowers {
        mine,
        can_edit: mine && message.poll.is_none() && !s.dm_images.contains_key(&message.id),
        can_delete: mine || manages,
        can_pin: s.server_chat_tools && manages,
    }
}

pub(crate) fn composer_locked(s: &AppState, channel_id: Id) -> bool {
    s.channels
        .iter()
        .find(|c| c.id == channel_id)
        .filter(|c| c.read_only)
        .map(|c| {
            !(s.can(c.guild_id, Permission::ManageMessages)
                || s.can(c.guild_id, Permission::ManageChannels))
        })
        .unwrap_or(false)
}

/// The first message after the read mark that someone else wrote.
pub(crate) fn first_unread(
    messages: &[Message],
    mark: Option<i64>,
    me: Option<&str>,
) -> Option<Id> {
    let mark = mark?;
    messages
        .iter()
        .find(|m| m.created_at.timestamp_millis() > mark && Some(m.author.pubkey.as_str()) != me)
        .map(|m| m.id)
}

/// A DM's history is the relays', never the gateway's (trap 7): it loads while they replay.
pub(crate) fn history_loading(s: &AppState, channel_id: Id, is_dm: bool, stalled: bool) -> bool {
    s.messages.get(&channel_id).is_none_or(Vec::is_empty)
        && !stalled
        && if is_dm {
            s.dm_syncing
        } else {
            !s.history_loaded.contains(&channel_id)
        }
}

pub(crate) fn has_older_page(is_dm: bool, held: usize) -> bool {
    !is_dm && held >= PAGE_SIZE
}

pub(crate) fn older_page(channel_id: Id, oldest: &Message) -> ClientMessage {
    ClientMessage::FetchMessages {
        channel_id,
        limit: PAGE_SIZE as u32,
        before_ms: Some(oldest.created_at.timestamp_millis()),
    }
}

pub(crate) fn server_takes_messages(s: &AppState) -> bool {
    s.status == ConnectionStatus::Ready
}

pub(crate) fn text_message(channel_id: Id, content: String, reply_to: Option<Id>) -> ClientMessage {
    ClientMessage::SendMessage {
        image_name: None,
        channel_id,
        content,
        image: None,
        image_preview: None,
        reply_to,
    }
}

/// A typing mark is sent at most every two seconds, and never for a DM (trap 7).
pub(crate) fn typing_due(
    s: &AppState,
    channel_id: Id,
    last: Option<std::time::Instant>,
    now: std::time::Instant,
) -> bool {
    if s.dm_of(channel_id).is_some() {
        return false;
    }
    match last {
        Some(t) => now.duration_since(t).as_secs() >= 2,
        None => true,
    }
}

/// What a finished edit does: `None` when there is nothing to send.
pub(crate) fn edited_text(original: &str, draft: &str, has_media: bool) -> Option<String> {
    let text = draft.trim().to_string();
    if text == original.trim() || (text.is_empty() && !has_media) {
        return None;
    }
    Some(text)
}

pub(crate) fn edit_in_guild(
    state: &mut AppState,
    channel_id: Id,
    message_id: Id,
    text: String,
) -> ClientMessage {
    state.edit_locally(channel_id, message_id, text.clone());
    ClientMessage::EditMessage {
        channel_id,
        message_id,
        content: text,
    }
}

/// Names a mention in `content` could spell with a space, which only knowing
/// the people here can tell apart from a mention followed by a word.
pub(crate) fn spaced_mentions(s: &AppState, content: &str, channel_id: Id) -> Vec<String> {
    let lower = content.to_lowercase();
    if !lower.contains('@') {
        return Vec::new();
    }
    let mut names: Vec<String> = match s.channels.iter().find(|c| c.id == channel_id) {
        Some(ch) => s
            .members
            .iter()
            .filter(|m| m.guild_id == ch.guild_id)
            .map(|m| m.user.username.clone())
            .collect(),
        None => s
            .members
            .iter()
            .map(|m| m.user.username.clone())
            .chain(
                s.dm_of(channel_id)
                    .map(|dm| s.display_name(&dm.other_pubkey)),
            )
            .collect(),
    };
    names.extend(s.self_user.as_ref().map(|u| u.username.clone()));
    names.retain(|n| {
        n.contains(char::is_whitespace) && lower.contains(&format!("@{}", n.to_lowercase()))
    });
    names.sort();
    names.dedup();
    names
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum DeliveryMark {
    None,
    Clock,
    Check,
    Failed,
}

/// What an outgoing DM shows of its delivery: the mark at the row's end, and whether its
/// text is dimmed. A phone dims in place of the clock and the check; a failure always shows.
pub(crate) fn delivery_look(
    delivery: Option<crate::nostr::delivery::Delivery>,
    phone: bool,
) -> (DeliveryMark, bool) {
    use crate::nostr::delivery::Delivery;
    match (delivery, phone) {
        (None, _) | (Some(Delivery::Accepted), true) => (DeliveryMark::None, false),
        (Some(Delivery::Pending), true) => (DeliveryMark::None, true),
        (Some(Delivery::Pending), false) => (DeliveryMark::Clock, false),
        (Some(Delivery::Accepted), false) => (DeliveryMark::Check, false),
        (Some(Delivery::Failed), _) => (DeliveryMark::Failed, false),
    }
}

/// The words a reply to this row quotes: one line, cut at the server's length.
pub(crate) fn reply_excerpt(display_content: &str, has_image: bool) -> String {
    let flat = display_content
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ");
    if flat.is_empty() && has_image {
        "[image]".to_string()
    } else if flat.chars().count() > crate::protocol::REPLY_EXCERPT_CHARS {
        let cut: String = flat
            .chars()
            .take(crate::protocol::REPLY_EXCERPT_CHARS)
            .collect();
        format!("{cut}…")
    } else {
        flat
    }
}

/// Whether I reacted, and up to twelve others' names, resolved now (trap 8).
pub(crate) fn reactor_names(
    s: &AppState,
    users: &[String],
    me: Option<&str>,
) -> (bool, Vec<String>) {
    const SHOWN: usize = 12;
    let you = me.is_some_and(|me| users.iter().any(|u| u == me));
    let others = users.iter().filter(|u| Some(u.as_str()) != me);
    let names = others
        .take(SHOWN.saturating_sub(usize::from(you)))
        .map(|u| s.display_name(u))
        .collect();
    (you, names)
}

/// Only emoji, few enough to draw large: a custom one counts when this
/// conversation can draw it.
pub(crate) fn jumbo(s: &AppState, content: &str, channel_id: Id, message_id: Id) -> bool {
    let guild_id = guild_of(s, channel_id);
    let extra = s.dm_emoji.get(&message_id);
    crate::emoji::jumbo(content, |code| {
        guild_id.is_some_and(|g| s.emoji_image(g, code).is_some())
            || extra.is_some_and(|extra| extra.iter().any(|(c, url)| c == code && !url.is_empty()))
    })
}

pub(crate) fn mentions_me(s: &AppState, message: &crate::protocol::Message) -> bool {
    s.self_user.as_ref().is_some_and(|u| {
        crate::protocol::mentions_name(&message.content, &u.username)
            || (s.dm_of(message.channel_id).is_none() && message.mentions_everyone())
    })
}

/// What a chat draws of a picture: its inline preview, else the server's bounded
/// one (`preview-v2`) when it keeps them, else the blob.
pub(crate) fn chat_picture(
    s: &AppState,
    address: &str,
    inline_preview: Option<&str>,
) -> Option<std::sync::Arc<String>> {
    if let Some(preview) = inline_preview.filter(|p| !p.is_empty()) {
        let Some(name) = preview.strip_prefix("media:") else {
            return s.media_src_shared(preview);
        };
        // A miss queues a fetch. Only an empty reply confirms the thumbnail is gone.
        let data = s.emoji_images.get_shared(name)?;
        if !data.is_empty() {
            return Some(data);
        }
    }
    if s.server_image_previews
        && let Some(name) = address.strip_prefix("media:")
    {
        let data = s.emoji_images.get_shared(&format!("preview-v2:{name}"))?;
        if !data.is_empty() {
            return Some(data);
        }
    }
    s.media_src_shared(address)
}

/// A jump to a message not yet held fetches this many older at a time.
pub(crate) const JUMP_PAGE: u32 = 200;

/// What a jump to a message (`AppState::message_jump`) does next.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum JumpStep {
    /// Another channel is open, or history cannot reach it: the jump is dropped.
    Drop,
    /// Held: its page comes into view and the row is marked.
    Found { page: Id, target: Id },
    /// Contiguous pages back from the oldest held, so no gap opens above it.
    Fetch { before_ms: i64 },
    /// Nothing held yet.
    Wait,
}

pub(crate) fn jump_step(s: &AppState, selected: Option<Id>, jump: (Id, Id, i64)) -> JumpStep {
    let (channel_id, target, at) = jump;
    let held = s
        .messages
        .get(&channel_id)
        .map(Vec::as_slice)
        .unwrap_or_default();
    let found = held.iter().position(|m| m.id == target);
    let oldest = held.first().map(|m| m.created_at.timestamp_millis());
    let page = found.map(|i| held[i - i % RENDER_PAGE_SIZE].id);
    let is_dm = s.dm_of(channel_id).is_some();
    // A DM's history is the relays', never the gateway's (trap 7).
    if selected != Some(channel_id) || (page.is_none() && (is_dm || oldest.is_some_and(|o| o < at)))
    {
        return JumpStep::Drop;
    }
    if let Some(page) = page {
        return JumpStep::Found { page, target };
    }
    match oldest {
        Some(before_ms) => JumpStep::Fetch { before_ms },
        None => JumpStep::Wait,
    }
}

pub(crate) fn jump_fetch(channel_id: Id, before_ms: i64) -> ClientMessage {
    ClientMessage::FetchMessages {
        channel_id,
        limit: JUMP_PAGE,
        before_ms: Some(before_ms),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn missing_thumbnail_falls_back_only_after_a_negative_reply() {
        let mut s = AppState::empty();
        s.server_image_previews = true;
        let picture = |s: &AppState| chat_picture(s, "media:full.png", Some("media:small.png"));
        assert!(picture(&s).is_none());
        assert_eq!(s.emoji_images.take_work().1, ["small.png"]);
        s.emoji_images.insert("small.png".into(), String::new());
        assert!(picture(&s).is_none());
        assert_eq!(s.emoji_images.take_work().1, ["preview-v2:full.png"]);
        s.emoji_images
            .insert("preview-v2:full.png".into(), "preview".into());
        assert_eq!(picture(&s).unwrap().as_str(), "preview");
        s.server_image_previews = false;
        s.emoji_images.insert("full.png".into(), "original".into());
        assert_eq!(picture(&s).unwrap().as_str(), "original");
    }

    #[test]
    fn a_dm_never_tells_the_gateway_it_is_typed_in() {
        let mut s = AppState::empty();
        let guild_channel = Id::new_v4();
        let dm = crate::nostr::service::conversation_id(&"ab".repeat(32));
        s.dms.push(crate::state::DmInfo {
            channel_id: dm,
            other_pubkey: "ab".repeat(32),
        });
        let now = std::time::Instant::now();
        assert!(typing_due(&s, guild_channel, None, now));
        assert!(!typing_due(&s, dm, None, now));
        let recent = now - std::time::Duration::from_secs(1);
        assert!(!typing_due(&s, guild_channel, Some(recent), now));
        let earlier = now - std::time::Duration::from_secs(2);
        assert!(typing_due(&s, guild_channel, Some(earlier), now));
    }

    #[test]
    fn a_phone_dims_what_a_wider_screen_marks_and_a_failure_always_shows() {
        use crate::nostr::delivery::Delivery;
        for (delivery, phone, expected) in [
            (None, false, (DeliveryMark::None, false)),
            (None, true, (DeliveryMark::None, false)),
            (Some(Delivery::Pending), false, (DeliveryMark::Clock, false)),
            (Some(Delivery::Pending), true, (DeliveryMark::None, true)),
            (
                Some(Delivery::Accepted),
                false,
                (DeliveryMark::Check, false),
            ),
            (Some(Delivery::Accepted), true, (DeliveryMark::None, false)),
            (Some(Delivery::Failed), false, (DeliveryMark::Failed, false)),
            (Some(Delivery::Failed), true, (DeliveryMark::Failed, false)),
        ] {
            assert_eq!(
                delivery_look(delivery, phone),
                expected,
                "{delivery:?} phone={phone}"
            );
        }
    }
}
