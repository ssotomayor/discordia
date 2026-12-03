//! `RolesEditor`'s writes: each role saves on its own button, and a drag sends the
//! whole order.

use crate::protocol::{ClientMessage, Id, Permission};
use crate::state::GatewayTx;

/// Dragging down lands on the target's slot and dragging up takes it too, as
/// the channel list does.
pub(crate) fn moved_order(ids: &[Id], moved: Id, target: Id) -> Option<Vec<Id>> {
    let from = ids.iter().position(|id| *id == moved)?;
    let to = ids.iter().position(|id| *id == target)?;
    if from == to {
        return None;
    }
    let mut order = ids.to_vec();
    let id = order.remove(from);
    order.insert(to, id);
    Some(order)
}

/// A permission as the editor lists it: only the owner may grant some.
pub(crate) struct Grant {
    pub permission: Permission,
    pub owner_only: bool,
    pub locked: bool,
}

pub(crate) fn grants(is_owner: bool) -> Vec<Grant> {
    Permission::ALL
        .iter()
        .copied()
        .filter(|p| p.on_roles())
        .map(|permission| {
            let owner_only = matches!(
                permission,
                Permission::ManageRoles | Permission::ManageGuild
            );
            Grant {
                permission,
                owner_only,
                locked: owner_only && !is_owner,
            }
        })
        .collect()
}

/// Create role, or Save role for `editing`; a blank name sends nothing.
pub(crate) fn save(
    gateway: &GatewayTx,
    guild_id: Id,
    editing: Option<Id>,
    name: &str,
    color: Option<String>,
    permissions: Vec<Permission>,
) -> bool {
    let name = name.trim().to_string();
    if name.is_empty() {
        return false;
    }
    gateway.send(match editing {
        Some(role_id) => ClientMessage::UpdateRole {
            guild_id,
            role_id,
            name,
            color,
            permissions,
        },
        None => ClientMessage::CreateRole {
            guild_id,
            name,
            color,
            permissions,
        },
    });
    true
}

pub(crate) fn delete(gateway: &GatewayTx, guild_id: Id, role_id: Id) {
    gateway.send(ClientMessage::DeleteRole { guild_id, role_id });
}

/// A drop: the whole order, top first, when it moved anything.
pub(crate) fn reorder(gateway: &GatewayTx, guild_id: Id, ids: &[Id], moved: Id, target: Id) {
    if let Some(order) = moved_order(ids, moved, target) {
        gateway.send(ClientMessage::ReorderRoles { guild_id, order });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ids(n: u128) -> Vec<Id> {
        (0..n).map(Id::from_u128).collect()
    }

    #[test]
    fn dragging_down_and_up_lands_on_the_target_slot() {
        let v = ids(4);
        assert_eq!(
            moved_order(&v, v[0], v[2]).unwrap(),
            [v[1], v[2], v[0], v[3]]
        );
        assert_eq!(
            moved_order(&v, v[3], v[1]).unwrap(),
            [v[0], v[3], v[1], v[2]]
        );
    }

    #[test]
    fn a_drop_on_itself_or_a_stranger_sends_nothing() {
        let v = ids(3);
        assert!(moved_order(&v, v[1], v[1]).is_none());
        assert!(moved_order(&v, Id::from_u128(99), v[0]).is_none());
    }

    #[test]
    fn only_the_owner_may_grant_managing_roles_and_the_guild() {
        let locked: Vec<_> = grants(false)
            .into_iter()
            .filter(|g| g.locked)
            .map(|g| g.permission)
            .collect();
        assert_eq!(locked.len(), 2);
        assert!(
            locked.contains(&Permission::ManageRoles) && locked.contains(&Permission::ManageGuild)
        );
        assert!(grants(true).iter().all(|g| !g.locked));
    }
}
