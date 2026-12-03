//! Server Settings' form (`features::server_settings`): the fields as typed, what
//! Save sends, and the default-guild picker's choices. Operator only.

use crate::protocol::rendezvous::GeoPoint;
use crate::protocol::{
    ClientMessage, GuildCreation, GuildVisibility, Id, LaunchSource, ServerLimits, ServerSettings,
};
use crate::state::{AppState, ServerSession};

pub(crate) const MIB: u64 = 1024 * 1024;

/// The dialog is shown, and its commands sent, only to an operator in a live session.
pub(crate) fn shown(s: &AppState) -> bool {
    s.is_operator && s.server_session() == ServerSession::Live
}

/// Under a pinned field: where it can be changed instead.
pub(crate) fn pin_hint(source: LaunchSource) -> String {
    match source {
        LaunchSource::Config => crate::i18n::text(
            "Set in the server's configuration, which takes precedence.",
            &[],
        ),
        LaunchSource::SelfHost => crate::i18n::text(
            "Set in the form you host from; change it there next time you host.",
            &[],
        ),
    }
}

pub(crate) enum Submit {
    /// A lower history ceiling deletes for good: asked first.
    Confirm(u32),
    Send(Box<ClientMessage>),
}

/// Save: the form read, then asked about a shorter history unless `confirmed`.
pub(crate) fn submit(form: &Form, current: Option<u32>, confirmed: bool) -> Result<Submit, String> {
    let next = form.parse()?;
    let shortens = shortens_history(current, next.limits.max_message_retention_days);
    if let (Some(days), false) = (shortens, confirmed) {
        return Ok(Submit::Confirm(days));
    }
    Ok(Submit::Send(Box::new(ClientMessage::SetServerSettings {
        settings: next,
    })))
}

/// The default-guild picker's list: the public guilds.
pub(crate) fn public_guilds(s: &AppState) -> Vec<(Id, String)> {
    s.guilds
        .iter()
        .filter(|g| g.visibility == GuildVisibility::Public)
        .map(|g| (g.id, g.name.clone()))
        .collect()
}

/// Numbers are kept as typed so a half-written one does not jump.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Form {
    pub(crate) name: String,
    pub(crate) description: String,
    pub(crate) listed_public: bool,
    pub(crate) lat: String,
    pub(crate) lon: String,
    pub(crate) media_mb: String,
    pub(crate) upload_kb: String,
    pub(crate) avatar_kb: String,
    pub(crate) sticker_kb: String,
    pub(crate) file_days: String,
    pub(crate) message_days: String,
    pub(crate) max_guilds: String,
    pub(crate) max_total_guilds: String,
    pub(crate) operators_only: bool,
}

impl Form {
    pub(crate) fn from(s: &ServerSettings) -> Self {
        let l = &s.limits;
        Self {
            name: s.name.clone().unwrap_or_default(),
            description: s.description.clone().unwrap_or_default(),
            listed_public: s.listed_public,
            lat: s.location.map(|p| p.lat.to_string()).unwrap_or_default(),
            lon: s.location.map(|p| p.lon.to_string()).unwrap_or_default(),
            media_mb: (s.media_max_bytes / MIB).to_string(),
            upload_kb: (l.max_upload_bytes / 1000).to_string(),
            avatar_kb: (l.max_avatar_bytes / 1000).to_string(),
            sticker_kb: (l.max_sticker_bytes / 1000).to_string(),
            file_days: l.max_file_retention_days.to_string(),
            message_days: l
                .max_message_retention_days
                .map(|d| d.to_string())
                .unwrap_or_default(),
            max_guilds: l.max_guilds_per_owner.to_string(),
            max_total_guilds: l.max_guilds.map(|n| n.to_string()).unwrap_or_default(),
            operators_only: l.guild_creation == GuildCreation::Operators,
        }
    }

    /// The server validates again; this only catches what is not a number.
    pub(crate) fn parse(&self) -> Result<ServerSettings, String> {
        let number = |text: &str, what: &str| {
            text.trim()
                .parse::<u64>()
                .map_err(|_| crate::i18n::text("{0} must be a whole number.", &[what.to_string()]))
        };
        let blank = |text: &str| Some(text.trim().to_string()).filter(|t| !t.is_empty());
        let location = match (blank(&self.lat), blank(&self.lon)) {
            (None, None) => None,
            (Some(lat), Some(lon)) => Some(GeoPoint {
                lat: lat.parse().map_err(|_| bad_location())?,
                lon: lon.parse().map_err(|_| bad_location())?,
            }),
            _ => return Err(bad_location()),
        };
        let message_days = match blank(&self.message_days) {
            Some(days) => Some(
                u32::try_from(number(&days, &crate::i18n::text("Message history", &[]))?)
                    .map_err(|_| crate::i18n::text("Too many days.", &[]))?,
            ),
            None => None,
        };
        let small = |text: &str, what: &str| {
            number(text, what).and_then(|n| {
                u32::try_from(n)
                    .map_err(|_| crate::i18n::text("{0} is too large.", &[what.to_string()]))
            })
        };
        let max_total_guilds = match blank(&self.max_total_guilds) {
            Some(n) => Some(small(&n, &crate::i18n::text("Guilds on this server", &[]))?),
            None => None,
        };
        Ok(ServerSettings {
            name: blank(&self.name),
            description: blank(&self.description),
            listed_public: self.listed_public,
            location,
            media_max_bytes: number(&self.media_mb, &crate::i18n::text("Media storage", &[]))?
                .saturating_mul(MIB),
            limits: ServerLimits {
                max_upload_bytes: number(&self.upload_kb, &crate::i18n::text("Chat files", &[]))?
                    .saturating_mul(1000),
                max_avatar_bytes: number(
                    &self.avatar_kb,
                    &crate::i18n::text("Avatars and banners", &[]),
                )?
                .saturating_mul(1000),
                max_sticker_bytes: number(
                    &self.sticker_kb,
                    &crate::i18n::text("Emojis and stickers", &[]),
                )?
                .saturating_mul(1000),
                max_file_retention_days: small(
                    &self.file_days,
                    &crate::i18n::text("File expiry", &[]),
                )?,
                max_message_retention_days: message_days,
                max_guilds_per_owner: small(
                    &self.max_guilds,
                    &crate::i18n::text("Guilds per person", &[]),
                )?,
                max_guilds: max_total_guilds,
                guild_creation: if self.operators_only {
                    GuildCreation::Operators
                } else {
                    GuildCreation::Anyone
                },
            },
        })
    }
}

fn bad_location() -> String {
    crate::i18n::text(
        "A location is a latitude and a longitude, or both left blank.",
        &[],
    )
}

/// History a lower ceiling deletes for good, so it asks first.
pub(crate) fn shortens_history(before: Option<u32>, after: Option<u32>) -> Option<u32> {
    match (before, after) {
        (_, None) => None,
        (None, Some(days)) => Some(days),
        (Some(old), Some(days)) => (days < old).then_some(days),
    }
}

pub(crate) fn megabytes(bytes: u64) -> String {
    format!("{:.1}", bytes as f64 / MIB as f64)
}

/// The default when it is not one of the public guilds listed: a select whose value
/// matches no option shows its first, "The system guilds", which is where nobody lands.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum UnlistedDefault {
    Private(String),
    NotJoined,
}

impl UnlistedDefault {
    pub(crate) fn label(&self) -> String {
        match self {
            Self::Private(name) => crate::i18n::text(
                "{0} (private: newcomers land nowhere)",
                std::slice::from_ref(name),
            ),
            Self::NotJoined => crate::i18n::text("A guild you're not in", &[]),
        }
    }
}

pub(crate) fn unlisted_default(
    guilds: &[crate::protocol::Guild],
    current: Option<crate::protocol::Id>,
) -> Option<UnlistedDefault> {
    let id = current?;
    match guilds.iter().find(|g| g.id == id) {
        Some(g) if g.visibility == GuildVisibility::Public => None,
        Some(g) => Some(UnlistedDefault::Private(g.name.clone())),
        None => Some(UnlistedDefault::NotJoined),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_default_the_picker_does_not_list_is_still_shown() {
        let guild = |visibility| {
            let mut guild: crate::protocol::Guild = serde_json::from_value(serde_json::json!({
                "id": crate::protocol::Id::new_v4(), "name": "Lobby", "icon": null, "owner_pubkey": ""
            }))
            .unwrap();
            guild.visibility = visibility;
            guild
        };
        let public = guild(GuildVisibility::Public);
        let private = guild(GuildVisibility::Private);
        let listed = std::slice::from_ref(&public);
        assert_eq!(unlisted_default(listed, None), None);
        assert_eq!(unlisted_default(listed, Some(public.id)), None);
        assert_eq!(
            unlisted_default(std::slice::from_ref(&private), Some(private.id)),
            Some(UnlistedDefault::Private("Lobby".into()))
        );
        assert_eq!(
            unlisted_default(&[], Some(private.id)),
            Some(UnlistedDefault::NotJoined)
        );
    }

    #[test]
    fn only_a_shorter_history_asks_first() {
        assert_eq!(shortens_history(None, Some(30)), Some(30));
        assert_eq!(shortens_history(Some(30), Some(10)), Some(10));
        assert_eq!(shortens_history(Some(10), Some(30)), None);
        assert_eq!(shortens_history(Some(10), None), None);
    }

    #[test]
    fn a_form_reads_back_what_it_was_made_from() {
        let settings = ServerSettings {
            name: Some("Ana's".into()),
            location: Some(GeoPoint {
                lat: -34.6,
                lon: -58.4,
            }),
            media_max_bytes: 512 * MIB,
            ..ServerSettings::default()
        };
        assert_eq!(Form::from(&settings).parse().unwrap(), settings);
    }

    #[test]
    fn half_a_location_is_refused() {
        let mut form = Form::from(&ServerSettings::default());
        form.lat = "10".into();
        assert!(form.parse().is_err());
    }
}
