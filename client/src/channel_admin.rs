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
) -> Option<ClientMessage> {
    let name = name.trim().to_string();
    (!name.is_empty()).then_some(ClientMessage::CreateChannel {
        divider,
        guild_id,
        name,
        kind,
        topic: None,
    })
}

/// The edit form's submit: a blank name sends nothing, a blank topic clears it,
/// and only a divider carries its style.
pub(crate) fn edit(
    ch: &Channel,
    name: &str,
    topic: &str,
    style: DividerStyle,
) -> Option<ClientMessage> {
    let name = name.trim().to_string();
    if name.is_empty() {
        return None;
    }
    let topic = topic.trim().to_string();
    Some(ClientMessage::UpdateChannel {
        divider: ch.kind.is_divider().then_some(style),
        channel_id: ch.id,
        name,
        topic: if topic.is_empty() { None } else { Some(topic) },
        read_only: ch.read_only,
        position: ch.position,
        slowmode_secs: ch.slowmode_secs,
        markdown: None,
    })
}

pub(crate) fn read_only(ch: &Channel, on: bool) -> ClientMessage {
    ClientMessage::UpdateChannel {
        divider: None,
        channel_id: ch.id,
        name: ch.name.clone(),
        topic: ch.topic.clone(),
        read_only: on,
        position: ch.position,
        slowmode_secs: ch.slowmode_secs,
        markdown: None,
    }
}

pub(crate) fn markdown(ch: &Channel, on: bool) -> ClientMessage {
    ClientMessage::UpdateChannel {
        divider: None,
        channel_id: ch.id,
        name: ch.name.clone(),
        topic: ch.topic.clone(),
        read_only: ch.read_only,
        position: ch.position,
        slowmode_secs: ch.slowmode_secs,
        markdown: Some(on),
    }
}
