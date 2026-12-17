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
    pub avatars: std::collections::HashMap<String, String>,
    /// The offset this page starts at: `Newer` asks `offset - 100`, `Older` `offset + 100`.
    pub offset: u32,
    pub has_newer: bool,
    pub has_older: bool,
}

/// This server's file limits in KB and days, the same in every guild.
#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Record)]
pub struct FileLimits {
    pub files_kb: u64,
    pub avatars_kb: u64,
    pub stickers_kb: u64,
    pub days: u32,
}

#[uniffi::export]
impl Core {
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

    pub async fn file_limits(&self) -> Answer<FileLimits> {
        self.read(file_limits(&AppState::empty()), |s, _| file_limits(s))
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
            let rows: Vec<_> = found
                .iter()
                .map(|m| project::message_row(&s, m, &cx))
                .collect();
            Ok(SearchResults {
                has_newer: offset > 0,
                has_older: found.len() == PAGE as usize,
                avatars: project::row_avatars(&s, &rows),
                rows,
                offset,
            })
        })
        .await
    }
}

pub(crate) fn file_limits(s: &AppState) -> FileLimits {
    let policy = s.file_policy();
    FileLimits {
        files_kb: policy.max_bytes / 1000,
        avatars_kb: policy.max_avatar_bytes / 1000,
        stickers_kb: policy.max_sticker_bytes / 1000,
        days: policy.retention_days,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn file_limits_are_the_servers() {
        let s = AppState::empty();
        let limits = file_limits(&s);
        assert_eq!(
            limits.files_kb,
            s.server_info.limits.max_upload_bytes / 1000
        );
        assert_eq!(limits.days, s.server_info.limits.max_file_retention_days);
    }
}
