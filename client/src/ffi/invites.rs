//! Guild invites (`InviteDialog`, the Access tab's Rotate) and voice invitations
//! by DM (`VoiceInviteDialog`, `VoiceInviteCardRow`).

use std::collections::HashSet;

use super::*;
use crate::protocol::GuildVisibility;
use crate::voice_invites::{self, Follow};

const NOT_AN_INVITATION: &str = "That message is not a voice invitation.";
const NOT_QUEUED: &str = "Could not queue the invitation. Try again.";
const NO_CONNECTION: &str = "Could not start the server connection.";

/// The voice invitation dialog open now: its channel and who was queued from it.
pub(super) type VoiceInviteSlot = RefCell<Option<(Id, HashSet<String>, bool)>>;

#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct GuildInvite {
    pub guild_id: String,
    pub guild_name: String,
    /// The guild's standing code; `None` while it is fetched.
    pub code: Option<String>,
    /// What a friend adds as a server, best first; empty when only this machine reaches it.
    pub addresses: Vec<String>,
    /// With no address: the hint says to turn on direct connections (a self-hosted
    /// server) rather than to ask the operator.
    pub self_hosted: bool,
    /// A public guild can also be found under Explore.
    pub public: bool,
    /// "Copy invite message": both steps, once there are an address and a code.
    pub message: Option<String>,
    /// Create Invite or Manage Guild (`rail::can_invite`): the menu offers Invite.
    pub can_invite: bool,
    /// Manage Guild: the Access tab offers Rotate.
    pub can_rotate: bool,
}

/// A voice invitation's card on a message row.
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct VoiceInviteCard {
    pub guild_id: String,
    pub channel_id: String,
    /// The guild's name as sent, or "Community".
    pub guild_name: String,
    /// The channel's name as sent, or "Voice channel".
    pub channel_name: String,
    /// The server address the invitation carries, for someone not on it.
    pub server: Option<String>,
    pub expires_at_millis: Option<i64>,
    /// My call in that channel is up (its room connected): "Connected" instead of Join.
    pub connected: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct InviteCandidate {
    pub pubkey: String,
    pub name: String,
    pub discriminator: String,
    pub avatar: Option<String>,
    /// An invitation can be written for them now (access, address and code allowing).
    pub can_send: bool,
    /// Sent from this dialog: the row offers Open DM instead.
    pub queued: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct VoiceInviteDialog {
    /// False once the channel is gone or I left it: "This voice channel is no longer available."
    pub available: bool,
    pub channel_name: String,
    /// The channel has access rules: "Only members with access to this channel are shown."
    pub restricted: bool,
    /// Contacts, DMs and the guild's members who may be invited, by name, matching the query.
    pub people: Vec<InviteCandidate>,
    pub address: Option<String>,
    pub code: Option<String>,
    /// No public address: people outside the guild cannot be invited.
    pub needs_address: bool,
    /// "Fetching the invite code…".
    pub fetching_code: bool,
    pub any_queued: bool,
    /// The last send was refused: "Could not queue the invitation. Try again."
    pub error: bool,
}

#[uniffi::export]
impl Core {
    /// The invite dialog's opening: asks for the guild's standing code.
    pub async fn open_guild_invite(&self, guild_id: String) -> Answer<()> {
        let guild = id(&guild_id)?;
        self.run(move |inner| async move {
            crate::invites::request(&inner.gateway()?, guild);
            Ok(())
        })
        .await
    }

    pub async fn guild_invite(&self, guild_id: String) -> Answer<GuildInvite> {
        let guild = id(&guild_id)?;
        self.run(move |inner| async move {
            let mode = inner.mode();
            let state = inner.state()?;
            Ok(guild_invite(&state.read(), guild, mode.as_ref()))
        })
        .await
    }

    /// Rotate: the old code stops working at once, not with Save.
    pub async fn rotate_invite(&self, guild_id: String) -> Answer<()> {
        let guild = id(&guild_id)?;
        self.run(move |inner| async move {
            crate::invites::rotate(&inner.gateway()?, guild);
            Ok(())
        })
        .await
    }

    /// The voice invitation dialog's opening: a fresh code that lives as long as an
    /// invitation, and nobody queued yet.
    pub async fn open_voice_invite(&self, channel_id: String) -> Answer<()> {
        let channel = id(&channel_id)?;
        self.run(move |inner| async move {
            let (state, gateway) = (inner.state()?, inner.gateway()?);
            voice_invites::request_code(state, &gateway, channel);
            *inner.voice_invite.borrow_mut() = Some((channel, HashSet::new(), false));
            Ok(())
        })
        .await
    }

    pub async fn voice_invite_dialog(
        &self,
        channel_id: String,
        query: String,
    ) -> Answer<VoiceInviteDialog> {
        let channel = id(&channel_id)?;
        self.run(move |inner| async move {
            let mode = inner.mode();
            let state = inner.state()?;
            let slot = inner.voice_invite.borrow();
            let (queued, error) = match slot.as_ref() {
                Some((open, queued, error)) if *open == channel => (queued.clone(), *error),
                _ => (HashSet::new(), false),
            };
            Ok(voice_invite_dialog(
                &state.read(),
                channel,
                mode.as_ref(),
                &query,
                &queued,
                error,
            ))
        })
        .await
    }

    /// "Invite": one DM per person per dialog; the DM itself is the account's to deliver.
    pub async fn send_voice_invite(&self, channel_id: String, pubkey: String) -> Answer<()> {
        let channel = id(&channel_id)?;
        self.run(move |inner| async move {
            let mode = inner.mode().ok_or(NO_SESSION)?;
            let account = inner.account()?;
            let state = account.state();
            let mut slot = inner.voice_invite.borrow_mut();
            let entry = slot.get_or_insert_with(|| (channel, HashSet::new(), false));
            if entry.0 != channel {
                *entry = (channel, HashSet::new(), false);
            }
            if entry.1.contains(&pubkey) {
                return Ok(());
            }
            let s = state.read();
            let address = voice_invites::dialog_address(&s, &mode);
            let code = s
                .channels
                .iter()
                .find(|c| c.id == channel)
                .and_then(|c| s.invites.get(&c.guild_id).cloned());
            let sent = voice_invites::send(
                &s,
                account.nostr(),
                channel,
                &pubkey,
                address.as_deref(),
                code.as_deref(),
            );
            drop(s);
            match sent {
                Some(true) => {
                    entry.1.insert(pubkey);
                    entry.2 = false;
                }
                Some(false) => {
                    entry.2 = true;
                    inner.listener.changed();
                    return Err(NOT_QUEUED.into());
                }
                None => {}
            }
            inner.listener.changed();
            Ok(())
        })
        .await
    }

    /// A card's "Join voice channel": here, after joining its guild, or on its server
    /// (the rail's switch in a session, a connect from Home).
    pub async fn follow_voice_invite(&self, message_id: String) -> Answer<()> {
        let message = id(&message_id)?;
        self.run(move |inner| async move {
            let (_, content) = inner.held(message, |m| m.content.clone())?;
            let invite = crate::features::parse_voice_invite(&content).ok_or(NOT_AN_INVITATION)?;
            let mode = inner.mode();
            let state = inner.state()?;
            match voice_invites::follow(state, mode.as_ref(), crate::known_servers::load, &invite)?
            {
                Follow::Here => {}
                Follow::Join(message) => {
                    if let Some(message) = message {
                        inner.gateway_or_home().send(message);
                    }
                }
                Follow::Switch(server, pending) => {
                    if inner.session.borrow().is_some() {
                        inner.ask_switch(server, Some(pending.guild_id), Some(pending));
                    } else {
                        let sent = inner.account()?.voice_invites().0.send((server, pending));
                        sent.map_err(|_| CoreError::from(NO_CONNECTION))?;
                    }
                }
            }
            Ok(())
        })
        .await
    }
}

impl Inner {
    fn mode(&self) -> Option<SessionMode> {
        self.session
            .borrow()
            .as_ref()
            .map(|live| live.params().mode.clone())
    }
}

pub(crate) fn guild_invite(s: &AppState, guild: Id, mode: Option<&SessionMode>) -> GuildInvite {
    let found = s.guilds.iter().find(|g| g.id == guild);
    let name = found.map(|g| g.name.clone()).unwrap_or_default();
    let code = s.invites.get(&guild).cloned();
    let addresses = mode
        .map(|m| {
            crate::invites::server_addresses(m, s.host_info.as_ref(), s.resolved_share.as_deref())
        })
        .unwrap_or_default();
    GuildInvite {
        guild_id: guild.to_string(),
        message: crate::invites::message(&name, addresses.first(), code.as_ref()),
        guild_name: name,
        code,
        self_hosted: matches!(mode, Some(SessionMode::SelfHost { .. })),
        public: found.is_some_and(|g| g.visibility == GuildVisibility::Public),
        addresses,
        can_invite: crate::rail::can_invite(s, guild),
        can_rotate: s.can(guild, crate::protocol::Permission::ManageGuild),
    }
}

pub(crate) fn voice_invite_card(
    s: &AppState,
    invite: &crate::features::VoiceInviteInfo,
) -> VoiceInviteCard {
    let titled = |name: &str, fallback: &str| {
        if name.is_empty() {
            crate::i18n::text(fallback, &[])
        } else {
            name.to_string()
        }
    };
    VoiceInviteCard {
        guild_id: invite.guild_id.to_string(),
        channel_id: invite.channel_id.to_string(),
        guild_name: titled(&invite.guild_name, "Community"),
        channel_name: titled(&invite.channel_name, "Voice channel"),
        server: invite.server.clone(),
        expires_at_millis: invite.expires_at.map(|at| at.saturating_mul(1000)),
        connected: s.connected_voice_channel() == Some(invite.channel_id),
    }
}

pub(crate) fn voice_invite_dialog(
    s: &AppState,
    channel_id: Id,
    mode: Option<&SessionMode>,
    query: &str,
    queued: &HashSet<String>,
    error: bool,
) -> VoiceInviteDialog {
    let channel = s
        .channels
        .iter()
        .find(|c| c.id == channel_id)
        .filter(|c| voice_invites::can_invite_to(s, c));
    let (Some(channel), Some(mode)) = (channel, mode) else {
        return VoiceInviteDialog {
            available: false,
            channel_name: String::new(),
            restricted: false,
            people: Vec::new(),
            address: None,
            code: None,
            needs_address: false,
            fetching_code: false,
            any_queued: !queued.is_empty(),
            error,
        };
    };
    let address = voice_invites::dialog_address(s, mode);
    let code = s.invites.get(&channel.guild_id).cloned();
    let people = voice_invites::recipients(s, channel, query)
        .into_iter()
        .map(|(pubkey, name)| InviteCandidate {
            can_send: voice_invites::invitation(
                s,
                channel,
                &pubkey,
                address.as_deref(),
                code.as_deref(),
            )
            .is_some(),
            queued: queued.contains(&pubkey),
            discriminator: crate::identity::discriminator(&pubkey).to_string(),
            avatar: project::picture(s, &pubkey, false, false),
            name,
            pubkey,
        })
        .collect();
    VoiceInviteDialog {
        available: true,
        channel_name: channel.name.clone(),
        restricted: channel.access.is_some(),
        people,
        needs_address: address.is_none(),
        fetching_code: address.is_some()
            && code.is_none()
            && crate::rail::can_invite(s, channel.guild_id),
        address,
        code,
        any_queued: !queued.is_empty(),
        error,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_dialog_lists_who_may_be_invited_and_the_card_reads_its_link() {
        let (mut s, channel) = crate::voice_invites::tests::fixture();
        let mode = SessionMode::Remote {
            server_url: "ws://127.0.0.1:9".into(),
        };
        let none = HashSet::new();
        let dialog = voice_invite_dialog(&s, channel.id, Some(&mode), "", &none, false);
        assert!(dialog.available && dialog.needs_address && !dialog.fetching_code);
        let names: Vec<_> = dialog.people.iter().map(|p| p.name.as_str()).collect();
        assert_eq!(names, ["Alice", "Owner"], "never me, never a bot");
        assert!(dialog.people.iter().all(|p| p.can_send && !p.queued));
        let queued = HashSet::from(["alice".to_string()]);
        let dialog = voice_invite_dialog(&s, channel.id, Some(&mode), "ali", &queued, false);
        assert_eq!(dialog.people.len(), 1);
        assert!(dialog.people[0].queued && dialog.any_queued);
        assert!(!voice_invite_dialog(&s, channel.id, None, "", &none, false).available);

        let text = crate::voice_invites::invitation(&s, &channel, "alice", None, None).unwrap();
        let link = crate::features::parse_voice_invite(&text).unwrap();
        let card = voice_invite_card(&s, &link);
        assert_eq!(
            (card.guild_name.as_str(), card.channel_name.as_str()),
            ("Community", "Lounge")
        );
        assert!(card.expires_at_millis.is_some());
        s.voice.force_channel(None);
        assert!(!voice_invite_card(&s, &link).connected);

        let invite = guild_invite(&s, channel.guild_id, Some(&mode));
        assert!(
            invite.addresses.is_empty(),
            "a loopback address is never offered"
        );
        assert!(invite.code.is_none() && invite.message.is_none());
        s.invites.insert(channel.guild_id, "abc".into());
        let remote = SessionMode::Remote {
            server_url: "wss://example.com".into(),
        };
        let invite = guild_invite(&s, channel.guild_id, Some(&remote));
        assert!(invite.message.as_deref().is_some_and(|m| m.contains("abc")));
    }
}
