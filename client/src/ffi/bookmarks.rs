//! Saved messages (`features/bookmarks.rs` `BookmarksDialog`): personal copies on this
//! device, grouped by conversation; saving one is `toggle_bookmark`.

use super::*;
use crate::bookmarks::{Conversation, SavedMessage};

const NOT_SAVED: &str = "That message is not saved.";

#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct SavedRow {
    pub id: String,
    pub author_pubkey: String,
    /// Resolved at read (trap 8).
    pub author_name: String,
    pub content: String,
    pub created_at_millis: i64,
    /// A `media:` sentinel or a data URL; `Core::media` resolves either on its server.
    pub image: Option<String>,
    pub attachment_name: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct SavedGroup {
    /// What `remove_bookmark` takes.
    pub key: String,
    /// `@name` for a DM, `guild · #channel` for a channel.
    pub label: String,
    pub count: u32,
    /// Where to open it: the DM's channel, or the channel when it is on this server.
    pub jump_channel_id: Option<String>,
    /// The server a channel's copy was saved on; `None` for a DM.
    pub origin: Option<String>,
    pub messages: Vec<SavedRow>,
}

#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct SavedMessages {
    pub loaded: bool,
    pub busy: bool,
    /// "Could not access your saved messages": `reload_bookmarks` retries.
    pub error: bool,
    pub groups: Vec<SavedGroup>,
}

#[uniffi::export]
impl Core {
    pub async fn bookmarks(&self) -> Answer<SavedMessages> {
        self.run(|inner| async move {
            let account = inner.account()?;
            let saved = account.bookmarks().state;
            let state = account.state();
            let saved = saved.read();
            Ok(saved_messages(&saved, &state.read()))
        })
        .await
    }

    pub async fn remove_bookmark(&self, key: String, message_id: String) -> Answer<()> {
        let message = id(&message_id)?;
        self.run(move |inner| async move {
            let account = inner.account()?;
            let bookmarks = account.bookmarks();
            let conversation = bookmarks
                .state
                .read()
                .messages
                .iter()
                .find(|m| key_of(&m.conversation) == key && m.id == message)
                .map(|m| m.conversation.clone())
                .ok_or(NOT_SAVED)?;
            bookmarks.remove(conversation, message);
            Ok(())
        })
        .await
    }

    pub async fn reload_bookmarks(&self) -> Answer<()> {
        self.run(|inner| async move {
            inner.account()?.bookmarks().reload();
            Ok(())
        })
        .await
    }
}

pub(crate) fn key_of(conversation: &Conversation) -> String {
    match conversation {
        Conversation::Dm { peer } => format!("dm:{peer}"),
        Conversation::Channel {
            origin,
            guild,
            channel,
        } => format!("channel:{origin}|{guild}|{channel}"),
    }
}

fn row(s: &AppState, m: &SavedMessage) -> SavedRow {
    SavedRow {
        id: m.id.to_string(),
        author_pubkey: m.author.clone(),
        author_name: s.display_name(&m.author),
        content: m.content.clone(),
        created_at_millis: m.created_at.timestamp_millis(),
        image: m.image.as_deref().map(project::sentinel),
        attachment_name: m.attachment.as_ref().map(|a| a.name.clone()),
    }
}

pub(crate) fn saved_messages(saved: &crate::bookmarks::State, s: &AppState) -> SavedMessages {
    SavedMessages {
        loaded: saved.loaded,
        busy: saved.busy,
        error: saved.error,
        groups: crate::bookmarks::groups(saved, s)
            .into_iter()
            .map(|g| {
                let (jump, origin) = match &g.conversation {
                    Conversation::Dm { peer } => (
                        s.dms
                            .iter()
                            .find(|d| &d.other_pubkey == peer)
                            .map(|d| d.channel_id),
                        None,
                    ),
                    Conversation::Channel {
                        origin, channel, ..
                    } => (
                        (s.server_origin.as_deref() == Some(origin.as_str())).then_some(*channel),
                        Some(origin.clone()),
                    ),
                };
                SavedGroup {
                    key: key_of(&g.conversation),
                    label: g.label,
                    count: g.count as u32,
                    jump_channel_id: jump.map(|c| c.to_string()),
                    origin,
                    messages: saved
                        .messages
                        .iter()
                        .filter(|m| m.conversation == g.conversation)
                        .map(|m| row(s, m))
                        .collect(),
                }
            })
            .collect(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn saved_messages_group_by_conversation_and_jump_only_on_this_server() {
        let mut s = AppState::empty();
        s.server_origin = Some("quic://here".into());
        let (guild, channel) = (Id::new_v4(), Id::new_v4());
        let saved = |conversation: Conversation, content: &str| SavedMessage {
            conversation,
            channel_name: "general".into(),
            guild_name: "Den".into(),
            id: Id::new_v4(),
            author: "ab".into(),
            content: content.into(),
            created_at: chrono::Utc::now(),
            image: None,
            attachment: None,
        };
        let here = Conversation::Channel {
            origin: "quic://here".into(),
            guild,
            channel,
        };
        let there = Conversation::Channel {
            origin: "quic://there".into(),
            guild,
            channel,
        };
        let state = crate::bookmarks::State {
            messages: vec![
                saved(here.clone(), "one"),
                saved(there, "far"),
                saved(here, "two"),
            ],
            loaded: true,
            ..Default::default()
        };
        let read = saved_messages(&state, &s);
        assert_eq!(read.groups.len(), 2);
        assert_eq!(read.groups[0].count, 2);
        assert_eq!(read.groups[0].label, "Den · #general");
        assert_eq!(
            read.groups[0].jump_channel_id.as_deref(),
            Some(channel.to_string().as_str())
        );
        assert!(read.groups[1].jump_channel_id.is_none());
        assert!(read.groups[0].key.starts_with("channel:quic://here|"));
    }
}
