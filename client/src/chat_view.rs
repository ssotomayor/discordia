//! What the chat decides about a conversation and its rows, apart from drawing them.

use crate::protocol::{ClientMessage, Id, Message, Permission, ReplyRef};
use crate::state::{AppState, ConnectionStatus};

pub(crate) const PAGE_SIZE: usize = 50;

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

/// A DM's history is the relays', never the gateway's (trap 7).
pub(crate) fn history_loading(s: &AppState, channel_id: Id, is_dm: bool, stalled: bool) -> bool {
    !is_dm
        && s.messages.get(&channel_id).is_none_or(Vec::is_empty)
        && !s.history_loaded.contains(&channel_id)
        && !stalled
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

/// A typing mark is sent at most every two seconds.
pub(crate) fn typing_due(last: Option<std::time::Instant>, now: std::time::Instant) -> bool {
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
