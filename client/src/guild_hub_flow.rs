//! Add guild's create, join and invite: a request waits for the server's word,
//! the rules dialog, a toast or a lost connection.

use crate::protocol::{ClientMessage, GuildSummary, Id};
use crate::state::{AppState, GatewayTx, RulesPrompt, ServerSession};
use crate::store::{Store, prelude::*};

pub(crate) const CONNECT_FIRST: &str = "Connect to a server first.";
pub(crate) const INTERRUPTED: &str =
    "Connection interrupted. Check your guild list before trying again.";
pub(crate) const UNCONFIRMED: &str =
    "No confirmation received. Check your guild list before trying again.";
pub(crate) const RECONNECT_TO_BROWSE: &str = "Reconnect to browse this host's guilds.";
pub(crate) const CATALOG_FAILED: &str = "Couldn't load the guild catalog. Try refreshing.";
pub(crate) const PATIENCE: std::time::Duration = std::time::Duration::from_secs(30);
pub(crate) const CATALOG_PATIENCE: std::time::Duration = std::time::Duration::from_secs(15);

#[derive(Clone, PartialEq, Debug)]
pub(crate) enum Action {
    Create(String),
    Join(Id),
    Invite,
}

#[derive(Clone, PartialEq, Debug)]
pub(crate) struct Pending {
    pub serial: u64,
    pub before: Vec<Id>,
    pub action: Action,
    pub confirmation: Option<(u64, Id)>,
}

impl Pending {
    fn completed(&self, id: Id, name: &str, owned: bool) -> bool {
        match &self.action {
            Action::Create(expected) => !self.before.contains(&id) && owned && name == expected,
            Action::Join(expected) => id == *expected,
            Action::Invite => true,
        }
    }
}

/// What the dialog watches.
#[derive(Clone, PartialEq)]
pub(crate) struct Seen {
    guilds: Vec<(Id, String, bool)>,
    toast: Option<String>,
    rules: Option<RulesPrompt>,
    status: ServerSession,
    revision: u64,
    confirmation: Option<(u64, Id)>,
}

pub(crate) fn seen(s: &AppState) -> Seen {
    Seen {
        guilds: s
            .guilds
            .iter()
            .map(|g| (g.id, g.name.clone(), s.is_owner(g.id)))
            .collect(),
        toast: s.error_toast.clone(),
        rules: s.rules_prompt.clone(),
        status: s.server_session(),
        revision: s.catalog_revision,
        confirmation: s.guild_join_confirmation,
    }
}

#[derive(Debug, PartialEq)]
pub(crate) enum Outcome {
    Waiting,
    /// In: the dialog closes.
    Done,
    /// A gated join: the root rules dialog owns the next step, and this one closes.
    Rules,
    Failed(String),
}

/// `invite` is the code field as it reads now.
pub(crate) fn outcome(request: &Pending, seen: &Seen, invite: &str) -> Outcome {
    if seen.confirmation != request.confirmation
        && seen.confirmation.is_some_and(|(_, joined)| {
            seen.guilds
                .iter()
                .any(|(id, name, owned)| *id == joined && request.completed(*id, name, *owned))
        })
    {
        Outcome::Done
    } else if seen.rules.as_ref().is_some_and(|p| match request.action {
        Action::Join(id) => p.guild_id == id,
        Action::Invite => p.invite_code.as_deref() == Some(invite),
        Action::Create(_) => false,
    }) {
        Outcome::Rules
    } else if let Some(message) = seen.toast.clone() {
        Outcome::Failed(message)
    } else if seen.status != ServerSession::Live {
        Outcome::Failed(INTERRUPTED.into())
    } else {
        Outcome::Waiting
    }
}

/// A catalog page asked at `before`'s revision.
pub(crate) fn catalog_outcome(before: u64, seen: &Seen) -> Outcome {
    if seen.revision != before {
        Outcome::Done
    } else if let Some(message) = seen.toast.clone() {
        Outcome::Failed(message)
    } else if seen.status != ServerSession::Live {
        Outcome::Failed(RECONNECT_TO_BROWSE.into())
    } else {
        Outcome::Waiting
    }
}

/// Clears the toast the outcome will read; the caller already refused a second request.
pub(crate) fn begin(
    mut state: Store<AppState>,
    serial: u64,
    action: Action,
) -> Result<Pending, &'static str> {
    if state.peek().server_session() != ServerSession::Live {
        return Err(CONNECT_FIRST);
    }
    let before = state.peek().guilds.iter().map(|g| g.id).collect();
    state.write().error_toast = None;
    Ok(Pending {
        serial,
        before,
        action,
        confirmation: state.peek().guild_join_confirmation,
    })
}

pub(crate) fn create_name(raw: &str) -> Result<String, String> {
    crate::protocol::sanitize_name("guild", raw, 64)
}

pub(crate) fn create(gateway: &GatewayTx, name: String) {
    gateway.send(ClientMessage::CreateGuild {
        name,
        template: None,
    });
}

pub(crate) fn join(gateway: &GatewayTx, guild_id: Id) {
    gateway.send(ClientMessage::JoinGuild {
        guild_id,
        accept: false,
        pow_nonce: None,
    });
}

pub(crate) fn join_by_invite(gateway: &GatewayTx, code: String) {
    gateway.send(ClientMessage::JoinByInvite {
        code,
        accept: false,
        pow_nonce: None,
    });
}

/// Asks for a catalog page from `offset`; `Err` before anything is sent.
pub(crate) fn fetch_catalog(
    mut state: Store<AppState>,
    gateway: &GatewayTx,
    offset: u32,
) -> Result<u64, &'static str> {
    if state.peek().server_session() != ServerSession::Live {
        return Err(CONNECT_FIRST);
    }
    let revision = state.peek().catalog_revision;
    state.write().error_toast = None;
    gateway.send(ClientMessage::FetchCatalog { offset, limit: 0 });
    Ok(revision)
}

pub(crate) fn may_create(s: &AppState) -> bool {
    s.is_operator || s.server_info.limits.guild_creation == crate::protocol::GuildCreation::Anyone
}

/// Only the operator may create guilds here, and that is me.
pub(crate) fn creates_as_operator(s: &AppState) -> bool {
    s.is_operator && s.server_info.limits.guild_creation != crate::protocol::GuildCreation::Anyone
}

/// Public guilds not joined yet, whose name holds `filter`.
pub(crate) fn available(s: &AppState, filter: &str) -> Vec<GuildSummary> {
    let query = filter.trim().to_lowercase();
    s.catalog
        .iter()
        .filter(|g| {
            !s.guilds.iter().any(|joined| joined.id == g.id)
                && g.name.to_lowercase().contains(&query)
        })
        .cloned()
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn confirmation_matches_the_pending_action() {
        let one = Id::from_u128(1);
        let two = Id::from_u128(2);
        let three = Id::from_u128(3);
        let mut p = Pending {
            serial: 1,
            before: vec![one],
            action: Action::Create("Home".into()),
            confirmation: None,
        };
        assert!(!p.completed(one, "Home", true));
        assert!(!p.completed(two, "Home", false));
        assert!(!p.completed(two, "Other", true));
        assert!(p.completed(two, "Home", true));
        p.action = Action::Join(three);
        assert!(!p.completed(two, "Home", false));
        assert!(p.completed(three, "Other", false));
        p.action = Action::Invite;
        assert!(p.completed(one, "Home", false));
        assert!(p.completed(two, "Other", false));
    }

    #[test]
    fn a_toast_or_a_lost_connection_fails_a_request_and_a_confirmation_ends_it() {
        let guild = Id::from_u128(7);
        let mut s = AppState::empty();
        s.status = crate::state::ConnectionStatus::Ready;
        let request = Pending {
            serial: 1,
            before: vec![],
            action: Action::Join(guild),
            confirmation: None,
        };
        assert_eq!(outcome(&request, &seen(&s), ""), Outcome::Waiting);
        s.error_toast = Some("Banned".into());
        assert_eq!(
            outcome(&request, &seen(&s), ""),
            Outcome::Failed("Banned".into())
        );
        s.error_toast = None;
        s.guilds.push(
            serde_json::from_value(serde_json::json!({
                "id": guild, "name": "Joined", "owner_pubkey": "x"
            }))
            .unwrap(),
        );
        s.guild_join_confirmation = Some((1, guild));
        assert_eq!(outcome(&request, &seen(&s), ""), Outcome::Done);
        s.status = crate::state::ConnectionStatus::Disconnected;
        s.guild_join_confirmation = None;
        assert_eq!(
            outcome(&request, &seen(&s), ""),
            Outcome::Failed(INTERRUPTED.into())
        );
        assert_eq!(
            catalog_outcome(0, &seen(&s)),
            Outcome::Failed(RECONNECT_TO_BROWSE.into())
        );
    }
}
