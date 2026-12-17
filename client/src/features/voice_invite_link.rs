use crate::protocol::Id;

pub(crate) const INVITE_LIFETIME_SECS: u64 = 24 * 60 * 60;

pub(crate) fn message_expiry(message: &crate::protocol::Message) -> Option<i64> {
    let invite = parse_voice_invite(&message.content)?;
    let deadline = message
        .created_at
        .timestamp()
        .saturating_add(INVITE_LIFETIME_SECS as i64);
    Some(
        invite
            .expires_at
            .map_or(deadline, |expires| expires.min(deadline)),
    )
}

pub(crate) fn is_expired_message(message: &crate::protocol::Message, now: i64) -> bool {
    message_expiry(message).is_some_and(|expires| now >= expires)
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VoiceInviteInfo {
    pub guild_id: Id,
    pub channel_id: Id,
    pub guild_name: String,
    pub channel_name: String,
    pub server: Option<String>,
    pub code: Option<String>,
    pub expires_at: Option<i64>,
}

pub const SCHEME: &str = "gromi";
/// Invites sent before the rename sit in chat history and still open.
pub const LEGACY_SCHEME: &str = "discordia";

fn invite_start(content: &str) -> Option<usize> {
    [SCHEME, LEGACY_SCHEME]
        .iter()
        .filter_map(|scheme| content.find(&format!("{scheme}://voice/")))
        .min()
}

pub fn parse_voice_invite(content: &str) -> Option<VoiceInviteInfo> {
    let pos = invite_start(content)?;
    let raw = content[pos..].split_whitespace().next()?;
    let url = url::Url::parse(raw).ok()?;
    if ![SCHEME, LEGACY_SCHEME].contains(&url.scheme()) || url.host_str() != Some("voice") {
        return None;
    }
    let mut segs = url.path_segments()?;
    let guild_id = Id::parse_str(segs.next()?).ok()?;
    let channel_id = Id::parse_str(segs.next()?).ok()?;
    let mut guild_name = String::new();
    let mut channel_name = String::new();
    let mut server = None;
    let mut code = None;
    let mut expires_at = None;
    for (k, v) in url.query_pairs() {
        match k.as_ref() {
            "g" => guild_name = v.into_owned(),
            "c" => channel_name = v.into_owned(),
            "server" => server = Some(v.into_owned()),
            "code" => code = Some(v.into_owned()),
            "exp" => expires_at = Some(v.parse().ok()?),
            _ => {}
        }
    }
    Some(VoiceInviteInfo {
        guild_id,
        channel_id,
        guild_name,
        channel_name,
        server,
        code,
        expires_at,
    })
}

pub fn strip_voice_invite(content: &str) -> String {
    if let Some(pos) = invite_start(content) {
        content[..pos].trim_end().to_string()
    } else {
        content.to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const IDS: &str = "00000000-0000-0000-0000-000000000001/00000000-0000-0000-0000-000000000002";

    #[test]
    fn an_invite_sent_before_the_rename_still_opens_and_strips() {
        for scheme in [SCHEME, LEGACY_SCHEME] {
            let content = format!("Join us {scheme}://voice/{IDS}?g=Guild&c=Lounge");
            let info = parse_voice_invite(&content).expect("parses");
            assert_eq!(info.guild_name, "Guild");
            assert_eq!(info.channel_name, "Lounge");
            assert_eq!(strip_voice_invite(&content), "Join us");
        }
        assert!(parse_voice_invite(&format!("other://voice/{IDS}")).is_none());
    }
}
