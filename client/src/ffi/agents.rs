//! Agents (`AgentsDialog`): mine, run on this device, and the operator's
//! server agents; the editor's save, delete, pause, stop-here, models and Try
//! it; and adding one of mine to a guild through the app consent (`MyAgentsSection`).

use super::apps::{AppConsent, consent_record};
use super::*;
use crate::agent_editor::{self as editor, Light, LookDraft};
use crate::agents::{AgentEntry, Agents, Preset, RunState, ServerRef};
use crate::protocol::{AppManifest, ServerAgentView};

const NO_AGENT: &str = "That agent is no longer here.";
pub(super) const NOT_OPERATOR: &str = "Only this server's operator can do that.";
const NO_PLACE_HERE: &str = "This server has no address an agent could connect to.";

/// The consent open in Integrations' "Your agents": guild, and what it would install.
pub(super) type AgentConsentSlot = RefCell<Option<(Id, String, AppManifest, String)>>;

/// `agents::Preset`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum AgentPreset {
    Anthropic,
    OpenAi,
    OpenRouter,
    Groq,
    Ollama,
    Custom,
    /// A coding agent on this computer; never offered on a phone or for a server agent.
    Acp,
}

#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct PresetChoice {
    pub preset: AgentPreset,
    pub label: String,
    /// An API key is asked for.
    pub needs_key: bool,
    /// The address field is shown (Ollama, Other).
    pub editable_address: bool,
    /// What a switch to it puts in the model and address fields.
    pub default_model: String,
    pub base_url: String,
}

/// The dot beside an agent or a place it runs.
#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum AgentLight {
    Off,
    Busy,
    On,
    Failed,
}

/// `agents::ServerRef`: where one of my agents runs.
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Enum)]
pub enum AgentPlace {
    /// The server this device hosts, while it hosts.
    SelfHost,
    Dial {
        url: String,
        label: String,
    },
    /// My direct messages, over my relays.
    Dms,
}

#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct AgentRun {
    pub place: AgentPlace,
    pub label: String,
    pub light: AgentLight,
    /// "Not running", "Connecting…", "Online", "Retrying in Ns: why", or why it stopped.
    pub status: String,
}

#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct AgentRow {
    pub pubkey: String,
    pub name: String,
    pub preset: AgentPreset,
    /// Under its name in the list.
    pub model: String,
    /// The best of its runs' lights.
    pub light: AgentLight,
    /// Off after Pause: nothing runs.
    pub enabled: bool,
    pub answer_dms: bool,
    /// DMs first when it answers them, then each server it was added to.
    pub runs: Vec<AgentRun>,
}

/// An agent the operator runs inside the server.
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct ServerAgentRow {
    pub pubkey: String,
    pub name: String,
    pub model: String,
    pub online: bool,
    pub status: String,
}

#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct AgentsPanel {
    /// Mine, kept on this device and run while the app is open.
    pub mine: Vec<AgentRow>,
    /// Operator of a live server: the server agents list and New server agent.
    pub operator: bool,
    pub server: Vec<ServerAgentRow>,
    /// The presets an agent of mine may use on this device.
    pub presets: Vec<PresetChoice>,
    /// Those a server agent may use.
    pub server_presets: Vec<PresetChoice>,
}

/// The editor's fields, both kinds of agent.
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct AgentForm {
    pub name: String,
    pub prompt: String,
    pub preset: AgentPreset,
    pub model: String,
    pub base_url: String,
    /// `Acp` only: the program and its arguments.
    pub acp_command: String,
    pub per_member_per_hour: u32,
    pub daily_tokens: u64,
    /// Mine only: answers my direct messages.
    pub answer_dms: bool,
    /// Mine only: the other keys it answers in DMs, one per line (npub or hex).
    pub dm_allow: String,
    /// A `data:` URL (from `profile_picture`) or a `media:` sentinel the server holds.
    pub avatar: Option<String>,
    pub banner: Option<String>,
    pub bio: String,
}

#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct AgentEditor {
    /// `None` for a new agent.
    pub pubkey: Option<String>,
    pub form: AgentForm,
    /// An API key is sealed on this device for it. The key itself never leaves the core.
    pub key_set: bool,
    pub key_placeholder: String,
    /// "Members are told that what it reads is sent to {0}": the {0}.
    pub disclosed: String,
    /// As saved: Pause or Resume, and Message it.
    pub enabled: bool,
    pub answers_dms: bool,
    pub runs: Vec<AgentRun>,
}

#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct GuildChoice {
    pub guild_id: String,
    pub name: String,
}

#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct ServerAgentEditor {
    pub pubkey: Option<String>,
    pub form: AgentForm,
    /// The guilds it is installed in (ids).
    pub guilds: Vec<String>,
    /// Offered to other guilds' admins.
    pub offered: bool,
    /// Tokens a day any one guild may spend; 0 leaves only the agent's own cap.
    pub guild_daily_tokens: u64,
    pub key_placeholder: String,
    pub disclosed: String,
    /// "Online" or the server's status line; `None` for a new one.
    pub status: Option<String>,
    pub online: bool,
    /// The guilds it may be installed in: those I manage.
    pub manageable: Vec<GuildChoice>,
}

/// Integrations' "Your agents".
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct GuildAgent {
    pub pubkey: String,
    pub name: String,
    pub model: String,
    pub installed: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct GuildAgents {
    pub mine: Vec<GuildAgent>,
    /// This session has an address an agent could connect to: Add here is enabled.
    pub can_add_here: bool,
}

/// Whom "Members are told that what it reads is sent to {0}" names, for the form as it stands.
#[uniffi::export]
pub fn agent_disclosed(preset: AgentPreset, base_url: String) -> String {
    preset_of(preset).disclosed(&base_url)
}

#[uniffi::export]
impl Core {
    /// As the dialog opening: an operator's client asks for the server agents.
    pub async fn open_agents(&self) -> Answer<()> {
        self.run(|inner| async move {
            let state = inner.state()?;
            if operator(&state.peek()) {
                inner.gateway()?.send(ClientMessage::FetchServerAgents);
            }
            Ok(())
        })
        .await
    }

    pub async fn agents(&self) -> Answer<AgentsPanel> {
        self.run(|inner| async move {
            let (state, agents) = (inner.state()?, inner.account()?.agents().clone());
            let list = agents.list.peek().clone();
            let runs = agents.runs.peek().clone();
            Ok(panel(&state.read(), &list, &runs))
        })
        .await
    }

    /// The editor for one of mine; `None` starts a new one.
    pub async fn agent_editor(&self, pubkey: Option<String>) -> Answer<AgentEditor> {
        self.run(move |inner| async move {
            let agents = inner.account()?.agents().clone();
            let (entry, is_new) = match pubkey.as_deref() {
                None => (AgentEntry::draft(), true),
                Some(key) => (find(&agents, key)?, false),
            };
            let owner = agents.owner.clone();
            let (loaded, key_set) = {
                let (owner, entry) = (owner, entry.clone());
                tokio::task::spawn_blocking(move || {
                    let look = LookDraft::load(&owner, &entry.look);
                    let key_set = !is_new
                        && crate::agents::store::unseal(&owner, &entry.pubkey)
                            .is_ok_and(|s| !s.api_key.is_empty());
                    (look, key_set)
                })
                .await
                .map_err(|e| CoreError::from(e.to_string()))?
            };
            let runs = agents.runs.peek().clone();
            Ok(AgentEditor {
                pubkey: (!is_new).then(|| entry.pubkey.clone()),
                form: form_record(&entry, &loaded),
                key_set,
                key_placeholder: editor::key_placeholder(is_new, entry.preset),
                disclosed: entry.preset.disclosed(&entry.base_url),
                enabled: entry.enabled,
                answers_dms: entry.answer_dms,
                runs: agent_runs(&entry, &runs),
            })
        })
        .await
    }

    /// Create (`pubkey` null) or Save; answers the agent's key. A blank
    /// `api_key` keeps the one sealed on this device.
    pub async fn save_agent(
        &self,
        pubkey: Option<String>,
        form: AgentForm,
        api_key: String,
    ) -> Answer<String> {
        self.run(move |inner| async move {
            let agents = inner.account()?.agents().clone();
            let is_new = pubkey.is_none();
            let base = match pubkey.as_deref() {
                None => AgentEntry::draft(),
                Some(key) => find(&agents, key)?,
            };
            let (entry, look) = entry_of(base, &form);
            let next = editor::prepare(&entry, &form.dm_allow, &api_key, is_new)?;
            let saved = editor::commit(&agents, next, api_key, is_new, look).await?;
            Ok(saved.pubkey)
        })
        .await
    }

    pub async fn delete_agent(&self, pubkey: String) -> Answer<()> {
        self.run(move |inner| async move {
            let agents = inner.account()?.agents().clone();
            find(&agents, &pubkey)?;
            Ok(editor::delete(&agents, &pubkey)?)
        })
        .await
    }

    /// Resume (`true`) or Pause (`false`): every run starts or stops.
    pub async fn set_agent_enabled(&self, pubkey: String, enabled: bool) -> Answer<()> {
        self.run(move |inner| async move {
            let agents = inner.account()?.agents().clone();
            find(&agents, &pubkey)?;
            Ok(editor::set_enabled(&agents, &pubkey, enabled)?)
        })
        .await
    }

    /// Stop here: the place leaves its list; a guild keeps the install.
    pub async fn stop_agent_on(&self, pubkey: String, place: AgentPlace) -> Answer<()> {
        self.run(move |inner| async move {
            let agents = inner.account()?.agents().clone();
            find(&agents, &pubkey)?;
            Ok(editor::remove_server(&agents, &pubkey, &place_of(place))?)
        })
        .await
    }

    /// List: the provider's models for the form as it stands. `server` is a
    /// server agent's editor, whose key this device never holds.
    pub async fn agent_models(
        &self,
        pubkey: Option<String>,
        form: AgentForm,
        api_key: String,
        server: bool,
    ) -> Answer<Vec<String>> {
        self.run(move |inner| async move {
            let (owner, draft) = draft_for(&inner, pubkey, &form, server)?;
            Ok(editor::models(owner, draft, api_key).await?)
        })
        .await
    }

    /// Try it: the reply, awaited, to `question` asked as if I mentioned it.
    pub async fn try_agent(
        &self,
        pubkey: Option<String>,
        form: AgentForm,
        api_key: String,
        question: String,
        server: bool,
    ) -> Answer<String> {
        let question = question.trim().to_string();
        self.run(move |inner| async move {
            let me = inner.account()?.identity().display_name.clone();
            let (owner, draft) = draft_for(&inner, pubkey, &form, server)?;
            Ok(editor::try_reply(owner, me, draft, api_key, question).await?)
        })
        .await
    }

    /// Message it: opens the DM with an agent that answers them.
    pub async fn message_agent(&self, pubkey: String) -> Answer<()> {
        self.run(move |inner| async move {
            let account = inner.account()?;
            account
                .nostr()
                .send(crate::nostr::service::NostrCmd::Open { peer: pubkey });
            account.state().write().agents_open = false;
            Ok(())
        })
        .await
    }

    /// A server agent's editor (operator only); `None` starts a new one.
    pub async fn server_agent_editor(&self, pubkey: Option<String>) -> Answer<ServerAgentEditor> {
        self.run(move |inner| async move {
            let state = inner.state()?;
            let s = state.read();
            if !operator(&s) {
                return Err(NOT_OPERATOR.into());
            }
            let view = match pubkey.as_deref() {
                None => None,
                Some(key) => Some(server_view(&s, key)?),
            };
            Ok(server_editor(&s, view.as_ref()))
        })
        .await
    }

    /// A server agent's Create (`pubkey` null) or Save. The key goes up once
    /// and never comes back; the look only when it moved.
    pub async fn save_server_agent(
        &self,
        pubkey: Option<String>,
        form: AgentForm,
        guilds: Vec<String>,
        offered: bool,
        guild_daily_tokens: u64,
        api_key: String,
    ) -> Answer<()> {
        let guilds = guilds.iter().map(|g| id(g)).collect::<Answer<Vec<_>>>()?;
        self.run(move |inner| async move {
            let (state, gateway) = (inner.state()?, inner.gateway()?);
            let message = {
                let s = state.read();
                if !operator(&s) {
                    return Err(NOT_OPERATOR.into());
                }
                let view = match pubkey.as_deref() {
                    None => None,
                    Some(key) => Some(server_view(&s, key)?),
                };
                let base = view
                    .as_ref()
                    .map(AgentEntry::from_server)
                    .unwrap_or_else(AgentEntry::draft);
                let (entry, look) = entry_of(base, &form);
                let worn = editor::worn_look(&s, view.as_ref());
                editor::server_save(
                    pubkey.clone(),
                    &entry,
                    guilds,
                    offered,
                    guild_daily_tokens,
                    &api_key,
                    view.is_none(),
                    (look != worn).then(|| look.wire()),
                )?
            };
            gateway.send(message);
            Ok(())
        })
        .await
    }

    pub async fn delete_server_agent(&self, pubkey: String) -> Answer<()> {
        self.run(move |inner| async move {
            if !operator(&inner.state()?.peek()) {
                return Err(NOT_OPERATOR.into());
            }
            inner
                .gateway()?
                .send(ClientMessage::DeleteServerAgent { pubkey });
            Ok(())
        })
        .await
    }

    /// Integrations' "Your agents" for a guild.
    pub async fn guild_agents(&self, guild_id: String) -> Answer<GuildAgents> {
        let guild = id(&guild_id)?;
        self.run(move |inner| async move {
            let (state, agents) = (inner.state()?, inner.account()?.agents().clone());
            let mode = inner.session_mode();
            let s = state.read();
            let here = crate::agents::current_server(mode.as_ref(), &s);
            Ok(guild_agents(&s, guild, &agents.list.peek(), here.is_some()))
        })
        .await
    }

    /// Add here: my agent's manifest, signed with its key, as the consent shows it.
    pub async fn agent_consent(&self, guild_id: String, pubkey: String) -> Answer<AppConsent> {
        let guild = id(&guild_id)?;
        self.run(move |inner| async move {
            let agents = inner.account()?.agents().clone();
            let entry = find(&agents, &pubkey)?;
            if crate::agents::current_server(inner.session_mode().as_ref(), &inner.state()?.peek())
                .is_none()
            {
                return Err(NO_PLACE_HERE.into());
            }
            let owner = agents.owner.clone();
            let (key, manifest, event) =
                tokio::task::spawn_blocking(move || editor::sign_for_consent(&owner, &entry))
                    .await
                    .map_err(|e| CoreError::from(e.to_string()))??;
            let mode = inner.session_mode();
            let state = inner.state()?;
            let s = state.read();
            let address = crate::app_install::notice_address(&s, mode.as_ref());
            let consent = consent_record(&s, guild, &key, &manifest, &event, address.as_deref());
            *inner.agent_consent.borrow_mut() = Some((guild, key, manifest, event));
            Ok(consent)
        })
        .await
    }

    /// Approve and install the consent `agent_consent` showed; this server then
    /// joins the places it runs.
    pub async fn install_agent(&self, guild_id: String, pubkey: String) -> Answer<()> {
        let guild = id(&guild_id)?;
        self.run(move |inner| async move {
            let held = inner.agent_consent.borrow_mut().take();
            let Some((_, _, manifest, event)) =
                held.filter(|(g, key, _, _)| *g == guild && *key == pubkey)
            else {
                return Err(super::apps::NOT_LOOKED_UP.into());
            };
            let (mut state, gateway) = (inner.state()?, inner.gateway()?);
            let agents = inner.account()?.agents().clone();
            let mode = inner.session_mode();
            let (address, here) = {
                let s = state.read();
                (
                    crate::app_install::notice_address(&s, mode.as_ref()),
                    crate::agents::current_server(mode.as_ref(), &s),
                )
            };
            if let Some(curator) = crate::app_install::blocked_by(&state.peek(), guild, &pubkey) {
                return Err(super::apps::blocked_message(&curator).into());
            }
            if let Some(p) =
                crate::app_install::install(&gateway, guild, &pubkey, &manifest, &event, address)
            {
                state.write().app_notices.push(p);
            }
            Ok(editor::added_here(&agents, &pubkey, here)?)
        })
        .await
    }
}

fn operator(s: &AppState) -> bool {
    s.is_operator && s.server_session() == ServerSession::Live
}

fn find(agents: &Agents, key: &str) -> Answer<AgentEntry> {
    agents
        .list
        .peek()
        .iter()
        .find(|e| e.pubkey == key)
        .cloned()
        .ok_or_else(|| NO_AGENT.into())
}

fn server_view(s: &AppState, key: &str) -> Answer<ServerAgentView> {
    s.server_agents
        .iter()
        .find(|v| v.pubkey == key)
        .cloned()
        .ok_or_else(|| NO_AGENT.into())
}

/// The form as the editor's draft: the saved entry with the fields replaced.
fn draft_for(
    inner: &Inner,
    pubkey: Option<String>,
    form: &AgentForm,
    server: bool,
) -> Answer<(Option<String>, AgentEntry)> {
    if server {
        let s = inner.state()?;
        let s = s.peek();
        let base = match pubkey.as_deref() {
            None => AgentEntry::draft(),
            Some(key) => AgentEntry::from_server(&server_view(&s, key)?),
        };
        return Ok((None, entry_of(base, form).0));
    }
    let agents = inner.account()?.agents().clone();
    let base = match pubkey.as_deref() {
        None => AgentEntry::draft(),
        Some(key) => find(&agents, key)?,
    };
    Ok((Some(agents.owner.clone()), entry_of(base, form).0))
}

pub(crate) fn preset_record(p: Preset) -> AgentPreset {
    match p {
        Preset::Anthropic => AgentPreset::Anthropic,
        Preset::OpenAi => AgentPreset::OpenAi,
        Preset::OpenRouter => AgentPreset::OpenRouter,
        Preset::Groq => AgentPreset::Groq,
        Preset::Ollama => AgentPreset::Ollama,
        Preset::Custom => AgentPreset::Custom,
        Preset::Acp => AgentPreset::Acp,
    }
}

fn preset_of(p: AgentPreset) -> Preset {
    match p {
        AgentPreset::Anthropic => Preset::Anthropic,
        AgentPreset::OpenAi => Preset::OpenAi,
        AgentPreset::OpenRouter => Preset::OpenRouter,
        AgentPreset::Groq => Preset::Groq,
        AgentPreset::Ollama => Preset::Ollama,
        AgentPreset::Custom => Preset::Custom,
        AgentPreset::Acp => Preset::Acp,
    }
}

fn light_record(l: Light) -> AgentLight {
    match l {
        Light::Off => AgentLight::Off,
        Light::Busy => AgentLight::Busy,
        Light::On => AgentLight::On,
        Light::Failed => AgentLight::Failed,
    }
}

fn place_record(p: &ServerRef) -> AgentPlace {
    match p {
        ServerRef::SelfHost => AgentPlace::SelfHost,
        ServerRef::Dial { url, label } => AgentPlace::Dial {
            url: url.clone(),
            label: label.clone(),
        },
        ServerRef::Dms => AgentPlace::Dms,
    }
}

fn place_of(p: AgentPlace) -> ServerRef {
    match p {
        AgentPlace::SelfHost => ServerRef::SelfHost,
        AgentPlace::Dial { url, label } => ServerRef::Dial { url, label },
        AgentPlace::Dms => ServerRef::Dms,
    }
}

pub(crate) fn presets(on_device: bool) -> Vec<PresetChoice> {
    Preset::offered(on_device)
        .into_iter()
        .map(|p| PresetChoice {
            preset: preset_record(p),
            label: editor::preset_label(p),
            needs_key: p.needs_key(),
            editable_address: p.editable_address(),
            default_model: p.default_model().to_string(),
            base_url: p.base_url().to_string(),
        })
        .collect()
}

pub(crate) fn agent_runs(
    e: &AgentEntry,
    runs: &std::collections::HashMap<crate::agents::service::RunKey, RunState>,
) -> Vec<AgentRun> {
    let dms = e.answer_dms.then_some(ServerRef::Dms);
    dms.iter()
        .chain(e.servers.iter())
        .map(|place| {
            let run = runs.get(&(e.pubkey.clone(), place.clone()));
            AgentRun {
                place: place_record(place),
                label: place.label(),
                light: light_record(editor::run_light(run)),
                status: editor::describe(run),
            }
        })
        .collect()
}

pub(crate) fn panel(
    s: &AppState,
    list: &[AgentEntry],
    runs: &std::collections::HashMap<crate::agents::service::RunKey, RunState>,
) -> AgentsPanel {
    let operator = operator(s);
    AgentsPanel {
        mine: list
            .iter()
            .map(|e| AgentRow {
                pubkey: e.pubkey.clone(),
                name: e.name.clone(),
                preset: preset_record(e.preset),
                model: e.model.clone(),
                light: light_record(editor::light_of(runs, &e.pubkey)),
                enabled: e.enabled,
                answer_dms: e.answer_dms,
                runs: agent_runs(e, runs),
            })
            .collect(),
        operator,
        server: if operator {
            s.server_agents
                .iter()
                .map(|v| ServerAgentRow {
                    pubkey: v.pubkey.clone(),
                    name: v.spec.name.clone(),
                    model: v.spec.model.clone(),
                    online: v.online,
                    status: editor::server_status(Some(v)).unwrap_or_default(),
                })
                .collect()
        } else {
            Vec::new()
        },
        presets: presets(true),
        server_presets: presets(false),
    }
}

fn form_record(e: &AgentEntry, look: &LookDraft) -> AgentForm {
    AgentForm {
        name: e.name.clone(),
        prompt: e.prompt.clone(),
        preset: preset_record(e.preset),
        model: e.model.clone(),
        base_url: e.base_url.clone(),
        acp_command: e.acp_command.clone(),
        per_member_per_hour: e.per_member_per_hour,
        daily_tokens: e.daily_tokens,
        answer_dms: e.answer_dms,
        dm_allow: e.dm_allow.join("\n"),
        avatar: look.avatar.clone(),
        banner: look.banner.clone(),
        bio: look.bio.clone(),
    }
}

/// The editor's form over a saved entry, and its look draft. The number
/// fields hold their floors as the inputs do.
pub(crate) fn entry_of(mut e: AgentEntry, f: &AgentForm) -> (AgentEntry, LookDraft) {
    e.name = f.name.clone();
    e.prompt = f.prompt.clone();
    e.preset = preset_of(f.preset);
    e.model = f.model.clone();
    e.base_url = f.base_url.clone();
    e.acp_command = f.acp_command.clone();
    e.per_member_per_hour = f.per_member_per_hour.max(1);
    e.daily_tokens = f.daily_tokens.max(1000);
    e.answer_dms = f.answer_dms;
    let look = LookDraft {
        avatar: f.avatar.clone(),
        banner: f.banner.clone(),
        bio: f.bio.clone(),
    };
    (e, look)
}

pub(crate) fn server_editor(s: &AppState, view: Option<&ServerAgentView>) -> ServerAgentEditor {
    let entry = view
        .map(AgentEntry::from_server)
        .unwrap_or_else(AgentEntry::draft);
    let worn = editor::worn_look(s, view);
    ServerAgentEditor {
        pubkey: view.map(|v| v.pubkey.clone()),
        form: form_record(&entry, &worn),
        guilds: view
            .map(|v| v.spec.guilds.iter().map(Id::to_string).collect())
            .unwrap_or_default(),
        offered: view.is_some_and(|v| v.spec.offered),
        guild_daily_tokens: view.map_or(0, |v| v.spec.guild_daily_tokens),
        key_placeholder: editor::server_key_placeholder(view),
        disclosed: entry.preset.disclosed(&entry.base_url),
        status: editor::server_status(view),
        online: view.is_some_and(|v| v.online),
        manageable: editor::manageable_guilds(s)
            .into_iter()
            .map(|(id, name)| GuildChoice {
                guild_id: id.to_string(),
                name,
            })
            .collect(),
    }
}

pub(crate) fn guild_agents(
    s: &AppState,
    guild: Id,
    list: &[AgentEntry],
    can_add_here: bool,
) -> GuildAgents {
    let installed = |key: &str| {
        s.integrations
            .get(&guild)
            .is_some_and(|bots| bots.iter().any(|b| b.bot_pubkey == key))
    };
    GuildAgents {
        mine: list
            .iter()
            .map(|e| GuildAgent {
                pubkey: e.pubkey.clone(),
                name: e.name.clone(),
                model: e.model.clone(),
                installed: installed(&e.pubkey),
            })
            .collect(),
        can_add_here,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::agents::service::RunKey;
    use discordia_agent::Status;
    use std::collections::HashMap;

    fn form() -> AgentForm {
        let (entry, look) = (AgentEntry::draft(), LookDraft::default());
        form_record(&entry, &look)
    }

    #[test]
    fn a_server_agent_is_never_offered_the_coding_agent() {
        assert!(!presets(false).iter().any(|p| p.preset == AgentPreset::Acp));
        let on_device = presets(true).iter().any(|p| p.preset == AgentPreset::Acp);
        assert_eq!(
            on_device,
            !cfg!(any(target_os = "android", target_os = "ios"))
        );
        let custom = presets(true)
            .into_iter()
            .find(|p| p.preset == AgentPreset::Custom)
            .unwrap();
        assert!(custom.editable_address && !custom.needs_key);
    }

    #[test]
    fn the_disclosure_follows_the_provider_and_address_as_typed() {
        assert_eq!(agent_disclosed(AgentPreset::Groq, String::new()), "Groq");
        assert_eq!(
            agent_disclosed(AgentPreset::Custom, "http://llm.lan:8080/v1".into()),
            "llm.lan"
        );
        assert_eq!(
            agent_disclosed(AgentPreset::Ollama, "not a url".into()),
            "a custom server"
        );
    }

    #[test]
    fn the_form_holds_the_number_fields_at_their_floors() {
        let mut f = form();
        f.name = "Helper".into();
        f.per_member_per_hour = 0;
        f.daily_tokens = 5;
        f.bio = "hi".into();
        let (entry, look) = entry_of(AgentEntry::draft(), &f);
        assert_eq!((entry.per_member_per_hour, entry.daily_tokens), (1, 1000));
        assert_eq!((entry.name.as_str(), look.bio.as_str()), ("Helper", "hi"));
    }

    #[test]
    fn a_row_shows_its_dms_first_then_each_server_with_its_light() {
        let mut e = AgentEntry::draft();
        e.pubkey = "a".into();
        e.model = "claude-test".into();
        e.answer_dms = true;
        let dial = ServerRef::Dial {
            url: "wss://x".into(),
            label: "x".into(),
        };
        e.servers = vec![dial.clone()];
        let mut runs: HashMap<RunKey, RunState> = HashMap::new();
        runs.insert(("a".into(), dial), RunState::Agent(Status::Online));
        runs.insert(
            ("a".into(), ServerRef::Dms),
            RunState::Stopped("no key".into()),
        );
        let panel = panel(&AppState::empty(), &[e], &runs);
        let row = &panel.mine[0];
        assert_eq!(row.model, "claude-test");
        assert_eq!(row.light, AgentLight::On);
        assert_eq!(row.runs[0].place, AgentPlace::Dms);
        assert_eq!(
            (row.runs[0].light, row.runs[0].status.as_str()),
            (AgentLight::Failed, "no key")
        );
        assert_eq!(
            (row.runs[1].light, row.runs[1].label.as_str()),
            (AgentLight::On, "x")
        );
        assert!(!panel.operator && panel.server.is_empty());
    }

    #[test]
    fn a_guild_lists_my_agents_with_whether_they_are_installed_there() {
        let mut s = AppState::empty();
        let guild = Id::new_v4();
        let mut e = AgentEntry::draft();
        e.pubkey = "a".into();
        e.model = "llama".into();
        s.integrations.insert(
            guild,
            vec![crate::protocol::BotInstall {
                guild_id: guild,
                bot_pubkey: "a".into(),
                name: "A".into(),
                permissions: vec![],
                intents: vec![],
                may_call: vec![],
                app: None,
                pending: None,
                look: Default::default(),
                access: Default::default(),
            }],
        );
        let here = guild_agents(&s, guild, &[e], false);
        assert!(here.mine[0].installed && !here.can_add_here);
        assert_eq!(here.mine[0].model, "llama");
        let new = server_editor(&s, None);
        assert!(new.pubkey.is_none() && new.status.is_none() && new.manageable.is_empty());
    }
}
