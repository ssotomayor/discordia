//! What managing a guild's channels sends, apart from the forms that ask for it.

use crate::protocol::{Channel, ChannelKind, ClientMessage, DividerStyle, Id};
use crate::state::GatewayTx;

/// `guild` is **every** channel in the guild, in draw order.
pub(crate) fn reorder_positions(guild: &[Channel], moved: Id, target: Id) -> Vec<(Id, u32)> {
    if moved == target {
        return Vec::new();
    }
    let (Some(from), Some(to)) = (
        guild.iter().position(|c| c.id == moved),
        guild.iter().position(|c| c.id == target),
    ) else {
        return Vec::new();
    };

    let mut order: Vec<&Channel> = guild.iter().collect();
    let dragged = order.remove(from);
    order.insert(to, dragged);

    let (lo, hi) = (from.min(to), from.max(to));
    let mut slots: Vec<u32> = guild[lo..=hi].iter().map(|c| c.position).collect();
    slots.sort_unstable();
    let guard = &guild[lo.saturating_sub(1)..(hi + 2).min(guild.len())];
    let mut window: Vec<u32> = guard.iter().map(|c| c.position).collect();
    window.sort_unstable();
    if window.windows(2).all(|w| w[0] != w[1]) {
        return order[lo..=hi]
            .iter()
            .zip(slots)
            .filter(|(c, slot)| c.position != *slot)
            .map(|(c, slot)| (c.id, slot))
            .collect();
    }

    order
        .iter()
        .enumerate()
        .filter(|(i, c)| c.position != *i as u32)
        .map(|(i, c)| (c.id, i as u32))
        .collect()
}

pub(crate) fn send_reorder(gw: &GatewayTx, group: &[Channel], moved: Id, target: Id) {
    let positions = reorder_positions(group, moved, target);
    if positions.is_empty() {
        return;
    }
    let Some(guild_id) = group.first().map(|c| c.guild_id) else {
        return;
    };
    gw.send(ClientMessage::ReorderChannels {
        guild_id,
        positions,
    });
}

/// The create form's submit: a blank name sends nothing.
pub(crate) fn create(
    guild_id: Id,
    name: &str,
    kind: ChannelKind,
    divider: DividerStyle,
    user_limit: u16,
) -> Option<ClientMessage> {
    let name = name.trim().to_string();
    (!name.is_empty()).then_some(ClientMessage::CreateChannel {
        user_limit: if kind == ChannelKind::Voice {
            user_limit
        } else {
            0
        },
        divider,
        guild_id,
        name,
        kind,
        topic: None,
    })
}

/// The edit form's submit, against the channel the form opened on: only what the
/// person changed is sent. A blank name or no change sends nothing; a blank topic clears it.
pub(crate) fn edit(
    ch: &Channel,
    name: &str,
    topic: &str,
    style: DividerStyle,
    limit: u16,
) -> Option<ClientMessage> {
    let name = name.trim();
    if name.is_empty() {
        return None;
    }
    let topic = topic.trim();
    let name = (name != ch.name).then(|| name.to_string());
    let topic = (!ch.kind.is_divider() && topic != ch.topic.as_deref().unwrap_or_default())
        .then(|| topic.to_string());
    let divider = (ch.kind.is_divider() && style != ch.divider).then_some(style);
    let user_limit = (ch.kind == ChannelKind::Voice && limit != ch.user_limit).then_some(limit);
    if name.is_none() && topic.is_none() && divider.is_none() && user_limit.is_none() {
        return None;
    }
    Some(ClientMessage::UpdateChannel {
        divider,
        channel_id: ch.id,
        name,
        topic,
        read_only: None,
        position: None,
        user_limit,
        slowmode_secs: None,
        markdown: None,
    })
}

pub(crate) fn read_only(ch: &Channel, on: bool) -> ClientMessage {
    ClientMessage::UpdateChannel {
        divider: None,
        channel_id: ch.id,
        name: None,
        topic: None,
        read_only: Some(on),
        position: None,
        user_limit: None,
        slowmode_secs: None,
        markdown: None,
    }
}

pub(crate) fn markdown(ch: &Channel, on: bool) -> ClientMessage {
    ClientMessage::UpdateChannel {
        divider: None,
        channel_id: ch.id,
        name: None,
        topic: None,
        read_only: None,
        position: None,
        user_limit: None,
        slowmode_secs: None,
        markdown: Some(on),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn text(name: &str, topic: Option<&str>) -> Channel {
        Channel {
            id: Id::new_v4(),
            guild_id: Id::new_v4(),
            name: name.into(),
            kind: ChannelKind::Text,
            topic: topic.map(Into::into),
            read_only: true,
            user_limit: 0,
            slowmode_secs: 30,
            position: 4,
            access: None,
            divider: Default::default(),
            markdown: false,
        }
    }

    /// Name, topic, read-only, position and slowmode, as an `UpdateChannel` carries them.
    type Fields = (
        Option<String>,
        Option<String>,
        Option<bool>,
        Option<u32>,
        Option<u32>,
    );

    fn fields(m: Option<ClientMessage>) -> Option<Fields> {
        match m? {
            ClientMessage::UpdateChannel {
                name,
                topic,
                read_only,
                position,
                slowmode_secs,
                ..
            } => Some((name, topic, read_only, position, slowmode_secs)),
            other => panic!("not an update: {other:?}"),
        }
    }

    #[test]
    fn voice_limit_is_independent_of_other_edits() {
        let mut ch = text("Duo", None);
        ch.kind = ChannelKind::Voice;
        assert!(matches!(
            create(ch.guild_id, "Duo", ch.kind, ch.divider, 2),
            Some(ClientMessage::CreateChannel { user_limit: 2, .. })
        ));
        assert!(matches!(
            edit(&ch, "Duo", "", ch.divider, 2),
            Some(ClientMessage::UpdateChannel {
                user_limit: Some(2),
                name: None,
                ..
            })
        ));
        ch.user_limit = 2;
        assert!(matches!(
            edit(&ch, "Team", "", ch.divider, 2),
            Some(ClientMessage::UpdateChannel {
                user_limit: None,
                ..
            })
        ));
        assert!(matches!(
            edit(&ch, "Duo", "", ch.divider, 0),
            Some(ClientMessage::UpdateChannel {
                user_limit: Some(0),
                ..
            })
        ));
    }

    #[test]
    fn an_edit_sends_only_what_the_form_changed() {
        let ch = text("general", Some("old"));
        assert_eq!(
            fields(edit(&ch, " general ", "new", ch.divider, ch.user_limit)),
            Some((None, Some("new".into()), None, None, None)),
            "a topic edit made on a form opened before a rename does not send the old name back"
        );
        assert_eq!(
            fields(edit(&ch, "lounge", "old", ch.divider, ch.user_limit)),
            Some((Some("lounge".into()), None, None, None, None))
        );
        assert_eq!(
            fields(edit(&ch, "general", "", ch.divider, ch.user_limit)),
            Some((None, Some(String::new()), None, None, None))
        );
        assert_eq!(
            fields(edit(&ch, "general", "old", ch.divider, ch.user_limit)),
            None,
            "nothing changed"
        );
        assert_eq!(
            fields(edit(&ch, "  ", "new", ch.divider, ch.user_limit)),
            None,
            "a blank name"
        );
    }

    #[test]
    fn a_toggle_names_only_its_own_setting() {
        let ch = text("general", Some("kept"));
        assert_eq!(
            fields(Some(read_only(&ch, false))),
            Some((None, None, Some(false), None, None))
        );
        assert_eq!(
            fields(Some(markdown(&ch, true))),
            Some((None, None, None, None, None))
        );
    }
}
