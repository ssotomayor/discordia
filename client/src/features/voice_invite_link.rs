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

pub fn parse_voice_invite(content: &str) -> Option<VoiceInviteInfo> {
    let pos = content.find("discordia://voice/")?;
    let raw = content[pos..].split_whitespace().next()?;
    let url = url::Url::parse(raw).ok()?;
    if url.scheme() != "discordia" || url.host_str() != Some("voice") {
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
    if let Some(pos) = content.find("discordia://voice/") {
        content[..pos].trim_end().to_string()
    } else {
        content.to_string()
    }
}
