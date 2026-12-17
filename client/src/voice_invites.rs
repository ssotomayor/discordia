use std::collections::HashSet;

use crate::known_servers::KnownServer;
use crate::nostr::service::{NostrCmd, NostrTx};
use crate::protocol::{Channel, ChannelKind, ClientMessage, Id, Permission};
use crate::state::{AppState, GatewayTx, PendingVoiceInvite, ServerSession, SessionMode};
use crate::store::{Store, prelude::*};

pub(crate) use crate::features::{INVITE_LIFETIME_SECS, VoiceInviteInfo};

#[derive(Clone)]
pub(crate) struct VoiceInviteConnector(
    pub tokio::sync::mpsc::UnboundedSender<(KnownServer, PendingVoiceInvite)>,
);

pub(crate) fn prepare_home_invite(
    state: &mut AppState,
    invite: crate::state::PendingVoiceInvite,
) -> bool {
    if state.server_session() != ServerSession::Absent
        || state.dm_call.is_some()
        || invite
            .expires_at
            .is_some_and(|expires| chrono::Utc::now().timestamp() >= expires)
    {
        return false;
    }
    state.prepare_server_switch(Some(invite.guild_id), Some(invite));
    true
}

pub(crate) fn can_invite_to(state: &AppState, channel: &Channel) -> bool {
    state.server_session() == ServerSession::Live
        && channel.kind == ChannelKind::Voice
        && state.voice.channel_id() == Some(channel.id)
        && state.self_user.as_ref().is_some_and(|user| {
            state
                .members
                .iter()
                .any(|m| m.guild_id == channel.guild_id && m.user.pubkey == user.pubkey && !m.bot)
        })
}

pub(crate) fn eligible(state: &AppState, channel: &Channel, peer: &str) -> bool {
    if !can_invite_to(state, channel)
        || state.self_user.as_ref().is_some_and(|u| u.pubkey == peer)
        || state.mutes.contains(peer)
        || state.members.iter().any(|m| m.user.pubkey == peer && m.bot)
    {
        return false;
    }
    let member = state
        .members
        .iter()
        .find(|m| m.guild_id == channel.guild_id && m.user.pubkey == peer && !m.bot);
    let Some(member) = member else {
        return channel.access.is_none() && crate::rail::can_invite(state, channel.guild_id);
    };
    let Some(access) = &channel.access else {
        return true;
    };
    let level = state.leveling_of(channel.guild_id).level_at(member.xp);
    access.admits(peer, &member.roles, level)
        || state
            .guilds
            .iter()
            .any(|g| g.id == channel.guild_id && g.owner_pubkey == peer)
        || state.roles_of(channel.guild_id).iter().any(|role| {
            member.roles.contains(&role.id)
                && role.permissions.contains(&Permission::ManageChannels)
        })
}

pub(crate) fn recipients(
    state: &AppState,
    channel: &Channel,
    query: &str,
) -> Vec<(String, String)> {
    let mut seen = HashSet::new();
    let query = query.trim().to_lowercase();
    let mut peers: Vec<_> = state
        .contacts
        .contacts
        .iter()
        .map(|c| c.pubkey.as_str())
        .chain(state.dms.iter().map(|dm| dm.other_pubkey.as_str()))
        .chain(
            state
                .members_of(channel.guild_id)
                .into_iter()
                .map(|m| m.user.pubkey.as_str()),
        )
        .filter(|pk| seen.insert((*pk).to_owned()) && eligible(state, channel, pk))
        .map(|pk| (pk.to_owned(), state.display_name(pk)))
        .filter(|(pk, name)| {
            query.is_empty() || name.to_lowercase().contains(&query) || pk.contains(&query)
        })
        .collect();
    peers.sort_by(|a, b| {
        a.1.to_lowercase()
            .cmp(&b.1.to_lowercase())
            .then_with(|| a.0.cmp(&b.0))
    });
    peers
}

pub(crate) fn invitation(
    state: &AppState,
    channel: &Channel,
    peer: &str,
    address: Option<&str>,
    code: Option<&str>,
) -> Option<String> {
    if !eligible(state, channel, peer) {
        return None;
    }
    let guild = state.guilds.iter().find(|g| g.id == channel.guild_id)?;
    let mut url = url::Url::parse(&format!(
        "{}://voice/{}/{}",
        crate::features::voice_invite_link::SCHEME,
        channel.guild_id,
        channel.id
    ))
    .ok()?;
    {
        let mut pairs = url.query_pairs_mut();
        pairs.append_pair("g", &guild.name);
        pairs.append_pair("c", &channel.name);
        pairs.append_pair(
            "exp",
            &(chrono::Utc::now().timestamp() + INVITE_LIFETIME_SECS as i64).to_string(),
        );
        if let Some(srv) = address {
            pairs.append_pair("server", srv);
        }
        if let Some(c) = code {
            pairs.append_pair("code", c);
        }
    }
    let uri = url.as_str();
    if state
        .members_of(channel.guild_id)
        .into_iter()
        .any(|m| m.user.pubkey == peer)
    {
        Some(format!(
            "{}\n{uri}",
            crate::i18n::text(
                "You're invited to voice channel {0} in {1} on Discordia.\nOpen {1}, then select voice channel {0}.",
                &[channel.name.clone(), guild.name.clone()],
            )
        ))
    } else {
        Some(format!(
            "{}\n{uri}",
            crate::i18n::text(
                "You're invited to voice channel {0} in {1} on Discordia.\n1. Add the server: {2}\n2. Join the community with invite code: {3}\n3. Select voice channel: {0}",
                &[
                    channel.name.clone(),
                    guild.name.clone(),
                    address?.to_owned(),
                    code?.to_owned(),
                ],
            )
        ))
    }
}

#[derive(Debug, PartialEq)]
pub(crate) enum InviteRoute {
    Current,
    Switch(crate::known_servers::KnownServer),
    Unavailable,
}

pub(crate) fn invite_route(
    state: &AppState,
    current: Option<&SessionMode>,
    known: &[crate::known_servers::KnownServer],
    invite: &VoiceInviteInfo,
) -> InviteRoute {
    if state.server_session() == ServerSession::Live
        && state.guilds.iter().any(|g| g.id == invite.guild_id)
    {
        return InviteRoute::Current;
    }
    let current_key = current.map(crate::known_servers::server_key);
    let current_matches = current.is_some_and(|mode| {
        matches!(mode, SessionMode::Remote { server_url } if invite.server.as_ref() == Some(server_url))
            || crate::invites::server_addresses(
                mode,
                state.host_info.as_ref(),
                state.resolved_share.as_deref(),
            )
            .iter()
            .any(|address| Some(address) == invite.server.as_ref())
    });
    let target = known
        .iter()
        .find(|server| server.guilds.iter().any(|g| g.id == invite.guild_id))
        .or_else(|| {
            known.iter().find(|server| {
                matches!(&server.mode, SessionMode::Remote { server_url } if invite.server.as_ref() == Some(server_url))
            })
        });
    if current_matches || target.is_some_and(|server| Some(server.key()) == current_key) {
        return if state.server_session() == ServerSession::Live && invite.code.is_some() {
            InviteRoute::Current
        } else {
            InviteRoute::Unavailable
        };
    }
    if let Some(target) = target {
        return InviteRoute::Switch(target.clone());
    }
    if let Some(address) = &invite.server
        && (crate::protocol::parse_quic_share(address).is_some()
            || url::Url::parse(address).is_ok_and(|url| matches!(url.scheme(), "ws" | "wss")))
    {
        return InviteRoute::Switch(crate::known_servers::KnownServer::new(
            SessionMode::Remote {
                server_url: address.clone(),
            },
        ));
    }
    InviteRoute::Unavailable
}

/// The account's end of `VoiceInviteConnector`: a card followed outside a session connects.
pub(crate) async fn receive(
    mut state: Store<AppState>,
    mut receiver: tokio::sync::mpsc::UnboundedReceiver<(KnownServer, PendingVoiceInvite)>,
    mut connect: impl FnMut(SessionMode),
) {
    while let Some((server, invite)) = receiver.recv().await {
        if prepare_home_invite(&mut state.write(), invite) {
            connect(server.mode);
        } else {
            state.write().error_toast = Some(crate::i18n::text(
                "Could not start the server connection.",
                &[],
            ));
        }
    }
}

/// What following a card asks of its caller.
#[derive(Debug)]
pub(crate) enum Follow {
    /// Already connected to that channel.
    Here,
    /// On this server: the join, or the invite code first.
    Join(Option<ClientMessage>),
    Switch(KnownServer, PendingVoiceInvite),
}

/// A card's "Join voice channel"; an error is the toast it shows.
pub(crate) fn follow(
    mut state: Store<AppState>,
    current: Option<&SessionMode>,
    known: impl FnOnce() -> Vec<KnownServer>,
    invite: &VoiceInviteInfo,
) -> Result<Follow, String> {
    if invite
        .expires_at
        .is_some_and(|expires| chrono::Utc::now().timestamp() >= expires)
    {
        return Err(crate::i18n::text("This invitation has expired.", &[]));
    }
    if state.peek().dm_call.is_some() {
        return Err(crate::i18n::text(
            "End your DM call before joining a voice channel.",
            &[],
        ));
    }
    let route = {
        let s = state.peek();
        if s.connected_voice_channel() == Some(invite.channel_id) {
            return Ok(Follow::Here);
        }
        invite_route(&s, current, &known(), invite)
    };
    let pending = PendingVoiceInvite {
        guild_id: invite.guild_id,
        channel_id: invite.channel_id,
        code: invite.code.clone(),
        expires_at: invite.expires_at,
    };
    match route {
        InviteRoute::Current => Ok(Follow::Join(state.write().follow_voice_invite(pending))),
        InviteRoute::Switch(server) => Ok(Follow::Switch(server, pending)),
        InviteRoute::Unavailable => Err(crate::i18n::text(
            "Server connection details are missing from this invitation.",
            &[],
        )),
    }
}

/// The dialog's opening: a fresh code that lives as long as the invitation.
pub(crate) fn request_code(mut state: Store<AppState>, gateway: &GatewayTx, channel_id: Id) {
    let guild = state
        .peek()
        .channels
        .iter()
        .find(|c| c.id == channel_id)
        .map(|c| c.guild_id);
    if let Some(guild_id) = guild.filter(|gid| crate::rail::can_invite(&state.peek(), *gid)) {
        state.write().invites.remove(&guild_id);
        gateway.send(ClientMessage::CreateInvite {
            guild_id,
            rotate: false,
            expires_in_secs: Some(INVITE_LIFETIME_SECS),
            max_uses: None,
        });
    }
}

/// The address an invitation carries: a dialable one before a bare code.
pub(crate) fn dialog_address(s: &AppState, mode: &SessionMode) -> Option<String> {
    let addresses =
        crate::invites::server_addresses(mode, s.host_info.as_ref(), s.resolved_share.as_deref());
    addresses
        .iter()
        .find(|a| a.contains("://"))
        .or_else(|| addresses.first())
        .cloned()
}

/// "Invite": rechecks access and queues one DM. `None` when nothing may be sent,
/// `Some(false)` when the DM service would not take it.
pub(crate) fn send(
    s: &AppState,
    nostr: &NostrTx,
    channel_id: Id,
    peer: &str,
    address: Option<&str>,
    code: Option<&str>,
) -> Option<bool> {
    let text = s
        .channels
        .iter()
        .find(|c| c.id == channel_id)
        .and_then(|c| invitation(s, c, peer, address, code))?;
    Some(nostr.try_send(NostrCmd::Send {
        peer: peer.to_string(),
        text,
        reply_to: None,
        emoji: vec![],
        replaces: None,
    }))
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::features::{is_expired_message, parse_voice_invite, strip_voice_invite};
    use crate::nostr::nip02::Contact;
    use crate::protocol::{ChannelAccess, Member, Role, User};
    use crate::state::ConnectionStatus;

    pub(crate) fn fixture() -> (AppState, Channel) {
        let mut state = AppState::empty();
        state.status = ConnectionStatus::Ready;
        state.self_user = Some(User {
            pubkey: "me".into(),
            username: "Me".into(),
        });
        let guild = Id::new_v4();
        state.guilds.push(
            serde_json::from_value(serde_json::json!({
                "id": guild, "name": "Community", "owner_pubkey": "owner"
            }))
            .unwrap(),
        );
        let channel: Channel = serde_json::from_value(serde_json::json!({
            "id": Id::new_v4(), "guild_id": guild, "name": "Lounge", "kind": "voice"
        }))
        .unwrap();
        state.channels.push(channel.clone());
        state.voice.force_channel(Some(channel.id));
        for (pk, name, bot) in [
            ("me", "Me", false),
            ("alice", "Alice", false),
            ("owner", "Owner", false),
            ("bot", "Bot", true),
        ] {
            state.members.push(Member {
                user: User {
                    pubkey: pk.into(),
                    username: name.into(),
                },
                guild_id: guild,
                online: true,
                mobile: false,
                bot,
                roles: vec![],
                xp: 0,
                look: Default::default(),
                agent: None,
                reads: None,
            });
        }
        (state, channel)
    }

    #[test]
    fn members_can_invite_existing_members_without_creating_a_guild_invite() {
        let (state, channel) = fixture();
        assert!(can_invite_to(&state, &channel));
        let text = invitation(&state, &channel, "alice", None, None).unwrap();
        assert!(text.contains("Lounge") && text.contains("Community"));
        assert!(
            invitation(
                &state,
                &channel,
                "outside",
                Some("quic://server"),
                Some("code")
            )
            .is_none()
        );
        assert!(!eligible(&state, &channel, "me"));
        assert!(!eligible(&state, &channel, "bot"));
    }

    #[test]
    fn outside_invitations_require_permission_and_a_complete_connection_message() {
        let (mut state, channel) = fixture();
        state.guilds[0].owner_pubkey = "me".into();
        assert!(invitation(&state, &channel, "outside", None, Some("code")).is_none());
        assert!(invitation(&state, &channel, "outside", Some("quic://server"), None).is_none());
        let text = invitation(
            &state,
            &channel,
            "outside",
            Some("quic://server"),
            Some("invite-code"),
        )
        .unwrap();
        for detail in ["Lounge", "Community", "quic://server", "invite-code"] {
            assert!(text.contains(detail), "missing {detail}");
        }
        state.guilds[0].owner_pubkey = "owner".into();
        assert!(
            invitation(
                &state,
                &channel,
                "outside",
                Some("quic://server"),
                Some("invite-code")
            )
            .is_none()
        );
    }

    #[test]
    fn a_locked_channel_names_what_it_asks_for_and_opens_on_any_of_it() {
        use crate::state::{EntryNeeds, Rank};
        let (mut state, mut channel) = fixture();
        let role = Id::new_v4();
        state.roles.insert(
            channel.guild_id,
            vec![
                serde_json::from_value(serde_json::json!({
                    "id": role, "guild_id": channel.guild_id, "name": "VIP", "permissions": []
                }))
                .unwrap(),
            ],
        );
        state.guilds[0].leveling.tiers = serde_json::from_value(serde_json::json!([
            {"xp": 10, "name": "Bronze"}, {"xp": 100, "name": "Gold"}
        ]))
        .unwrap();
        channel.access = Some(ChannelAccess {
            roles: vec![role],
            visible: true,
            min_level: Some(2),
            ..Default::default()
        });
        assert_eq!(
            state.entry_refusal(&channel),
            Some(EntryNeeds {
                roles: vec!["VIP".into()],
                rank: Some(Rank::Named("Gold".into())),
            })
        );
        assert!(eligible(&state, &channel, "owner"));
        assert!(!eligible(&state, &channel, "alice"));
        state.members[1].xp = 100;
        assert!(
            eligible(&state, &channel, "alice"),
            "Gold is enough without the role"
        );
        state.members[0].roles.push(role);
        assert_eq!(state.entry_refusal(&channel), None);
        state.members[0].roles.clear();
        state.guilds[0].leveling.tiers.clear();
        assert_eq!(
            state.entry_refusal(&channel).and_then(|n| n.rank),
            Some(Rank::Level(2)),
            "without ranks the number is a level"
        );
    }

    #[test]
    fn hidden_channels_only_offer_members_with_current_access() {
        let (mut state, mut channel) = fixture();
        channel.access = Some(ChannelAccess::default());
        assert!(!eligible(&state, &channel, "alice"));
        assert!(eligible(&state, &channel, "owner"));
        assert!(!eligible(&state, &channel, "outside"));
        channel.access.as_mut().unwrap().users.push("alice".into());
        assert!(eligible(&state, &channel, "alice"));
        channel.access.as_mut().unwrap().users.clear();
        let role = Id::new_v4();
        state.members[1].roles.push(role);
        channel.access.as_mut().unwrap().roles.push(role);
        assert!(eligible(&state, &channel, "alice"));
        channel.access.as_mut().unwrap().roles.clear();
        state.roles.insert(
            channel.guild_id,
            vec![Role {
                id: role,
                guild_id: channel.guild_id,
                name: "Moderator".into(),
                color: None,
                permissions: vec![Permission::ManageChannels],
                position: 0,
            }],
        );
        assert!(eligible(&state, &channel, "alice"));
        state.roles.clear();
        assert!(!eligible(&state, &channel, "alice"));
    }

    #[test]
    fn recipient_search_deduplicates_sources_and_uses_current_names() {
        let (mut state, channel) = fixture();
        state.contacts.contacts.push(Contact {
            pubkey: "alice".into(),
            petname: None,
            relay: None,
        });
        state.dms.push(crate::state::DmInfo {
            channel_id: Id::new_v4(),
            other_pubkey: "alice".into(),
        });
        assert_eq!(
            recipients(&state, &channel, "ALICE"),
            vec![("alice".into(), "Alice".into())]
        );
        state.note_name("alice", "Renamed".into(), 100);
        assert_eq!(
            recipients(&state, &channel, "renam"),
            vec![("alice".into(), "Renamed".into())]
        );
        state.mutes = state.mutes.with("alice");
        assert!(recipients(&state, &channel, "renam").is_empty());
    }

    #[test]
    fn stale_sessions_and_memberships_cannot_send_invitations() {
        let (mut state, channel) = fixture();
        state.status = ConnectionStatus::Disconnected;
        assert!(invitation(&state, &channel, "alice", None, None).is_none());
        state.status = ConnectionStatus::Ready;
        state.members.retain(|m| m.user.pubkey != "me");
        assert!(invitation(&state, &channel, "alice", None, None).is_none());
    }

    #[test]
    fn parse_and_strip_voice_invite_roundtrips() {
        let (state, channel) = fixture();
        let text = invitation(&state, &channel, "alice", None, None).unwrap();
        let parsed = parse_voice_invite(&text).expect("must parse voice invite");
        assert_eq!(parsed.guild_id, channel.guild_id);
        assert_eq!(parsed.channel_id, channel.id);
        assert_eq!(parsed.guild_name, "Community");
        assert_eq!(parsed.channel_name, "Lounge");
        assert!(parsed.server.is_none());
        assert!(parsed.code.is_none());

        let stripped = strip_voice_invite(&text);
        assert!(!stripped.contains("discordia://voice/"));
        assert!(stripped.contains("Lounge"));
        assert!(stripped.contains("Community"));
    }

    fn link(channel: &Channel) -> VoiceInviteInfo {
        VoiceInviteInfo {
            guild_id: channel.guild_id,
            channel_id: channel.id,
            guild_name: "Community".into(),
            channel_name: "Lounge".into(),
            server: Some("wss://inviting.example".into()),
            code: Some("invite-from-target".into()),
            expires_at: None,
        }
    }

    #[test]
    fn an_invite_code_routes_to_its_known_server_before_using_the_gateway() {
        let (mut state, channel) = fixture();
        state.guilds.clear();
        let current = SessionMode::Remote {
            server_url: "wss://other.example".into(),
        };
        let target = crate::known_servers::KnownServer::new(SessionMode::Remote {
            server_url: "wss://inviting.example".into(),
        });
        assert_eq!(
            invite_route(
                &state,
                Some(&current),
                std::slice::from_ref(&target),
                &link(&channel)
            ),
            InviteRoute::Switch(target)
        );
        assert!(state.voice_invite_on_ready.is_none());
        let mut invite = link(&channel);
        for address in [
            "wss://new.example",
            "quic://aabbcc@192.0.2.1:9000;[2001:db8::1]:9000",
        ] {
            invite.server = Some(address.into());
            assert_eq!(
                invite_route(&state, Some(&current), &[], &invite),
                InviteRoute::Switch(crate::known_servers::KnownServer::new(
                    SessionMode::Remote {
                        server_url: address.into(),
                    }
                ))
            );
        }
    }

    #[test]
    fn only_the_issuing_ready_server_can_use_a_code_without_switching() {
        let (mut state, channel) = fixture();
        state.guilds.clear();
        let current = SessionMode::Remote {
            server_url: "wss://inviting.example".into(),
        };
        let mut invite = link(&channel);
        assert_eq!(
            invite_route(&state, Some(&current), &[], &invite),
            InviteRoute::Current
        );
        state.status = ConnectionStatus::Reconnecting;
        assert_eq!(
            invite_route(&state, Some(&current), &[], &invite),
            InviteRoute::Unavailable
        );
        state.status = ConnectionStatus::Ready;
        invite.server = None;
        assert_eq!(
            invite_route(&state, Some(&current), &[], &invite),
            InviteRoute::Unavailable
        );
    }

    #[test]
    fn switching_then_ready_joins_the_community_before_the_requested_voice_channel() {
        let (mut state, channel) = fixture();
        let guild = state.guilds[0].clone();
        let pending = crate::state::PendingVoiceInvite {
            guild_id: channel.guild_id,
            channel_id: channel.id,
            code: Some("target-code".into()),
            expires_at: None,
        };
        state.prepare_server_switch(Some(guild.id), Some(pending));
        assert!(state.resume_voice_invite(None).is_none());
        state.status = ConnectionStatus::Ready;
        assert!(
            matches!(state.resume_voice_invite(None), Some(ClientMessage::JoinByInvite { code, .. }) if code == "target-code")
        );
        assert!(state.resume_voice_invite(Some(Id::new_v4())).is_none());
        assert!(state.voice_invite_on_ready.is_some());
        state.guilds.push(guild);
        state.channels.push(channel.clone());
        assert!(
            matches!(state.resume_voice_invite(Some(channel.guild_id)), Some(ClientMessage::JoinVoice { channel_id, .. }) if channel_id == channel.id)
        );
        assert_eq!(state.selected_guild, Some(channel.guild_id));
        assert_eq!(state.selected_channel, Some(channel.id));
        assert!(state.voice_invite_on_ready.is_none());
        assert!(state.resume_voice_invite(None).is_none());
    }

    #[test]
    fn existing_members_skip_the_code_and_disconnect_clears_the_pending_invite() {
        let (mut state, channel) = fixture();
        let pending = crate::state::PendingVoiceInvite {
            guild_id: channel.guild_id,
            channel_id: channel.id,
            code: Some("unused".into()),
            expires_at: None,
        };
        assert!(
            matches!(state.follow_voice_invite(pending.clone()), Some(ClientMessage::JoinVoice { channel_id, .. }) if channel_id == channel.id)
        );
        assert!(state.open_guild_on_ready.is_none());
        state.guilds.clear();
        assert!(matches!(
            state.follow_voice_invite(pending.clone()),
            Some(ClientMessage::JoinByInvite { .. })
        ));
        assert!(state.open_guild_on_ready.is_none());
        state.voice_invite_on_ready = Some(pending);
        state.clear_server_session();
        assert!(state.voice_invite_on_ready.is_none());
    }

    #[test]
    fn invitations_expire_after_24_hours_and_history_cannot_restore_them() {
        let (mut state, channel) = fixture();
        let before = chrono::Utc::now().timestamp();
        let content = invitation(&state, &channel, "alice", None, None).unwrap();
        let parsed = parse_voice_invite(&content).unwrap();
        let deadline = parsed.expires_at.unwrap();
        assert!(deadline >= before + 86_400);
        assert!(deadline <= chrono::Utc::now().timestamp() + 86_400);
        let mut message: crate::protocol::Message = serde_json::from_value(serde_json::json!({
            "id": Id::new_v4(), "channel_id": channel.id,
            "author": {"pubkey":"alice", "username":"Alice"},
            "content": content, "created_at": chrono::Utc::now(),
        }))
        .unwrap();
        assert!(!is_expired_message(&message, deadline - 1));
        assert!(is_expired_message(&message, deadline));
        message.created_at = chrono::Utc::now() - chrono::Duration::hours(25);
        message.content = format!(
            "discordia://voice/{}/{}?exp={}",
            channel.guild_id,
            channel.id,
            before + 6 * 86_400,
        );
        assert!(is_expired_message(&message, before));
        message.content = format!("discordia://voice/{}/{}", channel.guild_id, channel.id);
        assert!(is_expired_message(&message, before));
        assert!(!state.insert_message(channel.id, message.clone()));
        state.merge_history(channel.id, vec![message.clone()]);
        assert!(state.messages.get(&channel.id).is_none_or(Vec::is_empty));
        message.content = "An ordinary message stays in the chat".into();
        assert!(state.insert_message(channel.id, message));
    }

    #[test]
    fn an_expired_pending_invite_cannot_join_after_a_slow_switch() {
        let (mut state, channel) = fixture();
        assert!(
            state
                .follow_voice_invite(crate::state::PendingVoiceInvite {
                    guild_id: channel.guild_id,
                    channel_id: channel.id,
                    code: Some("old".into()),
                    expires_at: Some(chrono::Utc::now().timestamp() - 1),
                })
                .is_none()
        );
        assert!(state.voice_invite_on_ready.is_none());
    }

    #[test]
    fn home_cards_connect_before_using_the_code_and_resume_voice_after_membership() {
        let (mut state, channel) = fixture();
        let guild = state.guilds[0].clone();
        state.clear_server_session();
        let invite = link(&channel);
        assert!(matches!(
            invite_route(&state, None, &[], &invite),
            InviteRoute::Switch(_)
        ));
        let pending = crate::state::PendingVoiceInvite {
            guild_id: invite.guild_id,
            channel_id: invite.channel_id,
            code: invite.code,
            expires_at: invite.expires_at,
        };
        assert!(prepare_home_invite(&mut state, pending));
        assert_eq!(state.open_guild_on_ready, Some(channel.guild_id));
        assert!(state.resume_voice_invite(None).is_none());
        state.status = ConnectionStatus::Ready;
        assert!(
            matches!(state.resume_voice_invite(None), Some(ClientMessage::JoinByInvite { code, .. }) if code == "invite-from-target")
        );
        state.guilds.push(guild);
        state.channels.push(channel.clone());
        assert!(
            matches!(state.resume_voice_invite(Some(channel.guild_id)), Some(ClientMessage::JoinVoice { channel_id, .. }) if channel_id == channel.id)
        );
    }

    #[test]
    fn home_resolves_saved_guilds_without_an_address_and_rejects_expired_or_busy_requests() {
        let (mut state, channel) = fixture();
        let guild = crate::known_servers::KnownGuild {
            id: channel.guild_id,
            name: "Community".into(),
            icon: None,
            icon_image: None,
        };
        state.clear_server_session();
        let mut invite = link(&channel);
        invite.server = None;
        invite.code = None;
        let mut server = crate::known_servers::KnownServer::new(SessionMode::ByCode {
            code: "KNOWN".into(),
            rendezvous_url: "wss://rendezvous.example".into(),
        });
        server.guilds.push(guild);
        assert_eq!(
            invite_route(&state, None, std::slice::from_ref(&server), &invite),
            InviteRoute::Switch(server)
        );
        let mut pending = crate::state::PendingVoiceInvite {
            guild_id: invite.guild_id,
            channel_id: invite.channel_id,
            code: None,
            expires_at: Some(chrono::Utc::now().timestamp() - 1),
        };
        assert!(!prepare_home_invite(&mut state, pending.clone()));
        assert!(state.voice_invite_on_ready.is_none());
        pending.expires_at = None;
        state.status = ConnectionStatus::Connecting;
        assert!(!prepare_home_invite(&mut state, pending));
        assert!(state.open_guild_on_ready.is_none());
    }
}
