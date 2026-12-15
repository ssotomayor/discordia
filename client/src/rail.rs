//! What the guild rail decides, apart from drawing it: other servers' probes, a
//! switch's stages and cost, the DM home button, and what a guild's menu offers.

use crate::known_servers::{self, KnownServer};
use crate::net::Reach;
use crate::protocol::{ClientMessage, Guild, Id, Permission};
use crate::settings::ClientSettings;
use crate::state::{AppState, GatewayTx};
use crate::store::{Store, prelude::*};

#[derive(Debug, Clone, PartialEq)]
pub enum Probe {
    Checking,
    Done(Reach),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Stage {
    /// Asking the server before anything here is torn down.
    Checking,
    /// A call or a hosted server would be lost; the person decides.
    Confirm,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Switch {
    pub server: KnownServer,
    pub guild: Option<Id>,
    pub voice_invite: Option<crate::state::PendingVoiceInvite>,
    pub(crate) stage: Stage,
}

#[cfg(test)]
impl Switch {
    pub(crate) fn to(server: KnownServer) -> Self {
        Switch {
            server,
            guild: None,
            voice_invite: None,
            stage: Stage::Checking,
        }
    }
}

pub(crate) fn learn_name(mut known: Store<Vec<KnownServer>>, key: &str, answer: &Reach) {
    let Reach::Up { name: Some(name) } = answer else {
        return;
    };
    let stale = known
        .peek()
        .iter()
        .any(|s| s.key() == key && s.name.as_ref() != Some(name));
    if stale {
        let mut list = known.write();
        if let Some(server) = list.iter_mut().find(|s| s.key() == key) {
            server.name = Some(name.clone());
        }
        known_servers::save(&list);
    }
}

/// Whether a known server is probed when a session starts: the one we are on only
/// while it has no name to learn.
pub(crate) fn probe_at_start(server: &KnownServer, here: &str) -> bool {
    let named =
        server.name.is_some() || !matches!(server.mode, crate::state::SessionMode::ByCode { .. });
    server.key() != here || !named
}

/// What switching away would end, said before it does.
pub(crate) struct Cost {
    pub call: Option<String>,
    pub hosting: Option<usize>,
}

pub(crate) fn cost_of(s: &AppState) -> Cost {
    let call = s
        .voice
        .channel_id()
        .or(s.voice.joining_channel_id())
        .map(|id| {
            s.channels
                .iter()
                .find(|c| c.id == id)
                .map(|c| c.name.clone())
                .unwrap_or_else(|| "voice".into())
        });
    let hosting = s.host_info.is_some().then(|| others_connected(s));
    Cost { call, hosting }
}

pub(crate) fn others_connected(s: &AppState) -> usize {
    let me = s.self_user.as_ref().map(|u| u.pubkey.as_str());
    let mut online: Vec<&str> = s
        .members
        .iter()
        .filter(|m| m.online && Some(m.user.pubkey.as_str()) != me)
        .map(|m| m.user.pubkey.as_str())
        .collect();
    online.sort_unstable();
    online.dedup();
    online.len()
}

/// Where a switch goes once its server has answered.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Verdict {
    /// Not answering: the person stays, told why.
    Down,
    /// Something here would be lost; the person decides.
    Confirm,
    Go,
}

pub(crate) fn probed(mut state: Store<AppState>, server: &KnownServer, answer: &Reach) -> Verdict {
    if let Reach::Down(why) = answer {
        state.write().error_toast = Some(format!(
            "{} isn't answering ({why}). You're still here.",
            server.label()
        ));
        return Verdict::Down;
    }
    let cost = cost_of(&state.peek());
    if cost.call.is_some() || cost.hosting.is_some() {
        Verdict::Confirm
    } else {
        Verdict::Go
    }
}

/// The DM home button. A phone shows the preferred conversation's page; a wider
/// screen keeps a DM already open and reads the one it opens.
pub(crate) fn open_dm_home(s: &mut AppState, phone: bool) {
    crate::channel_selection::remember_current(s);
    s.dm_mode = true;
    if phone {
        s.selected_channel = s.preferred_dm().map(|dm| dm.channel_id);
        return;
    }
    let on_dm = s
        .selected_channel
        .map(|cid| s.dm_of(cid).is_some())
        .unwrap_or(false);
    if !on_dm {
        let first = s.preferred_dm().map(|dm| dm.channel_id);
        s.selected_channel = first;
        if let Some(cid) = first {
            s.mark_dm_read(cid);
        }
    }
}

/// Saved order first, then the ones I own.
pub(crate) fn rail_order(s: &AppState, order: &[Id]) -> Vec<Guild> {
    let mut v = s.guilds.clone();
    v.sort_by_key(|g| {
        (
            order
                .iter()
                .position(|id| *id == g.id)
                .unwrap_or(usize::MAX),
            !s.is_owner(g.id),
        )
    });
    v
}

pub fn can_invite(state: &AppState, guild_id: Id) -> bool {
    state.can(guild_id, Permission::CreateInvite) || state.can(guild_id, Permission::ManageGuild)
}

/// What a guild's menu offers; the server checks each again (trap 5).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(crate) struct GuildPowers {
    pub is_owner: bool,
    pub manage_guild: bool,
    pub invite: bool,
    pub manage_roles: bool,
    pub manage_channels: bool,
    /// Owned by the server, not a person.
    pub is_system: bool,
    pub can_be_default: bool,
    pub is_default: bool,
    pub can_delete: bool,
}

pub(crate) fn guild_powers(s: &AppState, gid: Id) -> GuildPowers {
    let is_owner = s.is_owner(gid);
    let is_system = s
        .guilds
        .iter()
        .find(|g| g.id == gid)
        .map(|g| g.owner_pubkey.is_empty())
        .unwrap_or(false);
    let can_be_default = s.is_operator
        && s.guilds
            .iter()
            .any(|g| g.id == gid && g.visibility == crate::protocol::GuildVisibility::Public);
    let is_default = s.default_guild == Some(gid);
    GuildPowers {
        is_owner,
        manage_guild: s.can(gid, Permission::ManageGuild),
        invite: can_invite(s, gid),
        manage_roles: s.can(gid, Permission::ManageRoles),
        manage_channels: s.can(gid, Permission::ManageChannels),
        is_system,
        can_be_default,
        is_default,
        can_delete: is_owner && !is_default && (!is_system || s.default_guild.is_some()),
    }
}

/// `None` unsets it.
pub(crate) fn set_default_guild(mut state: Store<AppState>, gateway: &GatewayTx, next: Option<Id>) {
    state.write().default_guild = next;
    gateway.send(ClientMessage::SetDefaultGuild { guild_id: next });
}

/// Both halves, as `state::set_dm_muted` keeps a conversation's.
pub(crate) fn set_guild_muted(
    mut state: Store<AppState>,
    mut settings: Store<ClientSettings>,
    gid: Id,
    muted: bool,
) {
    state.write().set_guild_muted(gid, muted);
    let mut next = settings.read().clone();
    next.set_muted_guild(gid, muted);
    settings.set(next.clone());
    crate::settings::save(&next);
}

pub(crate) fn accept_rules(mut state: Store<AppState>, gateway: &GatewayTx) {
    let Some(p) = state.read().rules_prompt.clone() else {
        return;
    };
    gateway.send(p.accept());
    state.write().rules_prompt = None;
}

// The nearer workspace override must yield to the app's personal theme outside guilds.
pub(crate) fn guild_accent_to_apply(
    dm_mode: bool,
    keep_my_accent: bool,
    guild_accent: Option<String>,
) -> Option<String> {
    if dm_mode || keep_my_accent {
        return None;
    }
    guild_accent
}

/// The live event's badge has room for this many characters.
pub(crate) const LIVE_NAME_CHARS: usize = 24;

pub(crate) fn shortened(text: &str, chars: usize) -> String {
    if text.chars().count() <= chars {
        return text.to_string();
    }
    let cut: String = text.chars().take(chars.saturating_sub(1)).collect();
    format!("{}…", cut.trim_end())
}

/// This device's copy of another server's picture.
pub(crate) fn cached_icon(root: &std::path::Path, image: &str) -> Option<String> {
    match image.strip_prefix("media:") {
        // A disconnected server's cache miss must not fetch from the current server.
        Some(address) => crate::emoji::load_cached_in(root, address),
        None => Some(image.to_owned()),
    }
}

/// Add a server: an address as typed, else the rendezvous in the list that knows the code.
#[cfg(feature = "ffi")]
pub(crate) async fn added_server(
    rendezvous: &[String],
    typed: &str,
) -> Result<crate::state::SessionMode, &'static str> {
    if let Some(mode) = address_mode(typed) {
        return Ok(mode);
    }
    match crate::net::find_code(rendezvous, typed).await {
        Some(rendezvous_url) => Ok(crate::state::SessionMode::ByCode {
            rendezvous_url,
            code: typed.to_string(),
        }),
        None => Err(
            "No rendezvous in your list knows that code. Check it, or add the rendezvous your friend publishes on from the home screen.",
        ),
    }
}

/// An address is anything with a scheme; everything else is a code or a name.
#[cfg(any(feature = "ffi", test))]
fn address_mode(typed: &str) -> Option<crate::state::SessionMode> {
    typed
        .contains("://")
        .then(|| crate::state::SessionMode::Remote {
            server_url: typed.to_string(),
        })
}

/// Every saved server but the connected one, in saved order: each is one tile.
#[cfg(feature = "ui")]
pub(crate) fn other_servers(known: &[KnownServer], current: Option<&str>) -> Vec<KnownServer> {
    known
        .iter()
        .filter(|s| Some(s.key().as_str()) != current)
        .cloned()
        .collect()
}

/// The few letters a server chip or tile has room for: a bracketed tag if
/// the name has one, else initials, else the start of a single word.
#[cfg(feature = "ui")]
pub(crate) fn chip_name(label: &str) -> String {
    if let Some(tag) = label
        .split_once('[')
        .and_then(|(_, rest)| rest.split_once(']'))
        .map(|(tag, _)| tag.trim())
        .filter(|tag| !tag.is_empty())
    {
        return tag.chars().take(4).collect::<String>().to_uppercase();
    }
    let words: Vec<&str> = label
        .split(|c: char| !c.is_alphanumeric())
        .filter(|w| !w.is_empty())
        .collect();
    match words.as_slice() {
        [] => "?".into(),
        [one] => one.chars().take(3).collect::<String>().to_uppercase(),
        many => many
            .iter()
            .filter_map(|w| w.chars().next())
            .take(3)
            .collect::<String>()
            .to_uppercase(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_scheme_makes_an_address() {
        assert!(address_mode("quic://abc@1.2.3.4:9001").is_some());
        assert!(address_mode("wss://chat.example").is_some());
        assert!(address_mode("Friday Game Night").is_none());
        assert!(address_mode("purple-fox-42").is_none());
    }

    #[cfg(feature = "ui")]
    #[test]
    fn the_rail_lists_every_saved_server_but_the_connected_one_in_order() {
        let server = |code: &str| {
            KnownServer::new(crate::state::SessionMode::ByCode {
                rendezvous_url: "ws://r".into(),
                code: code.into(),
            })
        };
        let known = vec![server("a"), server("b"), server("c")];
        let here = known[1].key();
        let keys: Vec<_> = other_servers(&known, Some(&here))
            .iter()
            .map(KnownServer::key)
            .collect();
        assert_eq!(keys, [known[0].key(), known[2].key()]);
        assert_eq!(other_servers(&known, None).len(), 3);
    }

    #[cfg(feature = "ui")]
    #[test]
    fn a_chip_prefers_a_tag_then_initials() {
        assert_eq!(chip_name("[LPW] - Locos Por Warzone"), "LPW");
        assert_eq!(chip_name("Purple Fox Lounge"), "PFL");
        assert_eq!(chip_name("discordia"), "DIS");
        assert_eq!(chip_name("[]"), "?");
        assert_eq!(chip_name("Ñandú Club"), "ÑC");
    }
}
