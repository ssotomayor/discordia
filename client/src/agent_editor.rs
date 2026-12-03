//! The Agents panel's logic (`features::agents`): what a run's light and line
//! say, the editor's save, delete, pause, stop-here, models and Try it, a server
//! agent's save, and signing one's own agent for a guild's consent.

use std::collections::HashMap;

use discordia_agent::{ApiKey, Harness, Http, Prompt, Role, Status, Turn};
use discordia_bot::BotIdentity;
use zeroize::Zeroizing;

use crate::agents::service::RunKey;
use crate::agents::{AgentEntry, Agents, Preset, RunState, Secrets, ServerRef, store};
use crate::protocol::{
    AppManifest, ClientMessage, Id, Permission, ServerAgentSpec, ServerAgentView,
};
use crate::state::AppState;
use crate::store::prelude::*;

pub fn preset_label(p: Preset) -> String {
    match p {
        Preset::Anthropic => "Anthropic".into(),
        Preset::OpenAi => "OpenAI".into(),
        Preset::OpenRouter => "OpenRouter".into(),
        Preset::Groq => "Groq".into(),
        Preset::Ollama => crate::i18n::text("Ollama (this computer)", &[]),
        Preset::Custom => crate::i18n::text("Other (OpenAI-compatible)", &[]),
        Preset::Acp => crate::i18n::text("Coding agent on this computer (ACP)", &[]),
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Light {
    Off,
    Busy,
    On,
    Failed,
}

pub fn light_of(runs: &HashMap<RunKey, RunState>, agent: &str) -> Light {
    let mut best = Light::Off;
    for (key, run) in runs {
        if key.0 != agent {
            continue;
        }
        let light = match run {
            RunState::Agent(Status::Online) => Light::On,
            RunState::Agent(_) => Light::Busy,
            RunState::Stopped(_) => Light::Failed,
        };
        best = match (best, light) {
            (Light::On, _) | (_, Light::On) => Light::On,
            (Light::Busy, _) | (_, Light::Busy) => Light::Busy,
            (Light::Failed, _) | (_, Light::Failed) => Light::Failed,
            _ => Light::Off,
        };
    }
    best
}

pub fn describe(run: Option<&RunState>) -> String {
    match run {
        None => crate::i18n::text("Not running", &[]),
        Some(RunState::Agent(Status::Connecting)) => crate::i18n::text("Connecting…", &[]),
        Some(RunState::Agent(Status::Online)) => crate::i18n::text("Online", &[]),
        Some(RunState::Agent(Status::Retrying { error, in_secs })) => crate::i18n::text(
            "Retrying in {0}s: {1}",
            &[in_secs.to_string(), error.clone()],
        ),
        Some(RunState::Stopped(why)) => why.clone(),
    }
}

/// The typed key, or else the one sealed on this device for this agent.
/// `owner` is `None` for a server agent, whose key this device never sees.
pub async fn api_key_for(
    owner: Option<String>,
    agent: String,
    typed: String,
    needs_key: bool,
) -> Result<String, String> {
    let typed = typed.trim().to_string();
    match owner {
        Some(owner) if typed.is_empty() && !agent.is_empty() => {
            tokio::task::spawn_blocking(move || store::unseal(&owner, &agent))
                .await
                .map_err(|e| e.to_string())?
                .map(|s| s.api_key.to_string())
        }
        None if typed.is_empty() && needs_key => Err(crate::i18n::text(
            "Type the API key here to do this from this device.",
            &[],
        )),
        _ => Ok(typed),
    }
}

/// A picture is a `data:` URL just picked, or a `media:` address the server holds.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct LookDraft {
    pub avatar: Option<String>,
    pub banner: Option<String>,
    pub bio: String,
}

impl LookDraft {
    /// Blocking: reads the device agent's pictures back from disk.
    pub fn load(owner: &str, saved: &store::SavedLook) -> Self {
        let read = |name: &Option<String>| {
            let bytes = store::picture(owner, name.as_deref()?)?;
            let mime = picture_mime(&bytes)?;
            Some(crate::image_edit::to_data_url(&bytes, mime))
        };
        Self {
            avatar: read(&saved.avatar),
            banner: read(&saved.banner),
            bio: saved.bio.clone(),
        }
    }

    pub fn wire(&self) -> crate::protocol::AgentLook {
        crate::protocol::AgentLook {
            avatar: self.avatar.clone(),
            banner: self.banner.clone(),
            bio: Some(self.bio.trim().to_string()).filter(|b| !b.is_empty()),
        }
    }
}

/// The kinds a bot may send as its picture (`discordia_bot::Bot::set_profile`).
pub fn picture_mime(bytes: &[u8]) -> Option<&'static str> {
    if bytes.starts_with(b"\x89PNG\r\n\x1a\n") {
        Some("image/png")
    } else if bytes.starts_with(&[0xFF, 0xD8, 0xFF]) {
        Some("image/jpeg")
    } else if bytes.starts_with(b"GIF8") {
        Some("image/gif")
    } else if bytes.len() >= 12 && &bytes[..4] == b"RIFF" && &bytes[8..12] == b"WEBP" {
        Some("image/webp")
    } else {
        None
    }
}

/// Blocking: stores what was picked and answers with what the list keeps.
pub fn save_look(owner: &str, draft: &LookDraft) -> Result<store::SavedLook, String> {
    let keep = |picture: &Option<String>| -> Result<Option<String>, String> {
        let Some(url) = picture else { return Ok(None) };
        let bytes = crate::image_edit::data_url_bytes(url);
        if picture_mime(&bytes).is_none() {
            return Err(crate::i18n::text(
                "A picture must be a PNG, JPEG, GIF or WebP.",
                &[],
            ));
        }
        store::put_picture(owner, &bytes).map(Some)
    };
    Ok(store::SavedLook {
        avatar: keep(&draft.avatar)?,
        banner: keep(&draft.banner)?,
        bio: draft.bio.trim().to_string(),
    })
}

/// One run's light, as the editor's list of places draws it.
pub fn run_light(run: Option<&RunState>) -> Light {
    match run {
        Some(RunState::Agent(Status::Online)) => Light::On,
        Some(RunState::Agent(_)) => Light::Busy,
        Some(RunState::Stopped(_)) => Light::Failed,
        None => Light::Off,
    }
}

pub fn key_placeholder(is_new: bool, preset: Preset) -> String {
    if is_new || !preset.needs_key() {
        crate::i18n::text("API key", &[])
    } else {
        crate::i18n::text("Saved on this device. Type to replace it.", &[])
    }
}

/// Save's checks before anything is written: the DM list read as keys, then `problem`.
pub fn prepare(
    form: &AgentEntry,
    dm_raw: &str,
    typed: &str,
    is_new: bool,
) -> Result<AgentEntry, String> {
    let mut next = form.clone();
    next.dm_allow = dm_raw
        .lines()
        .filter_map(|l| crate::identity::pubkey_from_input(l.trim()).ok())
        .collect();
    let typed = typed.trim();
    if let Some(problem) = next.problem(!typed.is_empty() || !is_new) {
        return Err(problem);
    }
    Ok(next)
}

/// Create or Save: a new agent gets its own key, a typed API key is sealed
/// beside it, the pictures are stored, and the list is written.
pub async fn commit(
    agents: &Agents,
    mut next: AgentEntry,
    typed: String,
    is_new: bool,
    look: LookDraft,
) -> Result<AgentEntry, String> {
    let typed = typed.trim().to_string();
    let owner = agents.owner.clone();
    let rekeyed = !is_new && !typed.is_empty();
    let sealed = if is_new {
        let id = BotIdentity::generate();
        next.pubkey = id.pubkey().to_string();
        let secrets = Secrets {
            identity: Zeroizing::new(id.secret_base58()),
            api_key: Zeroizing::new(typed),
        };
        let (owner, agent) = (owner.clone(), next.pubkey.clone());
        tokio::task::spawn_blocking(move || store::seal(&owner, &agent, &secrets)).await
    } else if rekeyed {
        let (owner, agent) = (owner.clone(), next.pubkey.clone());
        tokio::task::spawn_blocking(move || {
            let old = store::unseal(&owner, &agent)?;
            let secrets = Secrets {
                identity: old.identity,
                api_key: Zeroizing::new(typed),
            };
            store::seal(&owner, &agent, &secrets)
        })
        .await
    } else {
        Ok(Ok(()))
    };
    sealed.map_err(|e| e.to_string())??;
    let owner_for_look = owner.clone();
    next.look = tokio::task::spawn_blocking(move || save_look(&owner_for_look, &look))
        .await
        .map_err(|e| e.to_string())??;
    let mut list = agents.list.peek().clone();
    let previous = list.iter().find(|e| e.pubkey == next.pubkey).cloned();
    next.manifest_version = next.next_version(previous.as_ref());
    match list.iter_mut().find(|e| e.pubkey == next.pubkey) {
        Some(slot) => *slot = next.clone(),
        None => list.push(next.clone()),
    }
    let kept = list.clone();
    agents.save(list)?;
    drop(tokio::task::spawn_blocking(move || {
        store::prune_pictures(&owner, &kept)
    }));
    if rekeyed {
        agents.rekeyed(&next.pubkey);
    }
    Ok(next)
}

/// Delete for good: its keys and pictures leave this device.
pub fn delete(agents: &Agents, pubkey: &str) -> Result<(), String> {
    let mut list = agents.list.peek().clone();
    list.retain(|e| e.pubkey != pubkey);
    agents.save(list)?;
    let (owner, pubkey) = (agents.owner.clone(), pubkey.to_string());
    let kept = agents.list.peek().clone();
    drop(tokio::task::spawn_blocking(move || {
        store::forget(&owner, &pubkey);
        store::prune_pictures(&owner, &kept);
    }));
    Ok(())
}

/// Pause and Resume.
pub fn set_enabled(agents: &Agents, pubkey: &str, enabled: bool) -> Result<(), String> {
    let mut list = agents.list.peek().clone();
    if let Some(e) = list.iter_mut().find(|e| e.pubkey == pubkey) {
        e.enabled = enabled;
    }
    agents.save(list)
}

/// Stop here: the place leaves its list; a guild keeps the install.
pub fn remove_server(agents: &Agents, pubkey: &str, server: &ServerRef) -> Result<(), String> {
    let mut list = agents.list.peek().clone();
    if let Some(e) = list.iter_mut().find(|e| e.pubkey == pubkey) {
        e.servers.retain(|s| s != server);
    }
    agents.save(list)
}

/// List: the provider's models for the form as it stands.
pub async fn models(
    owner: Option<String>,
    draft: AgentEntry,
    typed: String,
) -> Result<Vec<String>, String> {
    let key = api_key_for(owner, draft.pubkey.clone(), typed, draft.preset.needs_key()).await?;
    let list = Http::new(draft.model_config(ApiKey::new(key)))
        .models()
        .await
        .map_err(|e| e.to_string())?;
    if list.is_empty() {
        return Err(crate::i18n::text("The provider listed no models.", &[]));
    }
    Ok(list)
}

/// Try it: asks the model straight from this device, as if `me` mentioned it.
pub async fn try_reply(
    owner: Option<String>,
    me: String,
    draft: AgentEntry,
    typed: String,
    question: String,
) -> Result<String, String> {
    let owner_key = owner.clone().unwrap_or_default();
    let key = api_key_for(owner, draft.pubkey.clone(), typed, draft.preset.needs_key()).await?;
    let config = draft.config(ApiKey::new(key));
    let prompt = Prompt {
        system: discordia_agent::system_prompt(&config),
        turns: vec![Turn {
            role: Role::User,
            text: format!("{me}: {question}"),
        }],
    };
    let reply = if draft.preset == Preset::Acp {
        let dir = store::work_dir(&owner_key, &draft.pubkey);
        match discordia_agent::Acp::new(&draft.acp_command, dir) {
            Ok(acp) => acp.reply(prompt).await,
            Err(e) => Err(discordia_agent::HarnessError::Network(e)),
        }
    } else {
        Http::new(config.model.clone()).reply(prompt).await
    };
    reply.map(|r| r.text).map_err(|e| e.to_string())
}

/// The guilds a server agent may be installed in: those I manage.
pub fn manageable_guilds(s: &AppState) -> Vec<(Id, String)> {
    s.guilds
        .iter()
        .filter(|g| s.can(g.id, Permission::ManageGuild))
        .map(|g| (g.id, g.name.clone()))
        .collect()
}

/// What the server holds of a server agent's look; Save sends the look only when it moved.
pub fn worn_look(s: &AppState, view: Option<&ServerAgentView>) -> LookDraft {
    let held = view.and_then(|v| s.profile_of(&v.pubkey));
    LookDraft {
        avatar: held.and_then(|p| p.avatar.clone()),
        banner: held.and_then(|p| p.banner.clone()),
        bio: held.and_then(|p| p.bio.clone()).unwrap_or_default(),
    }
}

pub fn server_key_placeholder(view: Option<&ServerAgentView>) -> String {
    match view.map(|v| v.key_hint.as_str()) {
        Some(hint) if !hint.is_empty() => crate::i18n::text(
            "Saved on the server, ending in {0}. Type to replace it.",
            &[hint.to_string()],
        ),
        _ => crate::i18n::text("API key", &[]),
    }
}

pub fn server_status(view: Option<&ServerAgentView>) -> Option<String> {
    view.map(|v| {
        if v.online {
            crate::i18n::text("Online", &[])
        } else {
            v.status.clone()
        }
    })
}

/// A server agent's Create or Save; its key goes up once and never comes back.
#[allow(clippy::too_many_arguments)]
pub fn server_save(
    pubkey: Option<String>,
    entry: &AgentEntry,
    guilds: Vec<Id>,
    offered: bool,
    guild_daily_tokens: u64,
    typed: &str,
    is_new: bool,
    look: Option<crate::protocol::AgentLook>,
) -> Result<ClientMessage, String> {
    let typed = typed.trim().to_string();
    if let Some(problem) = entry.problem(!typed.is_empty() || !is_new) {
        return Err(problem);
    }
    Ok(ClientMessage::SaveServerAgent {
        pubkey,
        spec: ServerAgentSpec {
            offered,
            guild_daily_tokens,
            ..entry.server_spec(guilds)
        },
        api_key: (!typed.is_empty()).then_some(typed),
        look,
    })
}

/// Blocking: the agent's own manifest, signed with its key, for the consent.
pub fn sign_for_consent(
    owner: &str,
    entry: &AgentEntry,
) -> Result<(String, AppManifest, String), String> {
    let keys = store::unseal(owner, &entry.pubkey)?;
    let id = BotIdentity::from_base58_secret(&keys.identity).map_err(|e| e.to_string())?;
    let manifest = entry.config(ApiKey::new("")).manifest();
    let event = id.sign_manifest(&manifest);
    Ok((entry.pubkey.clone(), manifest, event))
}

/// After the consent's install: this server joins the places it runs.
pub fn added_here(
    agents: &Agents,
    bot_pubkey: &str,
    here: Option<ServerRef>,
) -> Result<(), String> {
    let Some(here) = here else { return Ok(()) };
    let mut list = agents.list.peek().clone();
    if let Some(entry) = list.iter_mut().find(|e| e.pubkey == bot_pubkey)
        && !entry.servers.contains(&here)
    {
        entry.servers.push(here);
    }
    agents.save(list)
}
