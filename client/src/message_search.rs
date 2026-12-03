//! The chat tools' search, pinned list and file limits, as `ChatTools` sends them.

use crate::protocol::{ClientMessage, FilePolicy, Id, Message, MessageSearch, ServerLimits};
use crate::state::AppState;

/// A page of results; a full one means there may be an older page.
pub(crate) const PAGE: u32 = 100;
pub(crate) const PATIENCE: std::time::Duration = std::time::Duration::from_secs(30);
pub(crate) const STALLED: &str = "Search did not finish. Reconnect and try again.";

/// A `YYYY-MM-DD` day as UTC midnight; `next_day` for the end of a range that includes it.
pub(crate) fn date_ms(value: &str, next_day: bool) -> Result<Option<i64>, String> {
    if value.is_empty() {
        return Ok(None);
    }
    let date = chrono::NaiveDate::parse_from_str(value, "%Y-%m-%d").map_err(|_| "Invalid date")?;
    let date = if next_day {
        date.succ_opt().ok_or("Invalid date")?
    } else {
        date
    };
    Ok(Some(
        date.and_hms_opt(0, 0, 0)
            .ok_or("Invalid date")?
            .and_utc()
            .timestamp_millis(),
    ))
}

/// The search form's fields; dates are `YYYY-MM-DD` or empty.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct Form {
    pub text: String,
    pub author: String,
    pub after: String,
    pub before: String,
    pub files: bool,
    pub pins: bool,
}

/// The query a search (or, with `only_pins`, the pinned list) sends.
pub(crate) fn query(form: &Form, only_pins: bool) -> Result<MessageSearch, String> {
    let (after_ms, before_ms) = date_ms(&form.after, false)
        .and_then(|start| date_ms(&form.before, true).map(|end| (start, end)))?;
    if after_ms.zip(before_ms).is_some_and(|(a, b)| a >= b) {
        return Err("The end date must follow the start date.".into());
    }
    Ok(MessageSearch {
        text: if only_pins {
            String::new()
        } else {
            form.text.clone()
        },
        author: (!only_pins && !form.author.is_empty()).then(|| form.author.clone()),
        after_ms: if only_pins { None } else { after_ms },
        before_ms: if only_pins { None } else { before_ms },
        has_attachment: !only_pins && form.files,
        pinned_only: only_pins || form.pins,
    })
}

pub(crate) fn request(
    channel_id: Id,
    request_id: Id,
    offset: u32,
    query: MessageSearch,
) -> ClientMessage {
    ClientMessage::SearchMessages {
        channel_id,
        request_id,
        offset,
        query,
    }
}

/// The answer to `request` in `channel`, once the server sent it.
pub(crate) fn results(s: &AppState, channel: Id, request: Id) -> Option<Vec<Message>> {
    s.message_search
        .as_ref()
        .filter(|(cid, id, _)| *cid == channel && *id == request)
        .map(|(_, _, m)| m.clone())
}

/// The file-limits form's Save: each value within what this server allows.
pub(crate) fn file_policy(
    files_kb: Option<u64>,
    avatars_kb: Option<u64>,
    stickers_kb: Option<u64>,
    days: Option<u32>,
    limits: &ServerLimits,
) -> Result<FilePolicy, String> {
    let max_upload_kb = limits.max_upload_bytes / 1000;
    let max_avatar_kb = limits.max_avatar_bytes / 1000;
    let max_sticker_kb = limits.max_sticker_bytes / 1000;
    let max_days = limits.max_file_retention_days;
    match (files_kb, avatars_kb, stickers_kb, days) {
        (Some(f_kb), Some(a_kb), Some(s_kb), Some(d))
            if (1..=max_upload_kb).contains(&f_kb)
                && (1..=max_avatar_kb).contains(&a_kb)
                && (1..=max_sticker_kb).contains(&s_kb)
                && (1..=max_days).contains(&d) =>
        {
            Ok(FilePolicy {
                max_bytes: f_kb * 1000,
                retention_days: d,
                max_avatar_bytes: a_kb * 1000,
                max_sticker_bytes: s_kb * 1000,
            })
        }
        _ => Err(crate::i18n::text(
            "This server allows at most {0} KB for files, {1} KB for avatars, {2} KB for stickers and {3} days.",
            &[
                max_upload_kb.to_string(),
                max_avatar_kb.to_string(),
                max_sticker_kb.to_string(),
                max_days.to_string(),
            ],
        )),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dates_bound_the_search_and_the_pinned_list_ignores_the_form() {
        let form = Form {
            text: "hi".into(),
            author: "ab".into(),
            after: "2026-01-02".into(),
            before: "2026-01-02".into(),
            files: true,
            ..Form::default()
        };
        let q = query(&form, false).unwrap();
        assert_eq!(q.before_ms.unwrap() - q.after_ms.unwrap(), 86_400_000);
        assert!(q.has_attachment && !q.pinned_only);
        let pins = query(&form, true).unwrap();
        assert!(pins.pinned_only && pins.text.is_empty() && pins.author.is_none());
        let backwards = Form {
            after: "2026-01-03".into(),
            before: "2026-01-01".into(),
            ..Form::default()
        };
        assert_eq!(
            query(&backwards, false).unwrap_err(),
            "The end date must follow the start date."
        );
        assert_eq!(date_ms("soon", false).unwrap_err(), "Invalid date");
    }

    #[test]
    fn limits_hold_each_value_to_the_server() {
        let limits = ServerLimits::default();
        let ok = file_policy(Some(1), Some(1), Some(1), Some(1), &limits).unwrap();
        assert_eq!((ok.max_bytes, ok.retention_days), (1000, 1));
        assert!(file_policy(Some(0), Some(1), Some(1), Some(1), &limits).is_err());
        assert!(file_policy(None, Some(1), Some(1), Some(1), &limits).is_err());
    }
}
