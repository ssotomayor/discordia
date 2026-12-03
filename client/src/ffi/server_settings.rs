//! Server Settings (`ServerSettingsDialog`, operator only): Identity, Storage and
//! limits, Guilds and Apps, each refused for anyone else as the dialog is hidden
//! from them (the server re-checks every command, trap 5).

use super::*;
use crate::protocol::{AppsPolicy as Policy, LaunchSource};
use crate::server_settings_form::{self as form, Form, UnlistedDefault};

/// `protocol::AppsPolicy`: which apps a guild admin may install.
#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum AppsPolicy {
    /// Guild admins install any app.
    Open,
    /// Only apps the operator approves.
    Approved,
    /// No apps.
    Off,
}

/// The dialog's fields, numbers kept as typed so a half-written one does not jump.
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct ServerSettingsForm {
    pub name: String,
    pub description: String,
    pub listed_public: bool,
    /// Latitude and longitude, both or neither.
    pub lat: String,
    pub lon: String,
    /// Media storage cap, MB.
    pub media_mb: String,
    /// Chat files, avatars and banners, emojis and stickers: KB each.
    pub upload_kb: String,
    pub avatar_kb: String,
    pub sticker_kb: String,
    /// File expiry, days.
    pub file_days: String,
    /// Message history, days; blank keeps it forever.
    pub message_days: String,
    /// Guilds per person.
    pub max_guilds: String,
    /// Guilds on this server; blank is no limit.
    pub max_total_guilds: String,
    /// Only operators create guilds.
    pub operators_only: bool,
}

/// Fields the launch configuration set: shown, not editable.
#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Record)]
pub struct ServerSettingPins {
    pub name: bool,
    pub description: bool,
    pub listed_public: bool,
    pub location: bool,
    pub media_max_bytes: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct ServerAppRow {
    pub guild_name: String,
    pub bot_pubkey: String,
    pub name: String,
    /// Its manifest says it is an AI agent: the "AI" mark (trap 39: shown, never trusted).
    pub agent: bool,
}

/// The Apps tab; `None` until the server answers.
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct ServerAppsTab {
    pub policy: AppsPolicy,
    /// Keys (hex) the operator approved, under `Approved`.
    pub approved: Vec<String>,
    pub banned: Vec<String>,
    /// Every guild's installs on this server.
    pub installs: Vec<ServerAppRow>,
}

#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct ServerSettingsSnapshot {
    /// The saved values as the form starts; `None` until the server answers.
    pub form: Option<ServerSettingsForm>,
    pub pinned: ServerSettingPins,
    /// Under a pinned field, where to change it.
    pub pin_hint: String,
    /// Registers on a rendezvous: otherwise the name only labels the server list.
    pub publishes: bool,
    /// "{0} MB in use…": the {0}.
    pub media_used_mb: String,
    pub media_min_mb: u64,
    /// Guilds: the default guild newcomers land in, `None` for the system guilds.
    pub default_guild: Option<String>,
    /// The public guilds the picker lists.
    pub default_choices: Vec<GuildChoice>,
    /// The default when the picker does not list it: its label.
    pub unlisted_default: Option<String>,
    /// That default is private: "newcomers join no guild".
    pub private_default: bool,
    pub apps: Option<ServerAppsTab>,
}

/// What Save would do with the form as it stands.
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct ServerSettingsChanges {
    pub dirty: bool,
    /// The history ceiling drops to this many days: Save asks first ("Delete and save").
    pub shortens_history: Option<u32>,
}

#[uniffi::export]
impl Core {
    /// As the dialog opening: the settings and the Apps tab are asked for.
    pub async fn open_server_settings(&self) -> Answer<()> {
        self.run(|inner| async move {
            let gateway = operator_gateway(&inner)?;
            gateway.send(ClientMessage::FetchServerSettings);
            gateway.send(ClientMessage::FetchServerApps);
            Ok(())
        })
        .await
    }

    pub async fn server_settings(&self) -> Answer<ServerSettingsSnapshot> {
        self.run(|inner| async move {
            operator_gateway(&inner)?;
            Ok(snapshot(&inner.state()?.read()))
        })
        .await
    }

    pub async fn server_settings_changes(
        &self,
        form: ServerSettingsForm,
    ) -> Answer<ServerSettingsChanges> {
        self.run(move |inner| async move {
            operator_gateway(&inner)?;
            let state = inner.state()?;
            let s = state.read();
            let view = s.server_settings.as_ref().ok_or(NOT_LOADED)?;
            let typed = form_of(form);
            Ok(ServerSettingsChanges {
                dirty: typed != Form::from(&view.settings),
                shortens_history: typed.parse().ok().and_then(|next| {
                    form::shortens_history(
                        view.settings.limits.max_message_retention_days,
                        next.limits.max_message_retention_days,
                    )
                }),
            })
        })
        .await
    }

    /// Save: a shorter history ceiling is refused until `confirmed`, as the
    /// dialog asks first. Errors are the form's ("… must be a whole number.").
    pub async fn save_server_settings(
        &self,
        form: ServerSettingsForm,
        confirmed: bool,
    ) -> Answer<()> {
        self.run(move |inner| async move {
            let gateway = operator_gateway(&inner)?;
            let current = inner
                .state()?
                .peek()
                .server_settings
                .as_ref()
                .ok_or(NOT_LOADED)?
                .settings
                .limits
                .max_message_retention_days;
            match form::submit(&form_of(form), current, confirmed)? {
                form::Submit::Confirm(_) => Err(SHORTENS.into()),
                form::Submit::Send(message) => {
                    gateway.send(*message);
                    Ok(())
                }
            }
        })
        .await
    }

    pub async fn set_apps_policy(&self, policy: AppsPolicy) -> Answer<()> {
        self.run(move |inner| async move {
            operator_gateway(&inner)?.send(ClientMessage::SetAppsPolicy {
                policy: policy_of(policy),
            });
            Ok(())
        })
        .await
    }

    /// Approve (or remove) an app by npub or hex key.
    pub async fn set_app_approved(&self, key: String, approved: bool) -> Answer<()> {
        self.run(move |inner| async move {
            let gateway = operator_gateway(&inner)?;
            let pubkey = crate::identity::pubkey_from_input(&key)?;
            gateway.send(ClientMessage::SetAppApproved { pubkey, approved });
            Ok(())
        })
        .await
    }

    /// Ban (or lift the ban on) an app by npub or hex key.
    pub async fn set_app_banned(&self, key: String, banned: bool) -> Answer<()> {
        self.run(move |inner| async move {
            let gateway = operator_gateway(&inner)?;
            let pubkey = crate::identity::pubkey_from_input(&key)?;
            gateway.send(ClientMessage::SetAppBanned { pubkey, banned });
            Ok(())
        })
        .await
    }
}

const NOT_LOADED: &str = "The server has not sent its settings yet.";
const SHORTENS: &str = "That deletes older messages. Confirm to save.";

/// The dialog's own condition: an operator in a live session.
fn operator_gateway(inner: &Inner) -> Answer<GatewayTx> {
    if !form::shown(&inner.state()?.peek()) {
        return Err(super::agents::NOT_OPERATOR.into());
    }
    inner.gateway()
}

fn policy_record(p: Policy) -> AppsPolicy {
    match p {
        Policy::Open => AppsPolicy::Open,
        Policy::Approved => AppsPolicy::Approved,
        Policy::Off => AppsPolicy::Off,
    }
}

fn policy_of(p: AppsPolicy) -> Policy {
    match p {
        AppsPolicy::Open => Policy::Open,
        AppsPolicy::Approved => Policy::Approved,
        AppsPolicy::Off => Policy::Off,
    }
}

fn form_record(f: Form) -> ServerSettingsForm {
    ServerSettingsForm {
        name: f.name,
        description: f.description,
        listed_public: f.listed_public,
        lat: f.lat,
        lon: f.lon,
        media_mb: f.media_mb,
        upload_kb: f.upload_kb,
        avatar_kb: f.avatar_kb,
        sticker_kb: f.sticker_kb,
        file_days: f.file_days,
        message_days: f.message_days,
        max_guilds: f.max_guilds,
        max_total_guilds: f.max_total_guilds,
        operators_only: f.operators_only,
    }
}

fn form_of(f: ServerSettingsForm) -> Form {
    Form {
        name: f.name,
        description: f.description,
        listed_public: f.listed_public,
        lat: f.lat,
        lon: f.lon,
        media_mb: f.media_mb,
        upload_kb: f.upload_kb,
        avatar_kb: f.avatar_kb,
        sticker_kb: f.sticker_kb,
        file_days: f.file_days,
        message_days: f.message_days,
        max_guilds: f.max_guilds,
        max_total_guilds: f.max_total_guilds,
        operators_only: f.operators_only,
    }
}

pub(crate) fn snapshot(s: &AppState) -> ServerSettingsSnapshot {
    let view = s.server_settings.as_ref();
    let pinned = view.map(|v| v.pinned.clone()).unwrap_or_default();
    let unlisted = form::unlisted_default(&s.guilds, s.default_guild);
    ServerSettingsSnapshot {
        form: view.map(|v| form_record(Form::from(&v.settings))),
        pinned: ServerSettingPins {
            name: pinned.name,
            description: pinned.description,
            listed_public: pinned.listed_public,
            location: pinned.location,
            media_max_bytes: pinned.media_max_bytes,
        },
        pin_hint: form::pin_hint(view.map_or(LaunchSource::Config, |v| v.source)),
        publishes: view.is_some_and(|v| v.publishes),
        media_used_mb: form::megabytes(view.map_or(0, |v| v.media_used_bytes)),
        media_min_mb: crate::protocol::MIN_MEDIA_MAX_BYTES / form::MIB,
        default_guild: s.default_guild.map(|g| g.to_string()),
        default_choices: form::public_guilds(s)
            .into_iter()
            .map(|(id, name)| GuildChoice {
                guild_id: id.to_string(),
                name,
            })
            .collect(),
        private_default: matches!(unlisted, Some(UnlistedDefault::Private(_))),
        unlisted_default: unlisted.map(|u| u.label()),
        apps: s.server_apps.as_ref().map(|a| ServerAppsTab {
            policy: policy_record(a.policy),
            approved: a.approved.clone(),
            banned: a.banned.clone(),
            installs: a
                .installs
                .iter()
                .map(|i| ServerAppRow {
                    guild_name: i.guild_name.clone(),
                    bot_pubkey: i.install.bot_pubkey.clone(),
                    name: i.install.name.clone(),
                    agent: i.install.app.as_ref().is_some_and(|a| a.agent.is_some()),
                })
                .collect(),
        }),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_snapshot_waits_for_the_server_and_then_starts_the_form_from_it() {
        let mut s = AppState::empty();
        let empty = snapshot(&s);
        assert!(empty.form.is_none() && empty.apps.is_none());
        s.server_settings = Some(crate::protocol::ServerSettingsView {
            settings: crate::protocol::ServerSettings {
                name: Some("Club".into()),
                ..Default::default()
            },
            pinned: crate::protocol::ServerSettingPins {
                name: true,
                ..Default::default()
            },
            source: LaunchSource::SelfHost,
            publishes: true,
            media_used_bytes: 3 * form::MIB,
        });
        let read = snapshot(&s);
        let f = read.form.unwrap();
        assert_eq!(f.name, "Club");
        assert!(read.pinned.name && read.publishes);
        assert_eq!(read.media_used_mb, "3.0");
        assert!(read.pin_hint.contains("host from"));
        assert_eq!(
            form_of(f.clone()),
            Form::from(&s.server_settings.as_ref().unwrap().settings)
        );
        assert_eq!(policy_of(policy_record(Policy::Approved)), Policy::Approved);
    }

    #[test]
    fn an_install_whose_manifest_says_agent_is_marked() {
        let guild = Id::new_v4();
        let install = |key: &str, agent: Option<crate::protocol::AgentInfo>| {
            crate::protocol::ServerAppInstall {
                guild_name: "Club".into(),
                install: crate::protocol::BotInstall {
                    guild_id: guild,
                    bot_pubkey: key.into(),
                    name: key.into(),
                    permissions: vec![],
                    intents: vec![],
                    may_call: vec![],
                    app: Some(crate::protocol::AppManifest {
                        name: key.into(),
                        description: String::new(),
                        icon: String::new(),
                        version: 1,
                        permissions: vec![],
                        intents: vec![],
                        commands: vec![],
                        activity: None,
                        agent,
                    }),
                    pending: None,
                    look: Default::default(),
                    access: Default::default(),
                },
            }
        };
        let mut s = AppState::empty();
        s.server_apps = Some(crate::state::ServerApps {
            policy: Policy::Open,
            approved: vec![],
            banned: vec![],
            installs: vec![
                install("dice", None),
                install(
                    "helper",
                    Some(crate::protocol::AgentInfo {
                        provider: "Groq".into(),
                        model: "llama".into(),
                    }),
                ),
            ],
        });
        let rows = snapshot(&s).apps.unwrap().installs;
        assert_eq!(
            rows.iter()
                .map(|r| (r.name.as_str(), r.agent))
                .collect::<Vec<_>>(),
            [("dice", false), ("helper", true)]
        );
    }
}
