//! A guild's apps (`IntegrationsDialog`: installs, look up by key, consent, the
//! manual install, update approval, removal) and bot commands as the phone has
//! them: on the bot's profile card, a dialog for fields, private answers below
//! the messages (desktop's `BotCommandsSection`, `CommandView`, `CommandNotes`).

use std::collections::HashMap;

use super::guild_settings::{grant_of, permission_record};
use super::*;
use crate::app_install::{self, Lookup};
use crate::bot_command_form as form;
use crate::protocol::{
    ActivityCapability as Capability, AppManifest, BotCommand, BotInstall, Intent as Wanted,
    OptionKind, Permission as Grant,
};

pub(super) const NOT_LOOKED_UP: &str = "Look that app up first.";
const NO_COMMAND: &str = "That command is no longer offered.";
const BOT_OFFLINE: &str = "That bot is offline.";
const NO_TEXT_CHANNEL: &str = "Open a text channel to use it.";

/// Integrations' lookup: the guild it was typed in and the key it named.
pub(super) type LookupSlot = RefCell<Option<(Id, String)>>;

/// `protocol::Intent`: which events an app is sent.
#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum Intent {
    GuildMessages,
    MessageContent,
    Reactions,
    Members,
}

/// `protocol::ActivityCapability`: what an app's activity page may do.
#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum ActivityCapability {
    UserRead,
    ChannelRead,
    MessageSend,
    Instance,
}

#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct PermissionGrant {
    pub permission: Permission,
    /// The client's English (`Permission::label`), translated as the UI does.
    pub label: String,
    pub description: String,
}

#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct IntentGrant {
    pub intent: Intent,
    pub label: String,
    /// It reads what members write or who comes and goes: drawn as a warning.
    pub privileged: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct CapabilityGrant {
    pub capability: ActivityCapability,
    pub label: String,
}

/// Self-declared (trap 39): shown, never trusted.
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct AgentDisclosure {
    pub provider: String,
    pub model: String,
}

/// A newer version that asks for more, waiting for Approve update.
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct AppUpdate {
    pub version: u64,
    /// What it adds over the approved version, in the client's English (`asks_more`).
    pub asks_more: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct AppInstall {
    pub bot_pubkey: String,
    pub npub: String,
    pub name: String,
    /// The approved manifest's emoji; empty for an install without a manifest.
    pub icon: String,
    /// The approved (pinned) manifest's version; `None` for an install without one.
    pub version: Option<u64>,
    /// The pinned activity bundle's sha256, when the app has an activity.
    pub bundle_sha256: Option<String>,
    pub permissions: Vec<PermissionGrant>,
    pub intents: Vec<IntentGrant>,
    /// The curator (hex key) of a blocklist this guild follows that names it.
    pub blocked_by: Option<String>,
    pub update: Option<AppUpdate>,
    /// How many other installed apps it may call (`may_call`).
    pub may_call: u32,
}

/// What Approve and install grants: exactly the manifest's asks.
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct AppConsent {
    pub bot_pubkey: String,
    pub npub: String,
    pub name: String,
    pub description: String,
    pub icon: String,
    pub version: u64,
    pub permissions: Vec<PermissionGrant>,
    pub intents: Vec<IntentGrant>,
    pub capabilities: Vec<CapabilityGrant>,
    /// "Activity for up to N players" when over 1.
    pub max_players: u8,
    /// The pinned bundle's sha256: the client refuses any other bytes.
    pub bundle_sha256: Option<String>,
    /// The labels of its profile-card buttons.
    pub commands: Vec<String>,
    /// Asks for nothing beyond appearing in the member list.
    pub asks_nothing: bool,
    /// An intent is privileged: the warning and the warn-coloured button.
    pub privileged: bool,
    /// It connects by itself, but this server has no address it could dial.
    pub unreachable: bool,
    pub agent: Option<AgentDisclosure>,
    /// The curator (hex key) of a followed blocklist naming it: install is refused.
    pub blocked_by: Option<String>,
    /// Already installed here: the version approved before.
    pub installed_version: Option<u64>,
    /// What this version asks beyond the installed one (`asks_more`); empty when it widens nothing.
    pub widens: Vec<String>,
}

#[allow(clippy::large_enum_variant)]
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Enum)]
pub enum AppLookup {
    /// Neither the host nor a relay has answered yet: "Looking…".
    Looking {
        key: String,
    },
    /// The host never saw it; relays may still answer.
    NotOnHost {
        key: String,
    },
    /// A copy came back and was refused: "That key's manifest was refused: {0}".
    Refused {
        key: String,
        problem: String,
    },
    Found {
        consent: AppConsent,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct Integrations {
    pub guild_id: String,
    /// Manage Guild: the guild menu offers Integrations.
    pub can_manage: bool,
    pub installs: Vec<AppInstall>,
    /// The key last given to `look_up_app` in this guild, and what came back.
    pub lookup: Option<AppLookup>,
    /// The manual install's boxes (`Permission::BOT_INSTALLABLE`).
    pub installable: Vec<PermissionGrant>,
    pub intents: Vec<IntentGrant>,
}

#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct CommandChoice {
    pub value: String,
    pub label: String,
}

/// `protocol::OptionKind`: the four kinds of field.
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Enum)]
pub enum CommandFieldKind {
    Text {
        max_len: u16,
    },
    Integer {
        min: i64,
        max: i64,
    },
    /// A required choice starts on its first value; an optional one offers "—".
    Choice {
        choices: Vec<CommandChoice>,
    },
    /// A search over the guild's people (`command_people`); `max == 1` replaces the pick.
    Members {
        min: u8,
        max: u8,
    },
}

/// The field exists only while an earlier choice holds one of these values.
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct FieldShownWhen {
    pub option: String,
    pub any_of: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct CommandField {
    pub id: String,
    pub label: String,
    pub description: String,
    pub required: bool,
    pub kind: CommandFieldKind,
    pub when: Option<FieldShownWhen>,
}

#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct BotCommandRow {
    pub id: String,
    pub label: String,
    pub description: String,
    /// Empty: a press runs it at once. Otherwise it opens the command dialog ("Label …").
    pub fields: Vec<CommandField>,
}

/// The Commands section of a bot's profile card.
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct BotCommands {
    pub bot_pubkey: String,
    pub online: bool,
    /// The selected text channel of the guild, where a press runs.
    pub channel_id: Option<String>,
    pub channel_name: Option<String>,
    /// Online and in a text channel: the buttons are enabled.
    pub usable: bool,
    /// Those I may press, in the bot's order.
    pub commands: Vec<BotCommandRow>,
}

/// One field's value as the form holds it.
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct CommandInput {
    pub id: String,
    /// Text, integer or choice: the raw text typed, or the choice's value.
    pub value: String,
    /// Members: the picked keys.
    pub members: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct CommandDialog {
    pub bot_name: String,
    pub command: BotCommandRow,
    /// The ids of the fields to draw now, in order, for the choices in the inputs given.
    pub shown: Vec<String>,
    /// Where a new dialog starts: each required choice on its first value.
    pub defaults: Vec<CommandInput>,
    pub online: bool,
    pub channel_id: Option<String>,
    pub channel_name: Option<String>,
    /// Run is enabled.
    pub runnable: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct CommandPerson {
    pub pubkey: String,
    pub name: String,
    pub npub: String,
}

/// A bot's private answer to me, under the channel's messages until dismissed.
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct CommandNoteRow {
    pub invocation_id: String,
    pub bot_pubkey: String,
    pub bot_name: String,
    pub content: String,
}

#[uniffi::export]
impl Core {
    /// As the dialog opening: the installs and the guild's activities are fetched.
    pub async fn open_integrations(&self, guild_id: String) -> Answer<()> {
        let guild_id = id(&guild_id)?;
        self.run(move |inner| async move {
            let gateway = inner.gateway()?;
            gateway.send(ClientMessage::FetchIntegrations { guild_id });
            gateway.send(ClientMessage::FetchGuildActivities { guild_id });
            Ok(())
        })
        .await
    }

    pub async fn integrations(&self, guild_id: String) -> Answer<Integrations> {
        let guild = id(&guild_id)?;
        self.run(move |inner| async move {
            let state = inner.state()?;
            let looked = inner
                .app_lookup
                .borrow()
                .clone()
                .filter(|(g, _)| *g == guild)
                .map(|(_, key)| key);
            let mode = inner.session_mode();
            let s = state.read();
            let address = app_install::notice_address(&s, mode.as_ref());
            Ok(integrations(
                &s,
                guild,
                looked.as_deref(),
                address.as_deref(),
            ))
        })
        .await
    }

    /// Look up: an npub or hex key; the host and the relays are asked.
    pub async fn look_up_app(&self, guild_id: String, input: String) -> Answer<()> {
        let guild = id(&guild_id)?;
        self.run(move |inner| async move {
            let gateway = inner.gateway()?;
            let key = app_install::look_up(&gateway, Some(inner.account()?.nostr()), &input)?;
            *inner.app_lookup.borrow_mut() = Some((guild, key));
            Ok(())
        })
        .await
    }

    /// The key field changed: the lookup shown so far goes, as in the dialog.
    pub async fn clear_app_lookup(&self) -> Answer<()> {
        self.run(|inner| async move {
            inner.app_lookup.borrow_mut().take();
            inner.listener.changed();
            Ok(())
        })
        .await
    }

    /// Approve and install the looked-up manifest: exactly its grants, and the
    /// notice that tells a self-hosted app where it is once the host lists it.
    pub async fn install_app(&self, guild_id: String, bot_pubkey: String) -> Answer<()> {
        let guild = id(&guild_id)?;
        self.run(move |inner| async move {
            let (mut state, gateway) = (inner.state()?, inner.gateway()?);
            let looked = inner.app_lookup.borrow().clone();
            if looked.as_ref() != Some(&(guild, bot_pubkey.clone())) {
                return Err(NOT_LOOKED_UP.into());
            }
            let mode = inner.session_mode();
            let (found, address, blocked) = {
                let s = state.read();
                (
                    app_install::lookup(&s, &bot_pubkey).best,
                    app_install::notice_address(&s, mode.as_ref()),
                    app_install::blocked_by(&s, guild, &bot_pubkey),
                )
            };
            if let Some(curator) = blocked {
                return Err(blocked_message(&curator).into());
            }
            let (manifest, event) = found.ok_or(NOT_LOOKED_UP)?;
            if let Some(p) =
                app_install::install(&gateway, guild, &bot_pubkey, &manifest, &event, address)
            {
                state.write().app_notices.push(p);
            }
            inner.app_lookup.borrow_mut().take();
            Ok(())
        })
        .await
    }

    /// Install a bot without a manifest. Confirm privileged intents first, as the form does.
    pub async fn install_bot_manually(
        &self,
        guild_id: String,
        pubkey: String,
        name: String,
        permissions: Vec<Permission>,
        intents: Vec<Intent>,
    ) -> Answer<()> {
        let guild = id(&guild_id)?;
        let key = app_install::manual_key(&pubkey)?;
        let permissions = permissions.into_iter().map(grant_of).collect();
        let intents = intents.into_iter().map(wanted_of).collect();
        self.send(app_install::manual_install(
            guild,
            key,
            &name,
            permissions,
            intents,
        ))
        .await
    }

    /// Approve update: the waiting version's wider grants (re-consent).
    pub async fn approve_app_update(&self, guild_id: String, bot_pubkey: String) -> Answer<()> {
        let guild_id = id(&guild_id)?;
        self.send(ClientMessage::ApproveAppUpdate {
            guild_id,
            bot_pubkey,
        })
        .await
    }

    pub async fn uninstall_app(&self, guild_id: String, bot_pubkey: String) -> Answer<()> {
        let guild_id = id(&guild_id)?;
        self.send(ClientMessage::UninstallBot {
            guild_id,
            bot_pubkey,
        })
        .await
    }

    /// The bot's profile card's Commands; `None` when it shows none.
    pub async fn bot_commands(
        &self,
        guild_id: String,
        bot_pubkey: String,
    ) -> Answer<Option<BotCommands>> {
        let guild = id(&guild_id)?;
        self.read(None, move |s, _| bot_commands(s, guild, &bot_pubkey))
            .await
    }

    /// The command dialog for the values held so far (`inputs`), or `None` once
    /// the command is gone.
    pub async fn command_dialog(
        &self,
        guild_id: String,
        bot_pubkey: String,
        command_id: String,
        inputs: Vec<CommandInput>,
    ) -> Answer<Option<CommandDialog>> {
        let guild = id(&guild_id)?;
        self.read(None, move |s, _| {
            command_dialog(s, guild, &bot_pubkey, &command_id, &inputs)
        })
        .await
    }

    /// A members field's list: who matches `query` and is not yet picked, at most 50.
    pub async fn command_people(
        &self,
        guild_id: String,
        query: String,
        picked: Vec<String>,
    ) -> Answer<Vec<CommandPerson>> {
        let guild = id(&guild_id)?;
        self.read(Vec::new(), move |s, _| {
            command_people(s, guild, &query, &picked)
        })
        .await
    }

    /// Run: the form's values through the same check the server makes, so a
    /// mistake comes back here as the dialog shows it. Closes the profile card.
    pub async fn invoke_command(
        &self,
        guild_id: String,
        channel_id: String,
        bot_pubkey: String,
        command_id: String,
        inputs: Vec<CommandInput>,
    ) -> Answer<()> {
        let (guild_id, channel_id) = (id(&guild_id)?, id(&channel_id)?);
        self.run(move |inner| async move {
            let (mut state, gateway) = (inner.state()?, inner.gateway()?);
            let message = {
                let s = state.read();
                invocation(&s, guild_id, channel_id, &bot_pubkey, &command_id, &inputs)?
            };
            gateway.send(message);
            let mut s = state.write();
            s.profile_card = None;
            s.command_form = None;
            Ok(())
        })
        .await
    }

    pub async fn command_notes(&self, channel_id: String) -> Answer<Vec<CommandNoteRow>> {
        let channel = id(&channel_id)?;
        self.read(Vec::new(), move |s, _| command_notes(s, channel))
            .await
    }

    pub async fn dismiss_command_note(&self, invocation_id: String) -> Answer<()> {
        let invocation = id(&invocation_id)?;
        self.run(move |inner| async move {
            inner
                .state()?
                .write()
                .command_notes
                .retain(|n| n.invocation_id != invocation);
            Ok(())
        })
        .await
    }
}

impl Inner {
    pub(super) fn session_mode(&self) -> Option<SessionMode> {
        self.session
            .borrow()
            .as_ref()
            .map(|live| live.params().mode.clone())
    }
}

pub(super) fn blocked_message(curator: &str) -> String {
    format!(
        "This app is on a blocklist this guild follows ({}), so it can't be installed.",
        crate::identity::truncate_pubkey(&crate::identity::npub_of(curator))
    )
}

fn intent_record(i: Wanted) -> Intent {
    match i {
        Wanted::GuildMessages => Intent::GuildMessages,
        Wanted::MessageContent => Intent::MessageContent,
        Wanted::Reactions => Intent::Reactions,
        Wanted::Members => Intent::Members,
    }
}

fn wanted_of(i: Intent) -> Wanted {
    match i {
        Intent::GuildMessages => Wanted::GuildMessages,
        Intent::MessageContent => Wanted::MessageContent,
        Intent::Reactions => Wanted::Reactions,
        Intent::Members => Wanted::Members,
    }
}

fn capability_record(c: Capability) -> ActivityCapability {
    match c {
        Capability::UserRead => ActivityCapability::UserRead,
        Capability::ChannelRead => ActivityCapability::ChannelRead,
        Capability::MessageSend => ActivityCapability::MessageSend,
        Capability::Instance => ActivityCapability::Instance,
    }
}

fn permission_grant(p: Grant) -> PermissionGrant {
    PermissionGrant {
        permission: permission_record(p),
        label: p.label().to_string(),
        description: p.description().to_string(),
    }
}

fn intent_grant(i: Wanted) -> IntentGrant {
    IntentGrant {
        intent: intent_record(i),
        label: i.label().to_string(),
        privileged: i.is_privileged(),
    }
}

fn install_row(s: &AppState, guild: Id, bot: &BotInstall) -> AppInstall {
    AppInstall {
        bot_pubkey: bot.bot_pubkey.clone(),
        npub: crate::identity::npub_of(&bot.bot_pubkey),
        name: bot.name.clone(),
        icon: bot.app.as_ref().map(|a| a.icon.clone()).unwrap_or_default(),
        version: bot.app.as_ref().map(|a| a.version),
        bundle_sha256: bot
            .app
            .as_ref()
            .and_then(|a| a.activity.as_ref())
            .map(|a| a.sha256.clone()),
        permissions: bot
            .permissions
            .iter()
            .copied()
            .map(permission_grant)
            .collect(),
        intents: bot.intents.iter().copied().map(intent_grant).collect(),
        blocked_by: app_install::blocked_by(s, guild, &bot.bot_pubkey),
        update: match (&bot.app, &bot.pending) {
            (Some(pinned), Some(next)) => Some(AppUpdate {
                version: next.version,
                asks_more: app_install::asks_more(pinned, next),
            }),
            _ => None,
        },
        may_call: bot.may_call.len() as u32,
    }
}

pub(super) fn consent_record(
    s: &AppState,
    guild: Id,
    key: &str,
    manifest: &AppManifest,
    event: &str,
    address: Option<&str>,
) -> AppConsent {
    let installed = s
        .integrations
        .get(&guild)
        .and_then(|bots| bots.iter().find(|b| b.bot_pubkey == key))
        .and_then(|b| b.app.as_ref());
    let activity = manifest.activity.as_ref();
    AppConsent {
        bot_pubkey: key.to_string(),
        npub: crate::identity::npub_of(key),
        name: manifest.name.clone(),
        description: manifest.description.clone(),
        icon: manifest.icon.clone(),
        version: manifest.version,
        permissions: manifest
            .permissions
            .iter()
            .copied()
            .map(permission_grant)
            .collect(),
        intents: manifest.intents.iter().copied().map(intent_grant).collect(),
        capabilities: activity
            .map(|a| {
                a.capabilities
                    .iter()
                    .map(|c| CapabilityGrant {
                        capability: capability_record(*c),
                        label: c.label().to_string(),
                    })
                    .collect()
            })
            .unwrap_or_default(),
        max_players: activity.map_or(1, |a| a.max_players),
        bundle_sha256: activity.map(|a| a.sha256.clone()),
        commands: manifest.commands.iter().map(|c| c.label.clone()).collect(),
        asks_nothing: manifest.permissions.is_empty()
            && manifest.intents.is_empty()
            && manifest.activity.is_none(),
        privileged: manifest.intents.iter().any(|i| i.is_privileged()),
        unreachable: crate::features::pending_notice::unreachable(event, address),
        agent: manifest.agent.as_ref().map(|a| AgentDisclosure {
            provider: a.provider.clone(),
            model: a.model.clone(),
        }),
        blocked_by: app_install::blocked_by(s, guild, key),
        installed_version: installed.map(|a| a.version),
        widens: installed
            .map(|pinned| app_install::asks_more(pinned, manifest))
            .unwrap_or_default(),
    }
}

pub(crate) fn integrations(
    s: &AppState,
    guild: Id,
    looked: Option<&str>,
    address: Option<&str>,
) -> Integrations {
    let lookup = looked.map(|key| {
        let Lookup {
            best,
            problem,
            host_answered,
        } = app_install::lookup(s, key);
        let key = key.to_string();
        match (best, problem) {
            (Some((manifest, event)), _) => AppLookup::Found {
                consent: consent_record(s, guild, &key, &manifest, &event, address),
            },
            (None, Some(problem)) => AppLookup::Refused { key, problem },
            (None, None) if host_answered => AppLookup::NotOnHost { key },
            (None, None) => AppLookup::Looking { key },
        }
    });
    Integrations {
        guild_id: guild.to_string(),
        can_manage: crate::rail::guild_powers(s, guild).manage_guild,
        installs: s
            .integrations
            .get(&guild)
            .into_iter()
            .flatten()
            .map(|b| install_row(s, guild, b))
            .collect(),
        lookup,
        installable: Grant::BOT_INSTALLABLE
            .iter()
            .copied()
            .map(permission_grant)
            .collect(),
        intents: Wanted::ALL.iter().copied().map(intent_grant).collect(),
    }
}

fn field(o: &crate::protocol::CommandOption) -> CommandField {
    CommandField {
        id: o.id.clone(),
        label: o.label.clone(),
        description: o.description.clone(),
        required: o.required,
        kind: match &o.kind {
            OptionKind::Text { max_len } => CommandFieldKind::Text { max_len: *max_len },
            OptionKind::Integer { min, max } => CommandFieldKind::Integer {
                min: *min,
                max: *max,
            },
            OptionKind::Choice { choices } => CommandFieldKind::Choice {
                choices: choices
                    .iter()
                    .map(|c| CommandChoice {
                        value: c.value.clone(),
                        label: c.label.clone(),
                    })
                    .collect(),
            },
            OptionKind::Members { min, max } => CommandFieldKind::Members {
                min: *min,
                max: *max,
            },
        },
        when: o.when.as_ref().map(|w| FieldShownWhen {
            option: w.option.clone(),
            any_of: w.any_of.clone(),
        }),
    }
}

fn command_row(c: &BotCommand) -> BotCommandRow {
    BotCommandRow {
        id: c.id.clone(),
        label: c.label.clone(),
        description: c.description.clone(),
        fields: c.options.iter().map(field).collect(),
    }
}

pub(crate) fn bot_commands(s: &AppState, guild: Id, bot: &str) -> Option<BotCommands> {
    let online = form::bot_online(s, guild, bot)?;
    let commands = form::visible_commands(s, guild, bot);
    if commands.is_empty() {
        return None;
    }
    let channel = form::selected_text_channel(s, guild);
    Some(BotCommands {
        bot_pubkey: bot.to_string(),
        online,
        usable: online && channel.is_some(),
        channel_id: channel.as_ref().map(|(id, _)| id.to_string()),
        channel_name: channel.map(|(_, name)| name),
        commands: commands.iter().map(command_row).collect(),
    })
}

fn held(inputs: &[CommandInput]) -> (HashMap<String, String>, HashMap<String, Vec<String>>) {
    let values = inputs
        .iter()
        .map(|i| (i.id.clone(), i.value.clone()))
        .collect();
    let picked = inputs
        .iter()
        .filter(|i| !i.members.is_empty())
        .map(|i| (i.id.clone(), i.members.clone()))
        .collect();
    (values, picked)
}

pub(crate) fn command_dialog(
    s: &AppState,
    guild: Id,
    bot: &str,
    command: &str,
    inputs: &[CommandInput],
) -> Option<CommandDialog> {
    let cmd = form::command(s, guild, bot, command)?;
    let online = form::online(s, guild, bot);
    let channel = form::selected_text_channel(s, guild);
    let (values, _) = held(inputs);
    Some(CommandDialog {
        bot_name: s.display_name(bot),
        shown: form::shown_options(&cmd, &values)
            .iter()
            .map(|o| o.id.clone())
            .collect(),
        defaults: form::first_choices(&cmd)
            .into_iter()
            .map(|(id, value)| CommandInput {
                id,
                value,
                members: Vec::new(),
            })
            .collect(),
        command: command_row(&cmd),
        online,
        runnable: online && channel.is_some(),
        channel_id: channel.as_ref().map(|(id, _)| id.to_string()),
        channel_name: channel.map(|(_, name)| name),
    })
}

pub(crate) fn command_people(
    s: &AppState,
    guild: Id,
    query: &str,
    picked: &[String],
) -> Vec<CommandPerson> {
    form::people(s, guild)
        .into_iter()
        .filter(|p| !picked.contains(&p.pubkey) && form::person_matches(p, query))
        .take(form::PICKER_ROWS)
        .map(|p| CommandPerson {
            pubkey: p.pubkey,
            name: p.name,
            npub: p.npub,
        })
        .collect()
}

/// What Run sends, or why it does not.
pub(crate) fn invocation(
    s: &AppState,
    guild_id: Id,
    channel_id: Id,
    bot: &str,
    command: &str,
    inputs: &[CommandInput],
) -> Answer<ClientMessage> {
    let cmd = form::command(s, guild_id, bot, command).ok_or(NO_COMMAND)?;
    if !form::online(s, guild_id, bot) {
        return Err(BOT_OFFLINE.into());
    }
    let is_text = s.channels.iter().any(|c| {
        c.id == channel_id && c.guild_id == guild_id && c.kind == crate::protocol::ChannelKind::Text
    });
    if !is_text {
        return Err(NO_TEXT_CHANNEL.into());
    }
    let (values, picked) = held(inputs);
    let args = form::build_args(&cmd, &values, &picked)?;
    Ok(ClientMessage::InvokeCommand {
        guild_id,
        channel_id,
        bot_pubkey: bot.to_string(),
        command: cmd.id,
        args,
        parent: None,
    })
}

pub(crate) fn command_notes(s: &AppState, channel: Id) -> Vec<CommandNoteRow> {
    s.command_notes
        .iter()
        .filter(|n| n.channel_id == channel)
        .map(|n| CommandNoteRow {
            invocation_id: n.invocation_id.to_string(),
            bot_pubkey: n.bot_pubkey.clone(),
            bot_name: s.display_name(&n.bot_pubkey),
            content: n.content.clone(),
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::protocol::{ActivityManifest, CommandOption, GuildLook, Member};

    fn member(guild: Id, pubkey: &str, bot: bool, online: bool) -> Member {
        serde_json::from_value(serde_json::json!({
            "guild_id": guild,
            "user": {"pubkey": pubkey, "username": format!("user-{pubkey}")},
            "online": online,
            "bot": bot,
        }))
        .unwrap()
    }

    fn roller() -> BotCommand {
        BotCommand::new("roll", "Roll")
            .option(CommandOption::choice(
                "die",
                "Die",
                &[("d6", "D6"), ("d20", "D20")],
            ))
            .option(CommandOption::integer("times", "Times", 1, 5).shown_when("die", &["d20"]))
            .option(CommandOption::text("note", "Note", 40).optional())
            .option(CommandOption::members("who", "Who", 1, 2).optional())
    }

    fn with_bot(online: bool) -> (AppState, Id, Id) {
        let mut s = AppState::empty();
        let guild = Id::new_v4();
        let channel = Id::new_v4();
        s.channels.push(
            serde_json::from_value(serde_json::json!({
                "id": channel, "guild_id": guild, "name": "general", "kind": "text", "position": 0,
            }))
            .unwrap(),
        );
        s.selected_guild = Some(guild);
        s.selected_channel = Some(channel);
        s.members.push(member(guild, "bot", true, online));
        s.members.push(member(guild, &"a".repeat(64), false, true));
        s.bot_commands.insert("bot".into(), vec![roller()]);
        (s, guild, channel)
    }

    fn input(id: &str, value: &str) -> CommandInput {
        CommandInput {
            id: id.into(),
            value: value.into(),
            members: Vec::new(),
        }
    }

    #[test]
    fn a_command_set_carries_every_field_kind_and_its_condition() {
        let (s, guild, channel) = with_bot(true);
        let set = bot_commands(&s, guild, "bot").unwrap();
        assert!(set.usable);
        assert_eq!(set.channel_id, Some(channel.to_string()));
        let fields = &set.commands[0].fields;
        assert!(
            matches!(fields[0].kind, CommandFieldKind::Choice { ref choices } if choices.len() == 2)
        );
        assert_eq!(fields[1].kind, CommandFieldKind::Integer { min: 1, max: 5 });
        assert_eq!(
            fields[1].when,
            Some(FieldShownWhen {
                option: "die".into(),
                any_of: vec!["d20".into()],
            })
        );
        assert_eq!(fields[2].kind, CommandFieldKind::Text { max_len: 40 });
        assert_eq!(fields[3].kind, CommandFieldKind::Members { min: 1, max: 2 });
        assert!(bot_commands(&s, guild, "nobody").is_none());
        let (offline, guild, _) = with_bot(false);
        assert!(!bot_commands(&offline, guild, "bot").unwrap().usable);
    }

    #[test]
    fn the_dialog_shows_fields_for_the_choice_held() {
        let (s, guild, _) = with_bot(true);
        let d = command_dialog(&s, guild, "bot", "roll", &[]).unwrap();
        assert_eq!(d.defaults, [input("die", "d6")]);
        assert_eq!(d.shown, ["die", "note", "who"]);
        let d = command_dialog(&s, guild, "bot", "roll", &[input("die", "d20")]).unwrap();
        assert_eq!(d.shown, ["die", "times", "note", "who"]);
        assert!(d.runnable);
    }

    #[test]
    fn run_checks_the_form_as_the_dialog_does() {
        let (s, guild, channel) = with_bot(true);
        let bad = invocation(
            &s,
            guild,
            channel,
            "bot",
            "roll",
            &[input("die", "d20"), input("times", "lots")],
        );
        assert!(
            matches!(bad, Err(CoreError::Failed { detail }) if detail == "Times must be a whole number")
        );
        let mut who = input("who", "");
        who.members = vec!["a".repeat(64)];
        let Ok(ClientMessage::InvokeCommand { args, .. }) = invocation(
            &s,
            guild,
            channel,
            "bot",
            "roll",
            &[input("die", "d20"), input("times", "3"), who],
        ) else {
            panic!("a good form is sent");
        };
        assert_eq!(args.len(), 3);
        let (offline, guild, channel) = with_bot(false);
        assert!(
            invocation(
                &offline,
                guild,
                channel,
                "bot",
                "roll",
                &[input("die", "d6")]
            )
            .is_err()
        );
    }

    #[test]
    fn the_people_picker_leaves_out_bots_and_whoever_is_picked() {
        let (s, guild, _) = with_bot(true);
        assert_eq!(command_people(&s, guild, "", &[]).len(), 1);
        assert!(command_people(&s, guild, "", &["a".repeat(64)]).is_empty());
        assert!(command_people(&s, guild, "zzz", &[]).is_empty());
    }

    #[test]
    fn a_private_answer_is_listed_for_its_channel_only() {
        let (mut s, _, channel) = with_bot(true);
        s.command_notes.push(crate::state::CommandNote {
            invocation_id: Id::new_v4(),
            bot_pubkey: "bot".into(),
            channel_id: channel,
            content: "6".into(),
        });
        assert_eq!(command_notes(&s, channel)[0].content, "6");
        assert!(command_notes(&s, Id::new_v4()).is_empty());
    }

    fn manifest(version: u64, permissions: Vec<Grant>) -> AppManifest {
        AppManifest {
            name: "RPS".into(),
            description: "Best of three".into(),
            icon: "✊".into(),
            version,
            permissions,
            intents: vec![Wanted::MessageContent],
            commands: vec![roller()],
            agent: None,
            activity: Some(ActivityManifest {
                sha256: "ab".repeat(32),
                capabilities: vec![Capability::UserRead],
                max_players: 2,
                url: None,
            }),
        }
    }

    #[test]
    fn an_install_and_its_consent_say_what_is_granted_and_what_widens() {
        let mut s = AppState::empty();
        let guild = Id::new_v4();
        let pinned = manifest(1, vec![Grant::SendMessages]);
        s.integrations.insert(
            guild,
            vec![BotInstall {
                guild_id: guild,
                bot_pubkey: "app".into(),
                name: "RPS".into(),
                permissions: vec![Grant::SendMessages],
                intents: vec![Wanted::MessageContent],
                may_call: vec![],
                app: Some(pinned),
                pending: Some(manifest(2, vec![Grant::SendMessages, Grant::AddReactions])),
                look: GuildLook::default(),
                access: Default::default(),
            }],
        );
        let snap = integrations(&s, guild, None, None);
        let row = &snap.installs[0];
        assert_eq!(row.version, Some(1));
        assert_eq!(row.bundle_sha256.as_deref(), Some("ab".repeat(32).as_str()));
        assert!(row.intents[0].privileged);
        let update = row.update.as_ref().unwrap();
        assert_eq!((update.version, update.asks_more.len()), (2, 1));
        let wider = manifest(3, vec![Grant::SendMessages, Grant::ManageXp]);
        let c = consent_record(&s, guild, "app", &wider, "{}", None);
        assert_eq!(c.installed_version, Some(1));
        assert_eq!(c.widens, ["Manage experience"]);
        assert_eq!(c.commands, ["Roll"]);
        assert!(c.privileged && !c.asks_nothing && !c.unreachable);
        assert_eq!(c.capabilities[0].capability, ActivityCapability::UserRead);
        assert!(snap.lookup.is_none());
    }

    #[test]
    fn a_lookup_moves_from_looking_to_what_came_back() {
        let mut s = AppState::empty();
        let guild = Id::new_v4();
        let key = "b".repeat(64);
        let state = |s: &AppState| integrations(s, guild, Some(&key), None).lookup.unwrap();
        assert!(matches!(state(&s), AppLookup::Looking { .. }));
        s.app_manifest_events.insert(key.clone(), None);
        assert!(matches!(state(&s), AppLookup::NotOnHost { .. }));
        s.app_manifest_events
            .insert(key.clone(), Some("not json".into()));
        assert!(matches!(state(&s), AppLookup::Refused { .. }));
    }
}
