//! The chat tools (`chat_tools.rs` `ChatTools`): message search, the pinned list and
//! a guild's file limits.

use super::*;
use crate::message_search::{Form, PAGE, PATIENCE, STALLED};
use crate::protocol::Permission;

/// The search form; dates are `YYYY-MM-DD` (UTC) or empty, `author` a pubkey or empty.
#[derive(Debug, Clone, Default, PartialEq, Eq, uniffi::Record)]
pub struct SearchQuery {
    pub text: String,
    pub author: String,
    pub after: String,
    pub before: String,
    pub has_attachment: bool,
    pub pinned_only: bool,
}

#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct SearchResults {
    /// Newest first, as the server answers.
    pub rows: Vec<MessageRow>,
    /// The offset this page starts at: `Newer` asks `offset - 100`, `Older` `offset + 100`.
    pub offset: u32,
    pub has_newer: bool,
    pub has_older: bool,
}

/// A guild's file limits in KB and days, with this server's ceilings.
#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Record)]
pub struct FileLimits {
    pub files_kb: u64,
    pub avatars_kb: u64,
    pub stickers_kb: u64,
    pub days: u32,
    pub max_files_kb: u64,
    pub max_avatars_kb: u64,
    pub max_stickers_kb: u64,
    pub max_days: u32,
    /// Manage Guild: the form is shown.
    pub can_edit: bool,
}

#[uniffi::export]
impl Core {
    /// As the chat header mounting its tools: asks for the guild's file policy.
    pub async fn open_chat_tools(&self, channel_id: String) -> Answer<()> {
        let channel = id(&channel_id)?;
        self.run(move |inner| async move {
            let guild = crate::chat_view::guild_of(&inner.state()?.peek(), channel);
            if let Some(guild_id) = guild {
                inner
                    .gateway()?
                    .send(ClientMessage::FetchGuildFilePolicy { guild_id });
            }
            Ok(())
        })
        .await
    }

    /// One page of a channel's matches; answers once the server does, or fails after 30 s.
    pub async fn search_messages(
        &self,
        channel_id: String,
        query: SearchQuery,
        offset: u32,
    ) -> Answer<SearchResults> {
        self.search(channel_id, query, offset, false).await
    }

    /// The pinned list: the same search, pinned messages only.
    pub async fn pinned_messages(&self, channel_id: String, offset: u32) -> Answer<SearchResults> {
        self.search(channel_id, SearchQuery::default(), offset, true)
            .await
    }

    pub async fn file_limits(&self, guild_id: String) -> Answer<FileLimits> {
        let guild = id(&guild_id)?;
        self.read(file_limits(&AppState::empty(), guild), move |s, _| {
            file_limits(s, guild)
        })
        .await
    }

    pub async fn set_file_limits(
        &self,
        guild_id: String,
        files_kb: u64,
        avatars_kb: u64,
        stickers_kb: u64,
        days: u32,
    ) -> Answer<()> {
        let guild_id = id(&guild_id)?;
        self.run(move |inner| async move {
            let limits = inner.state()?.peek().server_info.limits.clone();
            let policy = crate::message_search::file_policy(
                Some(files_kb),
                Some(avatars_kb),
                Some(stickers_kb),
                Some(days),
                &limits,
            )?;
            inner
                .gateway()?
                .send(ClientMessage::SetGuildFilePolicy { guild_id, policy });
            Ok(())
        })
        .await
    }
}

impl Core {
    async fn search(
        &self,
        channel_id: String,
        query: SearchQuery,
        offset: u32,
        only_pins: bool,
    ) -> Answer<SearchResults> {
        let channel = id(&channel_id)?;
        self.run(move |inner| async move {
            let form = Form {
                text: query.text,
                author: query.author,
                after: query.after,
                before: query.before,
                files: query.has_attachment,
                pins: query.pinned_only,
            };
            let query = crate::message_search::query(&form, only_pins)?;
            let (state, gateway) = (inner.state()?, inner.gateway()?);
            let request = uuid::Uuid::new_v4();
            gateway.send(crate::message_search::request(
                channel, request, offset, query,
            ));
            let mut changes = state.changes();
            let deadline = tokio::time::Instant::now() + PATIENCE;
            let found = loop {
                if let Some(found) = crate::message_search::results(&state.peek(), channel, request)
                {
                    break found;
                }
                match tokio::time::timeout_at(deadline, changes.changed()).await {
                    Ok(Ok(())) => {}
                    _ => return Err(STALLED.into()),
                }
            };
            let account = inner.account()?;
            let saved = account.bookmarks().state;
            let saved = saved.read();
            let cx = project::RowContext {
                bookmarks: Some(&saved),
            };
            let s = state.read();
            Ok(SearchResults {
                has_newer: offset > 0,
                has_older: found.len() == PAGE as usize,
                rows: found
                    .iter()
                    .map(|m| project::message_row(&s, m, &cx))
                    .collect(),
                offset,
            })
        })
        .await
    }
}

pub(crate) fn file_limits(s: &AppState, guild: Id) -> FileLimits {
    let policy = s.file_policy(guild);
    let limits = &s.server_info.limits;
    FileLimits {
        files_kb: policy.max_bytes / 1000,
        avatars_kb: policy.max_avatar_bytes / 1000,
        stickers_kb: policy.max_sticker_bytes / 1000,
        days: policy.retention_days,
        max_files_kb: limits.max_upload_bytes / 1000,
        max_avatars_kb: limits.max_avatar_bytes / 1000,
        max_stickers_kb: limits.max_sticker_bytes / 1000,
        max_days: limits.max_file_retention_days,
        can_edit: s.can(guild, Permission::ManageGuild),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_file_form_shows_the_guilds_values_under_the_servers_ceilings() {
        let s = AppState::empty();
        let limits = file_limits(&s, Id::nil());
        assert!(limits.files_kb <= limits.max_files_kb);
        assert!(limits.days <= limits.max_days);
        assert!(!limits.can_edit);
    }
}
