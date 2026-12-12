//! `GuildSettingsDialog`'s drafts and its one Save: what moved, and the messages
//! that say so. Roles, emoji and sounds save on their own buttons.

use crate::protocol::{
    ClientMessage, Guild, GuildVisibility, Id, JoinGate, Leveling, MemberSort, Permission,
    ServerLimits,
};
use crate::state::{AppState, GatewayTx};

pub(crate) const MAX_EMOJI_BYTES: usize = 256_000;
pub(crate) const NO_PICTURE: &str = "Pick an image first.";
pub(crate) const BAD_SHORTCODE: &str = "Name must be 2-32 characters of a-z, 0-9 or _.";
pub(crate) const EMOJI_TOO_LARGE: &str = "That image is over 256 KB.";
pub(crate) const NAME_MAX_CHARS: usize = 64;
pub(crate) const DESCRIPTION_MAX_CHARS: usize = 280;
pub(crate) const RULES_MAX_CHARS: usize = 1000;
/// The Moderation tab's audit log shows the newest this many.
pub(crate) const AUDIT_SHOWN: usize = 50;

/// Every tab edits the same drafts, so one Save still covers them all; the dot
/// on a tab is how edits you can no longer see stay visible.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum GuildTab {
    Overview,
    Access,
    Moderation,
    Leveling,
    Roles,
    Emoji,
    Soundboard,
}

impl GuildTab {
    pub(crate) fn label(self) -> &'static str {
        match self {
            GuildTab::Overview => "Overview",
            GuildTab::Access => "Access",
            GuildTab::Moderation => "Moderation",
            GuildTab::Leveling => "Leveling",
            GuildTab::Roles => "Roles",
            GuildTab::Emoji => "Emoji",
            GuildTab::Soundboard => "Soundboard",
        }
    }

    pub(crate) fn heading(self) -> (&'static str, &'static str) {
        match self {
            GuildTab::Overview => (
                "Overview",
                "The name, description and pictures members see.",
            ),
            GuildTab::Access => ("Access", "Who can find this guild, and how people get in."),
            GuildTab::Moderation => (
                "Moderation",
                "How long messages are kept, who is banned, and what moderators did.",
            ),
            GuildTab::Leveling => (
                "Leveling",
                "What earns experience here, and what the ranks are called.",
            ),
            GuildTab::Roles => (
                "Roles",
                "The order of roles and what each may do. Everything here applies at once — not with Save changes.",
            ),
            GuildTab::Emoji => ("Emoji", "Custom emoji members type as :name:."),
            GuildTab::Soundboard => (
                "Soundboard",
                "Sounds anyone in a voice channel here can play to it.",
            ),
        }
    }
}

/// What this member may do here; the server checks each again (trap 5).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) struct Abilities {
    pub manage: bool,
    pub roles: bool,
    pub emojis: bool,
    /// Uploading sounds is Manage guild: a sound is played into every call.
    pub sounds: bool,
    pub ban: bool,
    pub owner: bool,
}

pub(crate) fn abilities(s: &AppState, guild: Id) -> Abilities {
    let manage = s.can(guild, Permission::ManageGuild);
    Abilities {
        manage,
        roles: s.can(guild, Permission::ManageRoles),
        emojis: s.can(guild, Permission::ManageEmojis),
        sounds: manage,
        ban: s.can(guild, Permission::BanMembers),
        owner: s.is_owner(guild),
    }
}

/// Only the tabs this member may use: Manage roles alone opens the dialog on
/// its Roles tab, and must not be shown forms the server will refuse.
pub(crate) fn tabs(can: Abilities) -> Vec<GuildTab> {
    let mut tabs = Vec::new();
    if can.manage {
        tabs.extend([
            GuildTab::Overview,
            GuildTab::Access,
            GuildTab::Moderation,
            GuildTab::Leveling,
        ]);
    }
    if can.roles {
        tabs.push(GuildTab::Roles);
    }
    if can.emojis {
        tabs.push(GuildTab::Emoji);
    }
    if can.sounds {
        tabs.push(GuildTab::Soundboard);
    }
    tabs
}

/// The dialog's opening: the invite code, the audit log, and the bans for whoever may lift them.
pub(crate) fn open(gateway: &GatewayTx, guild_id: Id, fetch_bans: bool) {
    crate::invites::request(gateway, guild_id);
    gateway.send(ClientMessage::FetchAuditLog { guild_id });
    if fetch_bans {
        gateway.send(ClientMessage::FetchBans {
            guild_id,
            after: None,
            limit: None,
        });
    }
}

#[derive(Clone, PartialEq, Debug)]
pub(crate) struct Draft {
    pub name: String,
    pub description: String,
    /// A `media:` sentinel kept from the guild, or a data URL just picked.
    pub icon: Option<String>,
    pub banner: Option<String>,
    pub private: bool,
    /// The retention field as typed; blank is none.
    pub retention: String,
    pub gate: JoinGate,
    pub rules: String,
    pub leveling: Leveling,
    pub panic_mode: bool,
}

impl Draft {
    pub(crate) fn of(g: &Guild, limits: &ServerLimits) -> Self {
        Self {
            name: g.name.clone(),
            description: g.description.clone().unwrap_or_default(),
            icon: g.icon_image.clone(),
            banner: g.banner.clone(),
            private: matches!(g.visibility, GuildVisibility::Private),
            // What applies, not what the guild once chose: a server limit below it wins.
            retention: limits
                .message_retention(g.retention_days)
                .map(|d| d.to_string())
                .unwrap_or_default(),
            gate: g.join_gate,
            rules: g.rules.clone().unwrap_or_default(),
            leveling: g.leveling.clone(),
            panic_mode: g.panic_mode,
        }
    }
}

/// What Save would write, field group by field group.
#[derive(Clone, PartialEq, Debug)]
pub(crate) struct Changes {
    pub name_empty: bool,
    pub profile: bool,
    pub visibility: bool,
    pub retention: bool,
    pub gate: bool,
    pub panic: bool,
    pub leveling: bool,
    name: String,
    description: Option<String>,
    icon: Option<String>,
    banner: Option<String>,
    visibility_now: GuildVisibility,
    retention_now: Option<u32>,
    gate_now: JoinGate,
    rules_now: Option<String>,
    panic_now: bool,
    leveling_now: Leveling,
}

fn trimmed(text: &str) -> Option<String> {
    let t = text.trim().to_string();
    (!t.is_empty()).then_some(t)
}

pub(crate) fn changes(g: &Guild, limits: &ServerLimits, d: &Draft) -> Changes {
    let name = d.name.trim().to_string();
    let description = trimmed(&d.description);
    let rules_now = trimmed(&d.rules);
    let retention_now = d
        .retention
        .trim()
        .parse::<u32>()
        .ok()
        .map(|days| days.clamp(1, 3650));
    let visibility_now = if d.private {
        GuildVisibility::Private
    } else {
        GuildVisibility::Public
    };
    let name_changed = !name.is_empty() && name != g.name;
    // Compared through the same filter the server will apply, so re-ordering a
    // tier list into the order it already had does not read as an edit.
    let leveling_now = crate::protocol::sanitize_leveling(d.leveling.clone());
    Changes {
        name_empty: name.is_empty(),
        profile: name_changed
            || description != g.description
            || d.icon != g.icon_image
            || d.banner != g.banner,
        visibility: visibility_now != g.visibility,
        retention: retention_now != limits.message_retention(g.retention_days),
        gate: d.gate != g.join_gate || rules_now != g.rules,
        panic: d.panic_mode != g.panic_mode,
        leveling: leveling_now != g.leveling,
        name,
        description,
        icon: d.icon.clone(),
        banner: d.banner.clone(),
        visibility_now,
        retention_now,
        gate_now: d.gate,
        rules_now,
        panic_now: d.panic_mode,
        leveling_now,
    }
}

impl Changes {
    pub(crate) fn dirty(&self) -> bool {
        self.profile
            || self.visibility
            || self.retention
            || self.gate
            || self.panic
            || self.leveling
    }

    /// The dot on a tab: an edit there not saved yet.
    pub(crate) fn unsaved(&self, tab: GuildTab) -> bool {
        match tab {
            GuildTab::Overview => self.profile,
            GuildTab::Access => self.visibility || self.gate || self.panic,
            GuildTab::Moderation => self.retention,
            GuildTab::Leveling => self.leveling,
            GuildTab::Roles | GuildTab::Emoji | GuildTab::Soundboard => false,
        }
    }

    /// Save: only what moved, in this order; nothing without a name.
    pub(crate) fn messages(&self, guild_id: Id) -> Vec<ClientMessage> {
        if self.name_empty {
            return Vec::new();
        }
        let mut out = Vec::new();
        if self.profile {
            out.push(ClientMessage::SetGuildProfile {
                guild_id,
                name: Some(self.name.clone()),
                description: self.description.clone(),
                icon_image: self.icon.clone(),
                banner: self.banner.clone(),
            });
        }
        if self.visibility {
            out.push(ClientMessage::SetGuildVisibility {
                guild_id,
                visibility: self.visibility_now,
            });
        }
        if self.retention {
            out.push(ClientMessage::SetGuildRetention {
                guild_id,
                days: self.retention_now,
            });
        }
        if self.gate {
            out.push(ClientMessage::SetJoinGate {
                guild_id,
                gate: self.gate_now,
                rules: self.rules_now.clone(),
            });
        }
        if self.panic {
            out.push(ClientMessage::SetPanicMode {
                guild_id,
                on: self.panic_now,
            });
        }
        if self.leveling {
            out.push(ClientMessage::SetGuildLeveling {
                guild_id,
                leveling: self.leveling_now.clone(),
            });
        }
        out
    }
}

/// The Roles tab's member-list order applies at once, from what is saved.
pub(crate) fn member_sort(g: &Guild, next: MemberSort) -> ClientMessage {
    let mut saved = g.leveling.clone();
    saved.member_sort = next;
    ClientMessage::SetGuildLeveling {
        guild_id: g.id,
        leveling: saved,
    }
}

/// The channels Leveling offers, and whether a hidden one was left out: a hidden
/// channel never earns (the server's rule, trap 20), so it isn't offered.
pub(crate) fn earning_channels(
    s: &AppState,
    guild_id: Id,
) -> (Vec<crate::protocol::Channel>, bool) {
    let here = || s.channels.iter().filter(|c| c.guild_id == guild_id);
    let any_hidden = here().any(|c| c.access.is_some() && !c.kind.is_divider());
    let mut v: Vec<crate::protocol::Channel> = here()
        .filter(|c| !c.kind.is_divider() && c.access.is_none())
        .cloned()
        .collect();
    v.sort_by(|a, b| {
        a.position
            .cmp(&b.position)
            .then_with(|| a.name.cmp(&b.name))
    });
    (v, any_hidden)
}

/// "Add rank": 50 above the highest so far, unnamed, with the default emoji.
pub(crate) fn next_tier(tiers: &[crate::protocol::LevelTier]) -> crate::protocol::LevelTier {
    crate::protocol::LevelTier {
        emoji: crate::protocol::DEFAULT_TIER_EMOJI.to_string(),
        xp: tiers
            .iter()
            .map(|t| t.xp)
            .max()
            .map(|m| m + 50)
            .unwrap_or(0),
        name: String::new(),
        color: None,
    }
}

/// The audit log as shown: newest first, at most `AUDIT_SHOWN`.
pub(crate) fn audit_shown(s: &AppState, guild: Id) -> Vec<crate::protocol::AuditEntry> {
    s.audit_logs
        .get(&guild)
        .map(|log| log.iter().rev().take(AUDIT_SHOWN).cloned().collect())
        .unwrap_or_default()
}

pub(crate) fn provenance(added_by: &str, adder: &str, created_ms: i64) -> Option<String> {
    let when = (created_ms > 0)
        .then(|| chrono::DateTime::from_timestamp_millis(created_ms))
        .flatten()
        .map(|t| t.format("%Y-%m-%d").to_string());
    match (added_by.is_empty(), when) {
        (false, Some(when)) => Some(format!("added by {adder} · {when}")),
        (false, None) => Some(format!("added by {adder}")),
        (true, Some(when)) => Some(format!("added {when}")),
        (true, None) => None,
    }
}

/// An emoji's name as typed, `:wave:` or `Wave`, as the server takes it.
pub(crate) fn emoji_code(raw: &str) -> Result<String, &'static str> {
    let code = raw.trim().trim_matches(':').to_ascii_lowercase();
    if crate::protocol::valid_shortcode(&code) {
        Ok(code)
    } else {
        Err(BAD_SHORTCODE)
    }
}

/// A picked emoji file as it is sent: unchanged, with the type it came with.
pub(crate) fn emoji_image(bytes: &[u8], mime: Option<String>) -> Result<String, &'static str> {
    if bytes.len() > MAX_EMOJI_BYTES {
        return Err(EMOJI_TOO_LARGE);
    }
    let mime = mime
        .filter(|m| m.starts_with("image/"))
        .unwrap_or_else(|| "image/png".to_string());
    Ok(crate::chat_image::data_url(&mime, bytes))
}

pub(crate) fn add_emoji(
    gateway: &GatewayTx,
    guild_id: Id,
    shortcode: &str,
    image: Option<String>,
) -> Result<(), &'static str> {
    let Some(image) = image else {
        return Err(NO_PICTURE);
    };
    let shortcode = emoji_code(shortcode)?;
    gateway.send(ClientMessage::CreateGuildEmoji {
        guild_id,
        shortcode,
        image,
    });
    Ok(())
}

/// Rename's Save: a name that would be refused is not sent.
pub(crate) fn rename_emoji(gateway: &GatewayTx, guild_id: Id, emoji_id: Id, raw: &str) -> bool {
    let Ok(shortcode) = emoji_code(raw) else {
        return false;
    };
    gateway.send(ClientMessage::RenameGuildEmoji {
        guild_id,
        emoji_id,
        shortcode,
    });
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    const WHEN: i64 = 1_786_708_800_000;

    #[test]
    fn a_complete_record_names_both() {
        assert_eq!(
            provenance("abc", "alice", WHEN).as_deref(),
            Some("added by alice · 2026-08-14")
        );
    }

    #[test]
    fn missing_halves_drop_out_rather_than_lying() {
        assert_eq!(
            provenance("abc", "alice", 0).as_deref(),
            Some("added by alice")
        );
        assert_eq!(
            provenance("", "", WHEN).as_deref(),
            Some("added 2026-08-14")
        );
        assert_eq!(provenance("", "", 0), None);
    }

    #[test]
    fn a_pre_epoch_timestamp_is_treated_as_absent() {
        assert_eq!(
            provenance("abc", "alice", -1).as_deref(),
            Some("added by alice")
        );
    }

    fn guild() -> Guild {
        serde_json::from_value(serde_json::json!({
            "id": Id::from_u128(1), "name": "Club", "owner_pubkey": "me"
        }))
        .unwrap()
    }

    #[test]
    fn save_sends_only_what_moved() {
        let g = guild();
        let limits = ServerLimits::default();
        let mut d = Draft::of(&g, &limits);
        assert!(!changes(&g, &limits, &d).dirty());
        assert!(changes(&g, &limits, &d).messages(g.id).is_empty());
        d.description = "  readers  ".into();
        d.panic_mode = true;
        let c = changes(&g, &limits, &d);
        assert!(c.unsaved(GuildTab::Overview) && c.unsaved(GuildTab::Access));
        assert!(!c.unsaved(GuildTab::Moderation) && !c.unsaved(GuildTab::Leveling));
        let sent = c.messages(g.id);
        assert_eq!(sent.len(), 2);
        assert!(matches!(
            &sent[0],
            ClientMessage::SetGuildProfile { description: Some(d), .. } if d == "readers"
        ));
        assert!(matches!(
            sent[1],
            ClientMessage::SetPanicMode { on: true, .. }
        ));
        d.name = "   ".into();
        assert!(changes(&g, &limits, &d).messages(g.id).is_empty());
    }

    #[test]
    fn leveling_is_compared_as_the_server_will_store_it() {
        let g = guild();
        let limits = ServerLimits::default();
        let mut d = Draft::of(&g, &limits);
        d.leveling.per_message = u32::MAX;
        let c = changes(&g, &limits, &d);
        assert!(c.leveling);
        match &c.messages(g.id)[0] {
            ClientMessage::SetGuildLeveling { leveling, .. } => {
                assert_eq!(leveling.per_message, crate::protocol::MAX_XP_PER_ACTION)
            }
            other => panic!("{other:?}"),
        }
        d.leveling = g.leveling.clone();
        d.retention = "99999".into();
        let c = changes(&g, &limits, &d);
        assert!(c.retention && !c.leveling);
        assert!(matches!(
            c.messages(g.id)[0],
            ClientMessage::SetGuildRetention {
                days: Some(3650),
                ..
            }
        ));
    }

    #[test]
    fn tabs_follow_what_the_member_may_do() {
        let none = Abilities {
            manage: false,
            roles: false,
            emojis: false,
            sounds: false,
            ban: false,
            owner: false,
        };
        assert!(tabs(none).is_empty());
        assert_eq!(
            tabs(Abilities {
                roles: true,
                ..none
            }),
            [GuildTab::Roles]
        );
        assert_eq!(
            tabs(Abilities {
                manage: true,
                sounds: true,
                ..none
            })
            .len(),
            5
        );
        assert_eq!(emoji_code(" :Wave: "), Ok("wave".into()));
        assert_eq!(emoji_code("x"), Err(BAD_SHORTCODE));
        assert_eq!(
            emoji_image(&[0; MAX_EMOJI_BYTES + 1], None),
            Err(EMOJI_TOO_LARGE)
        );
        assert!(
            emoji_image(&[1, 2], Some("text/plain".into()))
                .unwrap()
                .starts_with("data:image/png;base64,")
        );
    }
}
