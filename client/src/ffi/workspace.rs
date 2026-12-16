//! The rail, the channel column, the member list and profiles: each command sends
//! what the Dioxus control sends, and each read is a projection in `project`.

use super::*;
use crate::protocol::XpChange;
use crate::rail::{Probe, Stage, Switch, Verdict};

#[uniffi::export]
impl Core {
    pub async fn rail(&self) -> Answer<RailState> {
        self.run(|inner| async move {
            let switching = inner.switch.borrow().as_ref().map(|s| s.server.key());
            let probes = inner.probes.borrow().clone();
            let Ok(state) = inner.state() else {
                return Ok(project::rail(&AppState::empty(), &probes, switching));
            };
            Ok(project::rail(&state.read(), &probes, switching))
        })
        .await
    }

    /// The rail's "+ server": an address, or a code a listed rendezvous knows, joins the list
    /// beside the guilds and is asked whether it is up. A code nobody knows is the refusal.
    pub async fn add_server(&self, typed: String) -> Answer<()> {
        self.run(|inner| async move {
            let typed = typed.trim().to_string();
            if typed.is_empty() {
                return Ok(());
            }
            let rendezvous = inner.settings()?.read().rendezvous_servers.clone();
            let mode = crate::rail::added_server(&rendezvous, &typed).await?;
            let server = crate::known_servers::KnownServer::new(mode.clone());
            let mut list = crate::known_servers::load();
            crate::known_servers::upsert(&mut list, mode, None);
            crate::known_servers::save(&list);
            inner.probe(server);
            inner.listener.changed();
            Ok(())
        })
        .await
    }

    /// Probes `server_key` before anything is torn down; a cost raises
    /// `switch_prompt`, a server that is down a toast, and otherwise it goes.
    pub async fn request_switch(&self, server_key: String, guild_id: Option<String>) -> Answer<()> {
        let guild = guild_id.as_deref().map(id).transpose()?;
        self.run(move |inner| async move {
            let server = crate::known_servers::load()
                .into_iter()
                .find(|s| s.key() == server_key)
                .ok_or(UNKNOWN_SERVER)?;
            if inner.session.borrow().is_none() {
                return inner.switch(server, guild, None).await;
            }
            inner.ask_switch(server, guild, None);
            Ok(())
        })
        .await
    }

    pub async fn switch_prompt(&self) -> Answer<Option<SwitchPrompt>> {
        self.run(|inner| async move {
            let label = inner
                .switch
                .borrow()
                .as_ref()
                .filter(|s| s.stage == Stage::Confirm)
                .map(|s| s.server.label());
            let (Some(label), Ok(state)) = (label, inner.state()) else {
                return Ok(None);
            };
            Ok(Some(project::switch_prompt(&state.read(), label)))
        })
        .await
    }

    pub async fn confirm_switch(&self) -> Answer<()> {
        self.run(|inner| async move {
            let asked = inner
                .switch
                .borrow_mut()
                .take_if(|s| s.stage == Stage::Confirm);
            match asked {
                Some(asked) => {
                    inner
                        .switch(asked.server, asked.guild, asked.voice_invite)
                        .await
                }
                None => Ok(()),
            }
        })
        .await
    }

    pub async fn cancel_switch(&self) -> Answer<()> {
        self.run(|inner| async move {
            inner.switch.borrow_mut().take();
            inner.listener.changed();
            Ok(())
        })
        .await
    }

    pub async fn set_guild_muted(&self, guild_id: String, muted: bool) -> Answer<()> {
        let guild = id(&guild_id)?;
        self.run(move |inner| async move {
            crate::rail::set_guild_muted(inner.state()?, inner.settings()?, guild, muted);
            Ok(())
        })
        .await
    }

    /// `None` unsets the server's default guild.
    pub async fn set_default_guild(&self, guild_id: Option<String>) -> Answer<()> {
        let guild = guild_id.as_deref().map(id).transpose()?;
        self.run(move |inner| async move {
            crate::rail::set_default_guild(inner.state()?, &inner.gateway()?, guild);
            Ok(())
        })
        .await
    }

    pub async fn transfer_ownership(
        &self,
        guild_id: String,
        new_owner_pubkey: String,
    ) -> Answer<()> {
        let guild_id = id(&guild_id)?;
        self.send(ClientMessage::TransferOwnership {
            guild_id,
            new_owner_pubkey,
        })
        .await
    }

    pub async fn delete_guild(&self, guild_id: String) -> Answer<()> {
        let guild_id = id(&guild_id)?;
        self.send(ClientMessage::DeleteGuild { guild_id }).await
    }

    pub async fn leave_guild(&self, guild_id: String) -> Answer<()> {
        let guild_id = id(&guild_id)?;
        self.send(ClientMessage::LeaveGuild { guild_id }).await
    }

    pub async fn rules_prompt(&self) -> Answer<Option<RulesPrompt>> {
        self.read(None, |s, _| project::rules_prompt(s)).await
    }

    pub async fn accept_rules(&self) -> Answer<()> {
        self.run(|inner| async move {
            crate::rail::accept_rules(inner.state()?, &inner.gateway()?);
            Ok(())
        })
        .await
    }

    /// Sends nothing: the server challenges again on a refusal, so answering would loop.
    pub async fn decline_rules(&self) -> Answer<()> {
        self.run(|inner| async move {
            inner.state()?.write().rules_prompt = None;
            Ok(())
        })
        .await
    }

    /// The appearance setting under which a guild's accent is not applied (trap 21).
    pub async fn keep_my_accent(&self) -> Answer<bool> {
        self.read(false, |_, settings| settings.keep_my_accent)
            .await
    }

    /// The selected guild's accent where it applies (trap 21), ARGB; `None` keeps mine.
    pub async fn workspace_accent(&self) -> Answer<Option<i64>> {
        self.read(None, |s, settings| {
            let accent = s
                .selected_guild
                .and_then(|gid| s.guilds.iter().find(|g| g.id == gid))
                .and_then(|g| g.accent.clone());
            crate::rail::guild_accent_to_apply(s.dm_mode, settings.keep_my_accent, accent)
                .as_deref()
                .and_then(project::argb)
        })
        .await
    }

    pub async fn roles(&self, guild_id: String) -> Answer<Vec<Role>> {
        let guild = id(&guild_id)?;
        self.read(Vec::new(), move |s, _| project::roles(s, guild))
            .await
    }

    /// A blank name sends nothing, as the form does.
    pub async fn create_channel(
        &self,
        guild_id: String,
        name: String,
        kind: ChannelKind,
        divider: DividerStyle,
    ) -> Answer<()> {
        let guild = id(&guild_id)?;
        let create = crate::channel_admin::create(
            guild,
            &name,
            project::protocol_kind(kind),
            project::protocol_divider(divider),
            0,
        );
        match create {
            Some(create) => self.send(create).await,
            None => Ok(()),
        }
    }

    /// `divider` counts only for a divider, which keeps its style without one;
    /// a `None` or blank topic clears it.
    pub async fn update_channel(
        &self,
        channel_id: String,
        name: String,
        topic: Option<String>,
        divider: Option<DividerStyle>,
    ) -> Answer<()> {
        let channel = id(&channel_id)?;
        self.channel_update(channel, move |ch| {
            let style = divider.map_or(ch.divider, project::protocol_divider);
            crate::channel_admin::edit(
                ch,
                &name,
                topic.as_deref().unwrap_or_default(),
                style,
                ch.user_limit,
            )
        })
        .await
    }

    pub async fn set_channel_read_only(&self, channel_id: String, read_only: bool) -> Answer<()> {
        let channel = id(&channel_id)?;
        self.channel_update(channel, move |ch| {
            Some(crate::channel_admin::read_only(ch, read_only))
        })
        .await
    }

    pub async fn set_channel_markdown(&self, channel_id: String, markdown: bool) -> Answer<()> {
        let channel = id(&channel_id)?;
        self.channel_update(channel, move |ch| {
            Some(crate::channel_admin::markdown(ch, markdown))
        })
        .await
    }

    pub async fn delete_channel(&self, channel_id: String) -> Answer<()> {
        let channel_id = id(&channel_id)?;
        self.send(ClientMessage::DeleteChannel { channel_id }).await
    }

    /// Only the rows whose slot changes, as `move_channel` works them out.
    pub async fn reorder_channels(
        &self,
        guild_id: String,
        positions: Vec<ChannelPosition>,
    ) -> Answer<()> {
        let guild_id = id(&guild_id)?;
        let positions = positions
            .iter()
            .map(|p| Ok((id(&p.channel_id)?, p.position)))
            .collect::<Answer<Vec<_>>>()?;
        if positions.is_empty() {
            return Ok(());
        }
        self.send(ClientMessage::ReorderChannels {
            guild_id,
            positions,
        })
        .await
    }

    /// Drops `channel_id` on `target_id`'s slot, as a drag or Move up/down does.
    pub async fn move_channel(&self, channel_id: String, target_id: String) -> Answer<()> {
        let (moved, target) = (id(&channel_id)?, id(&target_id)?);
        self.run(move |inner| async move {
            let (state, gateway) = (inner.state()?, inner.gateway()?);
            let order = {
                let s = state.peek();
                let Some(guild) = crate::chat_view::guild_of(&s, moved) else {
                    return Ok(());
                };
                let mut v: Vec<crate::protocol::Channel> = s
                    .channels
                    .iter()
                    .filter(|c| c.guild_id == guild)
                    .cloned()
                    .collect();
                v.sort_by(|a, b| {
                    a.position
                        .cmp(&b.position)
                        .then_with(|| a.name.cmp(&b.name))
                });
                v
            };
            crate::channel_admin::send_reorder(&gateway, &order, moved, target);
            Ok(())
        })
        .await
    }

    /// `None` opens the channel to the whole guild (trap 30).
    pub async fn set_channel_access(
        &self,
        channel_id: String,
        access: Option<ChannelAccess>,
    ) -> Answer<()> {
        let channel_id = id(&channel_id)?;
        let access = access
            .map(|a| {
                Ok::<_, CoreError>(crate::protocol::ChannelAccess {
                    roles: a.roles.iter().map(|r| id(r)).collect::<Answer<_>>()?,
                    users: a.users,
                    visible: a.visible,
                    min_level: a.min_level,
                })
            })
            .transpose()?;
        self.run(move |inner| async move {
            inner
                .gateway()?
                .send(ClientMessage::SetChannelAccess { channel_id, access });
            inner.state()?.write().channel_access_open = None;
            Ok(())
        })
        .await
    }

    /// A guild channel's or a DM's own mute, on this machine.
    pub async fn set_channel_muted(&self, channel_id: String, muted: bool) -> Answer<()> {
        let channel = id(&channel_id)?;
        self.run(move |inner| async move {
            crate::state::set_dm_muted(inner.state()?, inner.settings()?, channel, muted);
            Ok(())
        })
        .await
    }

    /// The member list's runs, in the order the desktop draws them.
    pub async fn member_sections(&self, guild_id: String) -> Answer<Vec<MemberSection>> {
        let guild = id(&guild_id)?;
        self.read(Vec::new(), move |s, _| project::member_sections(s, guild))
            .await
    }

    pub async fn kick(&self, guild_id: String, pubkey: String) -> Answer<()> {
        let guild_id = id(&guild_id)?;
        self.send(ClientMessage::KickMember {
            guild_id,
            user_pubkey: pubkey,
        })
        .await
    }

    pub async fn ban(&self, guild_id: String, pubkey: String) -> Answer<()> {
        let guild_id = id(&guild_id)?;
        self.send(ClientMessage::BanMember {
            guild_id,
            user_pubkey: pubkey,
        })
        .await
    }

    pub async fn set_role(
        &self,
        guild_id: String,
        pubkey: String,
        role_id: String,
        assigned: bool,
    ) -> Answer<()> {
        let (guild_id, role_id) = (id(&guild_id)?, id(&role_id)?);
        self.send(if assigned {
            ClientMessage::AssignRole {
                guild_id,
                role_id,
                user_pubkey: pubkey,
            }
        } else {
            ClientMessage::UnassignRole {
                guild_id,
                role_id,
                user_pubkey: pubkey,
            }
        })
        .await
    }

    /// A negative `delta` takes XP away.
    pub async fn add_xp(&self, guild_id: String, pubkey: String, delta: i64) -> Answer<()> {
        self.adjust_xp(guild_id, pubkey, XpChange::Add(delta)).await
    }

    pub async fn set_xp(&self, guild_id: String, pubkey: String, xp: u64) -> Answer<()> {
        self.adjust_xp(guild_id, pubkey, XpChange::Set(xp)).await
    }

    pub async fn disconnect_voice(&self, guild_id: String, pubkey: String) -> Answer<()> {
        let guild_id = id(&guild_id)?;
        self.send(ClientMessage::DisconnectVoice {
            guild_id,
            user_pubkey: pubkey,
        })
        .await
    }

    /// The card over everything, opened from a member, an occupant or an author.
    pub async fn profile_card(&self) -> Answer<Option<ProfileCard>> {
        self.read(None, |s, _| {
            s.profile_card
                .clone()
                .map(|pubkey| project::profile_card(s, pubkey, false))
        })
        .await
    }

    pub async fn open_profile(&self, pubkey: String) -> Answer<()> {
        self.run(move |inner| async move {
            inner.state()?.write().profile_card = Some(pubkey);
            Ok(())
        })
        .await
    }

    pub async fn close_profile(&self) -> Answer<()> {
        self.run(|inner| async move {
            inner.state()?.write().profile_card = None;
            Ok(())
        })
        .await
    }

    /// The Members page in DM mode: the preferred conversation's peer, without guild data.
    pub async fn dm_profile(&self) -> Answer<Option<ProfileCard>> {
        self.read(None, |s, _| {
            s.preferred_dm()
                .map(|dm| project::profile_card(s, dm.other_pubkey, true))
        })
        .await
    }

    /// `None` outside a session.
    pub async fn my_account(&self) -> Answer<Option<MyAccount>> {
        self.read(None, |s, _| project::my_account(s)).await
    }
}

impl Core {
    pub(super) async fn send(&self, message: ClientMessage) -> Answer<()> {
        self.run(move |inner| async move {
            inner.gateway()?.send(message);
            Ok(())
        })
        .await
    }

    async fn adjust_xp(&self, guild_id: String, pubkey: String, change: XpChange) -> Answer<()> {
        let guild_id = id(&guild_id)?;
        self.send(ClientMessage::AdjustXp {
            guild_id,
            user_pubkey: pubkey,
            change,
        })
        .await
    }

    async fn channel_update(
        &self,
        channel: Id,
        update: impl FnOnce(&crate::protocol::Channel) -> Option<ClientMessage> + Send + 'static,
    ) -> Answer<()> {
        self.run(move |inner| async move {
            let message = {
                let state = inner.state()?;
                let s = state.peek();
                let ch = s.channels.iter().find(|c| c.id == channel).ok_or(BAD_ID)?;
                update(ch)
            };
            if let Some(message) = message {
                inner.gateway()?.send(message);
            }
            Ok(())
        })
        .await
    }
}

impl Inner {
    /// The rail's `request_switch` and `request_voice_invite`: a second ask for the same is one.
    pub(super) fn ask_switch(
        self: &Rc<Self>,
        server: crate::known_servers::KnownServer,
        guild: Option<Id>,
        voice_invite: Option<crate::state::PendingVoiceInvite>,
    ) {
        let busy = asked_already(&self.switch.borrow(), &server, guild, &voice_invite);
        if busy {
            return;
        }
        let asked = Switch {
            server,
            guild,
            voice_invite,
            stage: Stage::Checking,
        };
        *self.switch.borrow_mut() = Some(asked.clone());
        self.listener.changed();
        self.probe_switch(asked);
    }

    /// The rail's `SwitchHost`: ask the server, then go, or ask the person, or stay.
    pub(super) fn probe_switch(self: &Rc<Self>, asked: Switch) {
        let inner: Weak<Self> = Rc::downgrade(self);
        tokio::task::spawn_local(async move {
            let answer = crate::net::probe(&asked.server.mode).await;
            let Some(inner) = inner.upgrade() else { return };
            if inner.switch.borrow().as_ref() != Some(&asked) {
                return;
            }
            let key = asked.server.key();
            inner.learn_name(&key, &answer);
            inner
                .probes
                .borrow_mut()
                .insert(key, Probe::Done(answer.clone()));
            let Ok(state) = inner.state() else { return };
            match crate::rail::probed(state, &asked.server, &answer) {
                Verdict::Down => {
                    inner.switch.borrow_mut().take();
                }
                Verdict::Confirm => {
                    *inner.switch.borrow_mut() = Some(Switch {
                        stage: Stage::Confirm,
                        ..asked
                    });
                }
                Verdict::Go => {
                    inner.switch.borrow_mut().take();
                    let switched = inner
                        .switch(asked.server, asked.guild, asked.voice_invite)
                        .await;
                    if let Err(error) = switched {
                        tracing::warn!(%error, "switch failed");
                    }
                }
            }
            inner.listener.changed();
        });
    }

    /// The rail's start-of-session probes of the other servers it lists.
    pub(super) fn probe_known(self: &Rc<Self>, here: &str) {
        self.probes.borrow_mut().clear();
        for server in crate::known_servers::load() {
            if crate::rail::probe_at_start(&server, here) {
                self.probe(server);
            }
        }
    }

    fn probe(self: &Rc<Self>, server: crate::known_servers::KnownServer) {
        let key = server.key();
        self.probes
            .borrow_mut()
            .insert(key.clone(), Probe::Checking);
        let (inner, generation) = (Rc::downgrade(self), self.generation.get());
        tokio::task::spawn_local(async move {
            let answer = crate::net::probe(&server.mode).await;
            let Some(inner) = inner.upgrade() else { return };
            if inner.generation.get() != generation {
                return;
            }
            inner.learn_name(&key, &answer);
            inner.probes.borrow_mut().insert(key, Probe::Done(answer));
            inner.listener.changed();
        });
    }

    fn learn_name(&self, key: &str, answer: &crate::net::Reach) {
        let (known, _owner) = Store::new(crate::known_servers::load());
        crate::rail::learn_name(known, key, answer);
    }
}

fn asked_already(
    current: &Option<Switch>,
    server: &crate::known_servers::KnownServer,
    guild: Option<Id>,
    voice_invite: &Option<crate::state::PendingVoiceInvite>,
) -> bool {
    current.as_ref().is_some_and(|s| {
        s.server.key() == server.key() && s.guild == guild && &s.voice_invite == voice_invite
    })
}
