//! The gateway filters what it is sent; these are the same filters for rows
//! that never passed through it — an archive being imported, and rows written
//! before a filter existed. Caps mirror the gateway arms they stand in for.

use crate::archive::GuildArchive;
use crate::protocol::{
    AuditEntry, BotInstall, Channel, Guild, GuildEmoji, GuildSound, Message, PRESENCES, Permission,
    Profile, REPLY_EXCERPT_CHARS, Role, User, canonical_username, is_canonical_pubkey,
    is_pubkey_hex, sanitize_line, sanitize_name, sanitize_paragraph, valid_shortcode,
};
use crate::store::LoadedState;

const GUILD_NAME: usize = 64;
const CHANNEL_NAME: usize = 64;
const ROLE_NAME: usize = 32;
const TOPIC: usize = 120;
const DESCRIPTION: usize = 280;
const RULES: usize = 4000;
const BIO: usize = 280;
const CUSTOM_STATUS: usize = 80;
const BOT_NAME: usize = 32;
const PUBKEY: usize = 64;
const AUDIT_ACTION: usize = 64;
const AUDIT_TARGET: usize = 128;
const AUDIT_DETAIL: usize = 280;
pub const MESSAGE_BYTES: usize = 2000;

/// A name the gateway would have refused is cut down rather than dropped: the
/// row already exists and something has to be shown for it.
fn name_or(kind: &str, raw: &str, max: usize, fallback: &str) -> String {
    sanitize_name(kind, raw, max).unwrap_or_else(|_| {
        let cut = sanitize_line(raw, max);
        if cut.is_empty() {
            fallback.to_string()
        } else {
            cut
        }
    })
}

fn line(v: Option<String>, max: usize) -> Option<String> {
    v.map(|t| sanitize_line(&t, max)).filter(|t| !t.is_empty())
}

fn paragraph(v: Option<String>, max: usize) -> Option<String> {
    v.map(|t| sanitize_paragraph(&t, max))
        .filter(|t| !t.is_empty())
}

/// Anything else is a link, and a link is a fetch by every viewer.
fn picture(v: Option<String>) -> Option<String> {
    v.filter(|p| crate::media::is_image_address(p) || p.starts_with("data:image/"))
}

fn pubkey(raw: &str) -> String {
    sanitize_line(raw, PUBKEY)
}

/// Bytes, like the gateway's own check, cut back to a character boundary.
pub fn message_content(raw: &str) -> String {
    let trimmed = raw.trim();
    if trimmed.len() <= MESSAGE_BYTES {
        return trimmed.to_string();
    }
    let mut end = MESSAGE_BYTES;
    while !trimmed.is_char_boundary(end) {
        end -= 1;
    }
    trimmed[..end].trim_end().to_string()
}

pub fn guild(g: &mut Guild) {
    g.name = name_or("guild", &g.name, GUILD_NAME, "guild");
    g.icon = line(g.icon.take(), 4);
    g.owner_pubkey = pubkey(&g.owner_pubkey);
    g.accent = g
        .accent
        .take()
        .as_deref()
        .and_then(crate::state::canonical_hex_color);
    g.description = paragraph(g.description.take(), DESCRIPTION);
    g.rules = paragraph(g.rules.take(), RULES);
    g.icon_image = picture(g.icon_image.take());
    g.banner = picture(g.banner.take());
    g.leveling = crate::protocol::sanitize_leveling(std::mem::take(&mut g.leveling));
}

pub fn channel(c: &mut Channel) {
    c.name = name_or("channel", &c.name, CHANNEL_NAME, "channel");
    c.topic = line(c.topic.take(), TOPIC);
    c.access = if c.kind.can_be_hidden() {
        c.access.take().map(access).map(|mut a| {
            a.visible &= c.kind == crate::protocol::ChannelKind::Voice;
            a
        })
    } else {
        None
    };
    if !c.kind.is_divider() {
        c.divider = Default::default();
    }
    if c.kind != crate::protocol::ChannelKind::Voice {
        c.user_limit = 0;
    }
    c.markdown &= c.kind == crate::protocol::ChannelKind::Text;
}

pub fn access(a: crate::protocol::ChannelAccess) -> crate::protocol::ChannelAccess {
    let mut roles = a.roles;
    roles.sort_unstable();
    roles.dedup();
    roles.truncate(crate::protocol::MAX_ACCESS_ROLES);
    let mut users: Vec<String> = a
        .users
        .iter()
        .map(|u| pubkey(u))
        .filter(|u| !u.is_empty())
        .collect();
    users.sort_unstable();
    users.dedup();
    users.truncate(crate::protocol::MAX_ACCESS_USERS);
    // A hidden channel's sight must not move with every point of experience.
    let min_level = a.min_level.filter(|l| a.visible && *l > 0);
    crate::protocol::ChannelAccess {
        roles,
        users,
        visible: a.visible,
        min_level,
    }
}

pub fn role(r: &mut Role) {
    r.name = name_or("role", &r.name, ROLE_NAME, "role");
    r.color = r
        .color
        .take()
        .as_deref()
        .and_then(crate::state::canonical_hex_color);
}

pub fn emoji_is_sound(e: &GuildEmoji) -> bool {
    // Guild emoji store the bare name and stickers the sentinel; requiring the
    // sentinel dropped every guild emoji on the next start.
    let name = e.image.strip_prefix("media:").unwrap_or(&e.image);
    valid_shortcode(&e.shortcode) && crate::media::is_image_address(&format!("media:{name}"))
}

pub fn sound(s: &mut GuildSound) -> bool {
    match crate::protocol::sound_name(&s.name) {
        Ok(name) => s.name = name,
        Err(_) => return false,
    }
    s.emoji = s.emoji.as_deref().and_then(crate::protocol::sound_emoji);
    s.audio.starts_with("media:") && crate::media::is_address(&s.audio)
}

pub fn user(u: &mut User) -> bool {
    u.pubkey = pubkey(&u.pubkey);
    u.username = canonical_username(&u.username);
    !u.pubkey.is_empty()
}

pub fn profile(p: &mut Profile) -> bool {
    p.pubkey = pubkey(&p.pubkey);
    p.avatar = picture(p.avatar.take());
    p.banner = picture(p.banner.take());
    p.bio = paragraph(p.bio.take(), BIO);
    p.status = p.status.take().filter(|s| PRESENCES.contains(&s.as_str()));
    p.custom_status = line(p.custom_status.take(), CUSTOM_STATUS);
    p.operator = false;
    !p.pubkey.is_empty()
}

pub fn bot_install(b: &mut BotInstall) -> bool {
    if !is_pubkey_hex(&b.bot_pubkey) {
        return false;
    }
    b.name = name_or("bot", &b.name, BOT_NAME, "Bot");
    b.permissions
        .retain(|p| Permission::BOT_INSTALLABLE.contains(p));
    b.look.avatar = picture(b.look.avatar.take());
    b.look.banner = picture(b.look.banner.take());
    b.look.bio = paragraph(b.look.bio.take(), BIO);
    true
}

pub fn message(m: &mut Message) -> bool {
    if !user(&mut m.author) {
        return false;
    }
    m.content = message_content(&m.content);
    m.image = picture(m.image.take());
    m.attachment = m.attachment.take().filter(|a| {
        a.bytes > 0
            && a.bytes <= crate::protocol::MAX_GUILD_UPLOAD_BYTES as u64
            && a.media.starts_with("media:")
            && crate::media::is_address(&a.media)
            && a.media.ends_with(".bin")
            && !a.name.is_empty()
            && a.name.len() <= 240
            && !a
                .name
                .contains(['/', '\\', ':', '*', '?', '"', '<', '>', '|'])
            && !a.name.chars().any(char::is_control)
    });
    if let Some(attachment) = &mut m.attachment {
        attachment.name = sanitize_line(&attachment.name, 240);
        let maximum = chrono::Utc::now().timestamp_millis() + 365 * 86_400_000;
        attachment.expires_ms = Some(
            attachment
                .expires_ms
                .unwrap_or_else(|| chrono::Utc::now().timestamp_millis() + 7 * 86_400_000)
                .min(maximum),
        );
    }
    if m.content.is_empty() && m.image.is_none() && m.attachment.is_none() {
        return false;
    }
    m.reactions.retain_mut(|r| {
        r.emoji = sanitize_line(&r.emoji, 8);
        r.users = r
            .users
            .iter()
            .map(|u| pubkey(u))
            .filter(|u| !u.is_empty())
            .collect();
        !r.emoji.is_empty() && !r.users.is_empty()
    });
    m.reactions.truncate(crate::state::MAX_MESSAGE_REACTIONS);
    if let Some(reply) = m.reply_to.as_mut() {
        reply.author_pubkey = pubkey(&reply.author_pubkey);
        reply.author_username = canonical_username(&reply.author_username);
        reply.excerpt = sanitize_line(&reply.excerpt, REPLY_EXCERPT_CHARS + 1);
    }
    true
}

pub fn audit(a: &mut AuditEntry) -> bool {
    a.actor_pubkey = pubkey(&a.actor_pubkey);
    a.action = sanitize_line(&a.action, AUDIT_ACTION);
    a.target = sanitize_line(&a.target, AUDIT_TARGET);
    a.detail = sanitize_line(&a.detail, AUDIT_DETAIL);
    !a.actor_pubkey.is_empty() && !a.action.is_empty()
}

pub fn archive(a: &mut GuildArchive) {
    guild(&mut a.guild);
    a.channels.iter_mut().for_each(channel);
    a.channels.truncate(crate::state::MAX_CHANNELS_PER_GUILD);
    a.roles.iter_mut().for_each(role);
    a.roles.truncate(crate::state::MAX_ROLES_PER_GUILD);
    a.emojis.retain(emoji_is_sound);
    a.emojis.truncate(crate::protocol::MAX_EMOJIS_PER_GUILD);
    a.stickers.retain(emoji_is_sound);
    a.stickers.truncate(128);
    a.sounds.retain_mut(sound);
    a.sounds.truncate(crate::protocol::MAX_SOUNDS_PER_GUILD);
    a.members.retain_mut(|m| user(&mut m.user));
    a.bans = a
        .bans
        .iter()
        .map(|b| b.to_ascii_lowercase())
        .filter(|b| is_canonical_pubkey(b))
        .collect::<std::collections::BTreeSet<_>>()
        .into_iter()
        .take(crate::state::MAX_GUILD_BANS)
        .collect();
    a.bot_installs.retain_mut(bot_install);
    for (_, messages) in a.messages.iter_mut() {
        messages.retain_mut(message);
    }
    a.audit.retain_mut(audit);
}

pub fn loaded(l: &mut LoadedState) {
    l.guilds.iter_mut().for_each(guild);
    l.channels.iter_mut().for_each(channel);
    l.roles.iter_mut().for_each(role);
    l.emojis.retain(emoji_is_sound);
    l.sounds.retain_mut(sound);
    l.users.retain_mut(user);
    l.profiles.retain_mut(profile);
    l.bot_installs.retain_mut(bot_install);
    l.members.retain_mut(|(_, pk, username, _, _)| {
        *pk = pubkey(pk);
        *username = canonical_username(username);
        !pk.is_empty()
    });
    l.bans.retain(|(_, pk)| is_canonical_pubkey(pk));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_guild_emoji_survives_loading_with_or_without_the_sentinel() {
        let hash = "a".repeat(64);
        let emoji = |image: String| GuildEmoji {
            id: uuid::Uuid::new_v4(),
            guild_id: uuid::Uuid::new_v4(),
            shortcode: "wave".into(),
            image,
            added_by: String::new(),
            created_ms: 0,
        };
        assert!(emoji_is_sound(&emoji(format!("{hash}.png"))));
        assert!(emoji_is_sound(&emoji(format!("media:{hash}.gif"))));
        assert!(!emoji_is_sound(&emoji(format!("{hash}.bin"))));
        assert!(!emoji_is_sound(&emoji("https://example.com/a.png".into())));
    }

    #[test]
    fn a_message_is_cut_at_a_character_boundary() {
        let wide = "🙂".repeat(1000);
        let cut = message_content(&wide);
        assert!(cut.len() <= MESSAGE_BYTES);
        assert_eq!(cut.len() % 4, 0, "no half emoji at the end");
        assert_eq!(message_content("  short  "), "short");
    }

    #[test]
    fn a_name_the_gateway_would_refuse_is_cut_not_dropped() {
        let long = "a".repeat(200);
        assert_eq!(
            name_or("guild", &long, GUILD_NAME, "guild").len(),
            GUILD_NAME
        );
        assert_eq!(
            name_or("guild", "\u{202E}\u{0}", GUILD_NAME, "guild"),
            "guild"
        );
        assert_eq!(name_or("guild", " Fine ", GUILD_NAME, "guild"), "Fine");
    }

    #[test]
    fn a_divider_keeps_its_access_through_a_load_and_text_does_not() {
        let with = |kind| {
            let mut c = Channel {
                divider: Default::default(),
                id: uuid::Uuid::new_v4(),
                guild_id: uuid::Uuid::new_v4(),
                name: "staff".into(),
                kind,
                topic: None,
                read_only: false,
                user_limit: 0,
                slowmode_secs: 0,
                markdown: false,
                position: 0,
                access: Some(crate::protocol::ChannelAccess::default()),
            };
            channel(&mut c);
            c.access.is_some()
        };
        assert!(with(crate::protocol::ChannelKind::Divider));
        assert!(with(crate::protocol::ChannelKind::Category));
        assert!(with(crate::protocol::ChannelKind::Voice));
        assert!(!with(crate::protocol::ChannelKind::Text));
    }

    #[test]
    fn only_a_visible_voice_channel_keeps_a_level_gate() {
        let gate = |visible| crate::protocol::ChannelAccess {
            visible,
            min_level: Some(4),
            ..Default::default()
        };
        assert_eq!(access(gate(true)).min_level, Some(4));
        assert_eq!(
            access(gate(false)).min_level,
            None,
            "sight would move with experience"
        );
        assert_eq!(
            access(crate::protocol::ChannelAccess {
                min_level: Some(0),
                ..gate(true)
            })
            .min_level,
            None
        );
        let mut divider = Channel {
            divider: Default::default(),
            id: uuid::Uuid::new_v4(),
            guild_id: uuid::Uuid::new_v4(),
            name: "staff".into(),
            kind: crate::protocol::ChannelKind::Divider,
            topic: None,
            read_only: false,
            user_limit: 0,
            slowmode_secs: 0,
            markdown: false,
            position: 0,
            access: Some(gate(true)),
        };
        channel(&mut divider);
        assert!(
            divider.is_hidden(),
            "nobody joins a divider, so it is hidden or open"
        );
    }

    #[test]
    fn a_picture_is_an_address_or_bytes_never_a_link() {
        assert!(picture(Some("https://example.invalid/a.png".into())).is_none());
        assert!(picture(Some(format!("media:{}.png", "a".repeat(64)))).is_some());
        assert!(picture(Some("media:abc.png".into())).is_none());
        assert!(picture(Some(format!("media:{}.bin", "a".repeat(64)))).is_none());
        assert!(picture(Some("data:image/png;base64,AA==".into())).is_some());
    }
}
