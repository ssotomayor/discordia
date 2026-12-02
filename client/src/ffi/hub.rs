//! Add guild (`AddGuildDialog`): create, browse this host's public guilds, join one
//! or join by invite code. Each request waits for the server as the dialog does.

use super::*;
use crate::guild_hub_flow::{self as flow, Action, Outcome, Pending};

/// The dialog's own state, from `open_guild_hub` until the account goes.
#[derive(Default)]
pub(super) struct Hub {
    serial: u64,
    pending: Option<Pending>,
    /// The code field, which a gated join's rules prompt is matched against.
    invite: String,
    error: Option<String>,
    catalog_loading: Option<(u64, u64)>,
    catalog_loaded: bool,
    finished: Option<HubFinish>,
}

pub(super) type HubSlot = RefCell<Option<Hub>>;

#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum HubFinish {
    /// The guild is in the list: the dialog closes.
    Joined,
    /// A gated join: `rules_prompt` now asks, and the dialog closes.
    Rules,
}

#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct CatalogEntry {
    pub id: String,
    pub name: String,
    /// The guild's icon text; the front end shows the name's first letter without one.
    pub icon: Option<String>,
    pub member_count: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct GuildHub {
    /// The server is live: the buttons work.
    pub ready: bool,
    /// The operator, or a server that lets anyone create guilds: the Create form shows.
    pub may_create: bool,
    /// A request waits for the server: "Creating…", "Waiting for the server…", and nothing else may start.
    pub busy: bool,
    pub error: Option<String>,
    /// Set once the last request succeeded, until the next `open_guild_hub`.
    pub finished: Option<HubFinish>,
    /// Public guilds not joined yet, matching the filter.
    pub catalog: Vec<CatalogEntry>,
    pub catalog_loading: bool,
    /// A page has arrived: an empty list means "No more public guilds here".
    pub catalog_loaded: bool,
    /// "Load more": the host listed more than it sent.
    pub has_more: bool,
    pub name_max_chars: u32,
}

#[uniffi::export]
impl Core {
    /// As the dialog mounting: nothing pending, no error, no catalog yet.
    pub async fn open_guild_hub(&self) -> Answer<()> {
        self.run(|inner| async move {
            *inner.hub.borrow_mut() = Some(Hub::default());
            inner.listener.changed();
            Ok(())
        })
        .await
    }

    pub async fn guild_hub(&self, filter: String) -> Answer<GuildHub> {
        self.run(move |inner| async move {
            let state = inner.state()?;
            let hub = inner.hub.borrow();
            let empty = Hub::default();
            Ok(guild_hub(
                &state.read(),
                hub.as_ref().unwrap_or(&empty),
                &filter,
            ))
        })
        .await
    }

    /// Create guild; the name is checked as the form checks it.
    pub async fn create_guild(&self, name: String) -> Answer<()> {
        self.run(move |inner| async move {
            let value = match flow::create_name(&name) {
                Ok(value) => value,
                Err(message) => {
                    inner.hub_failed(message);
                    return Err(inner.hub_error());
                }
            };
            if inner.hub_begin(Action::Create(value.clone()), String::new())? {
                flow::create(&inner.gateway()?, value);
            }
            Ok(())
        })
        .await
    }

    /// Join on a catalog entry.
    pub async fn join_guild(&self, guild_id: String) -> Answer<()> {
        let guild = id(&guild_id)?;
        self.run(move |inner| async move {
            if inner.hub_begin(Action::Join(guild), String::new())? {
                flow::join(&inner.gateway()?, guild);
            }
            Ok(())
        })
        .await
    }

    /// "Have an invite code?": a gated guild answers with `rules_prompt`.
    pub async fn join_by_invite(&self, code: String) -> Answer<()> {
        self.run(move |inner| async move {
            let code = code.trim().to_string();
            if code.is_empty() {
                return Ok(());
            }
            if inner.hub_begin(Action::Invite, code.clone())? {
                flow::join_by_invite(&inner.gateway()?, code);
            }
            Ok(())
        })
        .await
    }

    /// Explore's first page and Refresh (`more` false), or Load more.
    pub async fn browse_guilds(&self, more: bool) -> Answer<()> {
        self.run(move |inner| async move {
            let (state, gateway) = (inner.state()?, inner.gateway_or_home());
            let mut slot = inner.hub.borrow_mut();
            let hub = slot.get_or_insert_with(Hub::default);
            if hub.catalog_loading.is_some() {
                return Ok(());
            }
            let offset = if more {
                state.peek().catalog.len() as u32
            } else {
                0
            };
            let revision = match flow::fetch_catalog(state, &gateway, offset) {
                Ok(revision) => revision,
                Err(message) => {
                    hub.error = Some(message.into());
                    inner.listener.changed();
                    return Ok(());
                }
            };
            hub.serial = hub.serial.wrapping_add(1);
            let next = hub.serial;
            hub.catalog_loading = Some((next, revision));
            hub.error = None;
            drop(slot);
            let weak = Rc::downgrade(&inner);
            tokio::task::spawn_local(async move {
                tokio::time::sleep(flow::CATALOG_PATIENCE).await;
                let Some(inner) = weak.upgrade() else { return };
                let mut slot = inner.hub.borrow_mut();
                if let Some(hub) = slot
                    .as_mut()
                    .filter(|h| h.catalog_loading == Some((next, revision)))
                {
                    hub.catalog_loading = None;
                    hub.error = Some(flow::CATALOG_FAILED.into());
                    drop(slot);
                    inner.listener.changed();
                }
            });
            inner.listener.changed();
            Ok(())
        })
        .await
    }
}

impl Inner {
    /// The dialog's `begin`: false when a request is already waiting.
    fn hub_begin(self: &Rc<Self>, action: Action, invite: String) -> Answer<bool> {
        let state = self.state()?;
        let mut slot = self.hub.borrow_mut();
        let hub = slot.get_or_insert_with(Hub::default);
        if hub.pending.is_some() || self.import_locked() {
            return Ok(false);
        }
        let next = hub.serial.wrapping_add(1);
        let request = match flow::begin(state, next, action) {
            Ok(request) => request,
            Err(message) => {
                hub.error = Some(message.into());
                drop(slot);
                self.listener.changed();
                return Err(message.into());
            }
        };
        hub.serial = next;
        hub.error = None;
        hub.finished = None;
        hub.invite = invite;
        hub.pending = Some(request);
        drop(slot);
        let weak = Rc::downgrade(self);
        tokio::task::spawn_local(async move {
            tokio::time::sleep(flow::PATIENCE).await;
            let Some(inner) = weak.upgrade() else { return };
            let mut slot = inner.hub.borrow_mut();
            if let Some(hub) = slot
                .as_mut()
                .filter(|h| h.pending.as_ref().is_some_and(|p| p.serial == next))
            {
                hub.pending = None;
                hub.error = Some(flow::UNCONFIRMED.into());
                drop(slot);
                inner.listener.changed();
            }
        });
        self.listener.changed();
        Ok(true)
    }

    fn hub_failed(&self, message: String) {
        if let Some(hub) = self.hub.borrow_mut().as_mut() {
            hub.error = Some(message);
        }
        self.listener.changed();
    }

    fn hub_error(&self) -> CoreError {
        self.hub
            .borrow()
            .as_ref()
            .and_then(|h| h.error.clone())
            .unwrap_or_default()
            .into()
    }

    /// The dialog's effect, run once per quiet frame of state writes.
    pub(super) fn observe_hub(&self) {
        let Ok(state) = self.state() else { return };
        let mut slot = self.hub.borrow_mut();
        let Some(hub) = slot.as_mut() else { return };
        if hub.pending.is_none() && hub.catalog_loading.is_none() {
            return;
        }
        let seen = flow::seen(&state.peek());
        if let Some(request) = hub.pending.clone() {
            match flow::outcome(&request, &seen, &hub.invite) {
                Outcome::Done => {
                    hub.pending = None;
                    hub.finished = Some(HubFinish::Joined);
                }
                Outcome::Rules => {
                    hub.pending = None;
                    hub.finished = Some(HubFinish::Rules);
                }
                Outcome::Failed(message) => {
                    hub.error = Some(message);
                    hub.pending = None;
                }
                Outcome::Waiting => {}
            }
        }
        if let Some((_, before)) = hub.catalog_loading {
            match flow::catalog_outcome(before, &seen) {
                Outcome::Done | Outcome::Rules => {
                    hub.catalog_loading = None;
                    hub.catalog_loaded = true;
                }
                Outcome::Failed(message) => {
                    hub.catalog_loading = None;
                    hub.error = Some(message);
                }
                Outcome::Waiting => {}
            }
        }
    }
}

fn guild_hub(s: &AppState, hub: &Hub, filter: &str) -> GuildHub {
    GuildHub {
        ready: s.server_session() == crate::state::ServerSession::Live,
        may_create: flow::may_create(s),
        busy: hub.pending.is_some(),
        error: hub.error.clone(),
        finished: hub.finished,
        catalog: flow::available(s, filter)
            .into_iter()
            .map(|g| CatalogEntry {
                id: g.id.to_string(),
                name: g.name,
                icon: g.icon,
                member_count: g.member_count,
            })
            .collect(),
        catalog_loading: hub.catalog_loading.is_some(),
        catalog_loaded: hub.catalog_loaded,
        has_more: s.catalog.len() < s.catalog_total as usize,
        name_max_chars: 64,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_catalog_leaves_out_joined_guilds_and_filters_by_name() {
        let mut s = AppState::empty();
        let (joined, other) = (Id::from_u128(1), Id::from_u128(2));
        s.guilds.push(
            serde_json::from_value(serde_json::json!({
                "id": joined, "name": "Mine", "owner_pubkey": "x"
            }))
            .unwrap(),
        );
        for (id, name) in [(joined, "Mine"), (other, "Book Club")] {
            s.catalog.push(crate::protocol::GuildSummary {
                id,
                name: name.into(),
                icon: None,
                member_count: 3,
            });
        }
        s.catalog_total = 5;
        let hub = guild_hub(&s, &Hub::default(), "book");
        assert_eq!(hub.catalog.len(), 1);
        assert_eq!(hub.catalog[0].name, "Book Club");
        assert!(hub.has_more && !hub.ready && !hub.busy);
        assert!(guild_hub(&s, &Hub::default(), "chess").catalog.is_empty());
    }
}
