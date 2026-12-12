//! Guild settings (`GuildSettingsDialog`): one snapshot for every tab, the one Save
//! through the dialog's own diff (`guild_settings_form`), and the tabs that save at
//! once (roles, emoji, sounds, member order, accent).

use std::sync::Arc;

use super::*;
use crate::guild_settings_form::{self as form, Draft};
use crate::protocol::{
    ClientMessage, JoinGate as Gate, MAX_SOUND_BYTES, MAX_SOUND_NAME_LEN, MAX_SOUND_SECS,
    MAX_SOUNDS_PER_GUILD, Permission as Grant,
};

const NO_GUILD: &str = "That guild is not here.";
const NAME_NEEDED: &str = "A guild needs a name.";
const NO_SUCH_SOUND: &str = "That sound is no longer here.";
const BAD_COLOR: &str = "Enter a colour as six hex digits.";

/// Sounds checked and waiting for Add, as `SoundSettings` holds them.
pub(super) type StagedSounds = RefCell<Vec<Staged>>;

pub(super) struct Staged {
    key: u64,
    guild: Id,
    data_url: String,
    secs: f32,
    pcm: Arc<[f32]>,
    name: String,
}

/// `guild_settings_form::GuildTab`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum GuildTab {
    Overview,
    Access,
    Moderation,
    Leveling,
    Roles,
    Emoji,
    Soundboard,
}

/// `protocol::JoinGate`: what new members must do.
#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum JoinGate {
    Open,
    Rules,
    Pow,
}

/// `protocol::Permission`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum Permission {
    SendMessages,
    ReadMessageHistory,
    AddReactions,
    ManageChannels,
    ManageMessages,
    KickMembers,
    BanMembers,
    ManageRoles,
    ManageGuild,
    CreateInvite,
    ManageEmojis,
    DisconnectMembers,
    MoveMembers,
    ManageXp,
    ManageEvents,
    MentionEveryone,
}

#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct TabInfo {
    pub tab: GuildTab,
    pub title: String,
    pub blurb: String,
}

#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct SettingsAbilities {
    /// Manage Guild: Overview, Access, Moderation, Leveling, Soundboard, the member order.
    pub manage: bool,
    pub roles: bool,
    pub emojis: bool,
    pub sounds: bool,
    /// Ban Members: the ban list shows.
    pub ban: bool,
    /// Only the owner may grant Manage Roles and Manage Guild.
    pub owner: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct TierDraft {
    pub xp: u64,
    pub name: String,
    /// `#rrggbb`, or `None` for the theme's.
    pub color: Option<String>,
    /// A character, or a guild emoji's `:code:`.
    pub emoji: String,
}

#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct LevelingDraft {
    pub enabled: bool,
    pub per_message: u32,
    pub per_reaction: u32,
    pub per_voice_minute: u32,
    pub cooldown_secs: u32,
    /// The channels that pay; empty means every channel (a hidden one never pays).
    pub channels: Vec<String>,
    /// As typed: the server sorts them, and Save compares them sorted.
    pub tiers: Vec<TierDraft>,
    pub member_sort: MemberSort,
    pub level_up_post: LevelUpPost,
    /// `{user}`, `{level}` and `{rank}` are filled in by the server.
    pub level_up_message: String,
}

#[derive(Debug, Clone, PartialEq, Eq, uniffi::Enum)]
pub enum LevelUpPost {
    Off,
    /// The text channel it was earned in; a voice minute, the first one.
    Earned,
    Channel {
        channel_id: String,
    },
}

/// Every field the one Save covers; `guild_settings` gives it as saved.
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct GuildSettingsDraft {
    pub name: String,
    pub description: String,
    /// A `media:` sentinel kept from the guild (hand it back unchanged), or what
    /// `profile_picture(path, SQUARE, rect)` made.
    pub icon: Option<String>,
    /// As `icon`, from `profile_picture(path, BANNER, rect)`.
    pub banner: Option<String>,
    /// Invite-only: hidden from Explore.
    pub private: bool,
    /// Message retention in days as typed; blank keeps them (up to the server's cap).
    pub retention: String,
    pub gate: JoinGate,
    /// The rules a `RULES` gate shows.
    pub rules: String,
    pub leveling: LevelingDraft,
    /// Lockdown: every new join refused.
    pub panic_mode: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct DraftState {
    /// Save is offered.
    pub dirty: bool,
    /// "A guild needs a name.": Save is off.
    pub name_empty: bool,
    /// The tabs with an edit not saved yet (the dot).
    pub unsaved: Vec<GuildTab>,
}

#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct GateChoice {
    pub gate: JoinGate,
    pub label: String,
    pub hint: String,
}

#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct BannedUser {
    pub pubkey: String,
    pub username: String,
}

#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct AuditRow {
    pub at_millis: i64,
    pub actor_pubkey: String,
    /// Resolved at read (trap 8).
    pub actor_name: String,
    /// What was done, in the client's English (`i18n::label`).
    pub action: String,
    pub target: String,
    pub detail: String,
}

#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct EarningChannel {
    pub channel_id: String,
    /// `# name` or `🔊 name`.
    pub label: String,
}

#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct RoleRow {
    pub id: String,
    pub name: String,
    /// `#rrggbb` as stored, for the editor's colour field.
    pub color: Option<String>,
    pub position: u32,
    pub permissions: Vec<Permission>,
}

#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct PermissionChoice {
    pub permission: Permission,
    pub label: String,
    pub description: String,
    /// "Only the owner can grant".
    pub owner_only: bool,
    /// Owner-only and I am not the owner: the box is off.
    pub locked: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct GuildEmojiRow {
    pub id: String,
    pub shortcode: String,
    /// A `media:` sentinel; `Core::media` resolves it.
    pub media: String,
    /// "added by Ana · 2026-08-14", or `None` when nothing is known.
    pub provenance: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct SoundRow {
    pub id: String,
    pub name: String,
    /// A character, or a guild emoji's `:code:`.
    pub emoji: Option<String>,
    pub provenance: Option<String>,
    /// Its audio is here: Preview works.
    pub ready: bool,
    /// Starred on this device.
    pub favorite: bool,
}

#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct StagedSound {
    /// What `add_sounds`, `discard_sound` and `preview_staged_sound` take.
    pub key: u64,
    /// The file's name without its extension, cut to the limit.
    pub name: String,
    pub secs: f32,
}

#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct SoundUpload {
    pub key: u64,
    pub name: String,
    pub emoji: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct SettingsLimits {
    pub name_chars: u32,
    pub description_chars: u32,
    pub rules_chars: u32,
    /// The server's longest retention; `None` keeps messages forever when blank.
    pub retention_cap: Option<u32>,
    pub max_xp_per_action: u32,
    pub max_cooldown_secs: u32,
    pub max_tiers: u32,
    pub tier_name_chars: u32,
    pub level_up_message_chars: u32,
    pub role_name_chars: u32,
    pub max_emojis: u32,
    pub emoji_bytes: u64,
    pub shortcode_chars: u32,
    pub max_sounds: u32,
    pub sound_bytes: u64,
    /// The length cap in milliseconds (5.5 s is 5500).
    pub sound_millis: u32,
    /// The cap as the soundboard's hint writes its `{1}` ("5.5").
    pub sound_secs_text: String,
    pub sound_name_chars: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct GuildSettings {
    pub guild_id: String,
    pub name: String,
    /// Only the tabs I may use, in the dialog's order; empty means nothing to show.
    pub tabs: Vec<TabInfo>,
    pub can: SettingsAbilities,
    /// The saved values, as the dialog's drafts start.
    pub draft: GuildSettingsDraft,
    pub limits: SettingsLimits,
    /// Overview's note on pictures, in the client's English.
    pub image_help: String,
    /// Access: the standing code ("…" while fetched); Rotate is `rotate_invite`.
    pub invite: Option<String>,
    pub gates: Vec<GateChoice>,
    /// Moderation: the retention field's note.
    pub retention_hint: String,
    pub bans: Vec<BannedUser>,
    /// Newest first, at most 50.
    pub audit: Vec<AuditRow>,
    /// Leveling: the channels that may pay, in list order.
    pub earning_channels: Vec<EarningChannel>,
    /// "Hidden channels never earn." is shown.
    pub hidden_channels: bool,
    /// The text channels a level-up may be posted in, in list order.
    pub level_up_channels: Vec<EarningChannel>,
    /// Roles: top first.
    pub roles: Vec<RoleRow>,
    pub permissions: Vec<PermissionChoice>,
    /// The member list's order as saved; `set_member_sort` applies at once.
    pub member_sort: MemberSort,
    pub emojis: Vec<GuildEmojiRow>,
    pub sounds: Vec<SoundRow>,
    /// The guild's accent, `#rrggbb`; `None` follows each person's theme.
    pub accent: Option<String>,
}

#[uniffi::export]
impl Core {
    /// As the dialog opening: the invite code, the audit log, the bans, and the
    /// sounds' audio for their previews.
    pub async fn open_guild_settings(&self, guild_id: String) -> Answer<()> {
        let guild = id(&guild_id)?;
        self.run(move |inner| async move {
            let (mut state, gateway) = (inner.state()?, inner.gateway()?);
            let can = form::abilities(&state.peek(), guild);
            form::open(&gateway, guild, can.ban);
            crate::net::resolve_media(&mut state.write(), &gateway.0);
            Ok(())
        })
        .await
    }

    pub async fn guild_settings(&self, guild_id: String) -> Answer<GuildSettings> {
        let guild = id(&guild_id)?;
        self.run(move |inner| async move {
            let (state, settings) = (inner.state()?, inner.settings()?);
            let settings = settings.read();
            guild_settings(&state.read(), &settings, guild).ok_or_else(|| NO_GUILD.into())
        })
        .await
    }

    /// What Save would send: the dots, and whether Save is offered.
    pub async fn guild_settings_changes(
        &self,
        guild_id: String,
        draft: GuildSettingsDraft,
    ) -> Answer<DraftState> {
        let guild = id(&guild_id)?;
        let draft = draft_of(draft)?;
        self.run(move |inner| async move {
            let state = inner.state()?;
            let s = state.read();
            let g = s.guilds.iter().find(|g| g.id == guild).ok_or(NO_GUILD)?;
            let changes = form::changes(g, &s.server_info.limits, &draft);
            Ok(DraftState {
                dirty: changes.dirty(),
                name_empty: changes.name_empty,
                unsaved: form::tabs(form::abilities(&s, guild))
                    .into_iter()
                    .filter(|t| changes.unsaved(*t))
                    .map(tab_record)
                    .collect(),
            })
        })
        .await
    }

    /// Save changes: only the messages whose values moved, as `save_all` sends them.
    pub async fn save_guild_settings(
        &self,
        guild_id: String,
        draft: GuildSettingsDraft,
    ) -> Answer<()> {
        let guild = id(&guild_id)?;
        let draft = draft_of(draft)?;
        self.run(move |inner| async move {
            let (state, gateway) = (inner.state()?, inner.gateway()?);
            let changes = {
                let s = state.read();
                let g = s.guilds.iter().find(|g| g.id == guild).ok_or(NO_GUILD)?;
                form::changes(g, &s.server_info.limits, &draft)
            };
            if changes.name_empty {
                return Err(NAME_NEEDED.into());
            }
            for message in changes.messages(guild) {
                gateway.send(message);
            }
            Ok(())
        })
        .await
    }

    /// The Roles tab's member-list order: applies at once.
    pub async fn set_member_sort(&self, guild_id: String, sort: MemberSort) -> Answer<()> {
        let guild = id(&guild_id)?;
        self.run(move |inner| async move {
            let (state, gateway) = (inner.state()?, inner.gateway()?);
            let message = {
                let s = state.read();
                let g = s.guilds.iter().find(|g| g.id == guild).ok_or(NO_GUILD)?;
                form::member_sort(g, sort_of(sort))
            };
            gateway.send(message);
            Ok(())
        })
        .await
    }

    pub async fn unban(&self, guild_id: String, pubkey: String) -> Answer<()> {
        let guild = id(&guild_id)?;
        self.send(ClientMessage::UnbanMember {
            guild_id: guild,
            user_pubkey: pubkey,
        })
        .await
    }

    /// Create role (`role_id` null) or Save role; applies at once.
    pub async fn save_role(
        &self,
        guild_id: String,
        role_id: Option<String>,
        name: String,
        color: Option<String>,
        permissions: Vec<Permission>,
    ) -> Answer<()> {
        let guild = id(&guild_id)?;
        let role = role_id.as_deref().map(id).transpose()?;
        let permissions = permissions.into_iter().map(grant_of).collect();
        self.run(move |inner| async move {
            if !crate::role_admin::save(&inner.gateway()?, guild, role, &name, color, permissions) {
                return Err(NAME_MISSING.into());
            }
            Ok(())
        })
        .await
    }

    pub async fn delete_role(&self, guild_id: String, role_id: String) -> Answer<()> {
        let (guild, role) = (id(&guild_id)?, id(&role_id)?);
        self.run(move |inner| async move {
            crate::role_admin::delete(&inner.gateway()?, guild, role);
            Ok(())
        })
        .await
    }

    /// A drop of `role_id` on `target_id`'s slot: the whole order goes, as `ReorderRoles` takes it.
    pub async fn move_role(
        &self,
        guild_id: String,
        role_id: String,
        target_id: String,
    ) -> Answer<()> {
        let (guild, moved, target) = (id(&guild_id)?, id(&role_id)?, id(&target_id)?);
        self.run(move |inner| async move {
            let (state, gateway) = (inner.state()?, inner.gateway()?);
            let ids: Vec<Id> = state.peek().roles_of(guild).iter().map(|r| r.id).collect();
            crate::role_admin::reorder(&gateway, guild, &ids, moved, target);
            Ok(())
        })
        .await
    }

    /// Add an emoji from a picked file: sent as it is, up to 256 KB.
    pub async fn add_emoji(&self, guild_id: String, shortcode: String, path: String) -> Answer<()> {
        let guild = id(&guild_id)?;
        let image = self
            .blocking(move || {
                let bytes = std::fs::read(&path).map_err(|_| "Couldn't read that file.")?;
                let mime = image::guess_format(&bytes)
                    .ok()
                    .map(|f| f.to_mime_type().to_string());
                Ok(form::emoji_image(&bytes, mime)?)
            })
            .await?;
        self.run(move |inner| async move {
            form::add_emoji(&inner.gateway()?, guild, &shortcode, Some(image))?;
            Ok(())
        })
        .await
    }

    pub async fn rename_emoji(
        &self,
        guild_id: String,
        emoji_id: String,
        shortcode: String,
    ) -> Answer<()> {
        let (guild, emoji) = (id(&guild_id)?, id(&emoji_id)?);
        self.run(move |inner| async move {
            if !form::rename_emoji(&inner.gateway()?, guild, emoji, &shortcode) {
                return Err(form::BAD_SHORTCODE.into());
            }
            Ok(())
        })
        .await
    }

    pub async fn delete_emoji(&self, guild_id: String, emoji_id: String) -> Answer<()> {
        let (guild, emoji) = (id(&guild_id)?, id(&emoji_id)?);
        self.send(ClientMessage::DeleteGuildEmoji {
            guild_id: guild,
            emoji_id: emoji,
        })
        .await
    }

    /// "Choose files", one at a time: checked and decoded as the uploader does, then
    /// held for Add. The error is the uploader's "Skipped …" line.
    pub async fn stage_sound(&self, guild_id: String, path: String) -> Answer<StagedSound> {
        let guild = id(&guild_id)?;
        let file_name = std::path::Path::new(&path)
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default();
        let skipped = |why: &str| CoreError::from(format!("Skipped {file_name}: {why}."));
        let room = self
            .run(move |inner| async move {
                let state = inner.state()?;
                let waiting = inner
                    .staged
                    .borrow()
                    .iter()
                    .filter(|s| s.guild == guild)
                    .count();
                Ok(crate::sound_admin::room_left(&state.peek(), guild, waiting))
            })
            .await?;
        if room == 0 {
            return Err(skipped("no room left"));
        }
        let read = path.clone();
        let checked = self
            .blocking(move || {
                let bytes = std::fs::read(&read).map_err(|_| "couldn't read it".to_string());
                Ok(bytes.and_then(crate::sound_admin::checked))
            })
            .await?;
        let (data_url, secs, pcm) = checked.map_err(|why| skipped(&why))?;
        let name = crate::sound_admin::stem_of(&file_name);
        self.run(move |inner| async move {
            let mut staged = inner.staged.borrow_mut();
            let key = staged.iter().map(|s| s.key + 1).max().unwrap_or(0);
            staged.push(Staged {
                key,
                guild,
                data_url,
                secs,
                pcm,
                name: name.clone(),
            });
            Ok(StagedSound { key, name, secs })
        })
        .await
    }

    pub async fn staged_sounds(&self, guild_id: String) -> Answer<Vec<StagedSound>> {
        let guild = id(&guild_id)?;
        self.run(move |inner| async move {
            Ok(inner
                .staged
                .borrow()
                .iter()
                .filter(|s| s.guild == guild)
                .map(|s| StagedSound {
                    key: s.key,
                    name: s.name.clone(),
                    secs: s.secs,
                })
                .collect())
        })
        .await
    }

    pub async fn discard_sound(&self, key: u64) -> Answer<()> {
        self.run(move |inner| async move {
            inner.staged.borrow_mut().retain(|s| s.key != key);
            inner.listener.changed();
            Ok(())
        })
        .await
    }

    /// Only to this device, at the soundboard volume.
    pub async fn preview_staged_sound(&self, key: u64) -> Answer<()> {
        self.run(move |inner| async move {
            let pcm = inner
                .staged
                .borrow()
                .iter()
                .find(|s| s.key == key)
                .map(|s| s.pcm.clone())
                .ok_or(NO_SUCH_SOUND)?;
            crate::sound_admin::preview(&inner.state()?.peek(), pcm);
            Ok(())
        })
        .await
    }

    /// Add: every name valid and room for all, or nothing; then one upload every
    /// 400 ms, each leaving the staged list as it goes.
    pub async fn add_sounds(&self, guild_id: String, sounds: Vec<SoundUpload>) -> Answer<()> {
        let guild = id(&guild_id)?;
        self.run(move |inner| async move {
            let (state, gateway) = (inner.state()?, inner.gateway()?);
            let (keys, entries): (Vec<u64>, Vec<_>) = {
                let staged = inner.staged.borrow();
                sounds
                    .iter()
                    .filter_map(|u| {
                        let held = staged.iter().find(|s| s.key == u.key && s.guild == guild)?;
                        Some((
                            u.key,
                            (u.name.clone(), held.data_url.clone(), u.emoji.clone()),
                        ))
                    })
                    .unzip()
            };
            let room = crate::sound_admin::room_left(&state.peek(), guild, 0);
            let sends = crate::sound_admin::batch(guild, room, &entries)?;
            let weak = Rc::downgrade(&inner);
            tokio::task::spawn_local(async move {
                for (i, (key, message)) in keys.into_iter().zip(sends).enumerate() {
                    if i > 0 {
                        tokio::time::sleep(crate::sound_admin::UPLOAD_SPACING).await;
                    }
                    gateway.send(message);
                    let Some(inner) = weak.upgrade() else { return };
                    inner.staged.borrow_mut().retain(|s| s.key != key);
                    inner.listener.changed();
                }
            });
            Ok(())
        })
        .await
    }

    pub async fn rename_sound(
        &self,
        guild_id: String,
        sound_id: String,
        name: String,
    ) -> Answer<()> {
        let (guild, sound) = (id(&guild_id)?, id(&sound_id)?);
        self.run(move |inner| async move {
            let held = inner.sound(guild, sound)?;
            if !crate::sound_admin::rename(&inner.gateway()?, &held, &name) {
                return Err(crate::protocol::sound_name(&name)
                    .err()
                    .unwrap_or_default()
                    .into());
            }
            Ok(())
        })
        .await
    }

    /// Shown at once, then the server's list; `None` takes it off.
    pub async fn set_sound_emoji(
        &self,
        guild_id: String,
        sound_id: String,
        emoji: Option<String>,
    ) -> Answer<()> {
        let (guild, sound) = (id(&guild_id)?, id(&sound_id)?);
        self.run(move |inner| async move {
            let held = inner.sound(guild, sound)?;
            crate::sound_admin::set_emoji(
                inner.state()?,
                &inner.gateway()?,
                guild,
                sound,
                held.name,
                emoji,
            );
            Ok(())
        })
        .await
    }

    pub async fn delete_sound(&self, guild_id: String, sound_id: String) -> Answer<()> {
        let (guild, sound) = (id(&guild_id)?, id(&sound_id)?);
        self.run(move |inner| async move {
            crate::sound_admin::delete(&inner.gateway()?, guild, sound);
            Ok(())
        })
        .await
    }

    /// A stored sound's Preview: only to this device, at the soundboard volume.
    /// A decode failure is the toast (`error`), as in the dialog.
    pub async fn preview_sound(&self, guild_id: String, sound_id: String) -> Answer<()> {
        let (guild, sound) = (id(&guild_id)?, id(&sound_id)?);
        self.run(move |inner| async move {
            let state = inner.state()?;
            let found = state
                .peek()
                .guild_sounds
                .get(&guild)
                .and_then(|list| list.iter().find(|x| x.id == sound).cloned())
                .ok_or(NO_SUCH_SOUND)?;
            crate::sound_admin::preview_stored(state, found).await;
            Ok(())
        })
        .await
    }

    /// The star on a soundboard tile: this device's favourites, listed first.
    pub async fn toggle_sound_favorite(&self, sound_id: String) -> Answer<()> {
        let sound = id(&sound_id)?;
        self.run(move |inner| async move {
            crate::sound_admin::toggle_favorite(inner.settings()?, sound);
            Ok(())
        })
        .await
    }

    /// The guild accent dialog's Apply; `None` is "Theme default". Sent only when it
    /// changes and I may manage the guild (trap 21).
    pub async fn set_guild_accent(&self, guild_id: String, hex: Option<String>) -> Answer<()> {
        let guild = id(&guild_id)?;
        let accent = match hex {
            Some(hex) => Some(
                crate::accent_color::Color::parse(&hex)
                    .ok_or(BAD_COLOR)?
                    .hex(),
            ),
            None => None,
        };
        self.run(move |inner| async move {
            let change =
                crate::accent_color::guild_accent_change(&inner.state()?.read(), guild, accent);
            if let Some(change) = change {
                inner.gateway()?.send(change);
            }
            Ok(())
        })
        .await
    }
}

impl Inner {
    fn sound(&self, guild: Id, sound: Id) -> Answer<crate::protocol::GuildSound> {
        self.state()?
            .peek()
            .sounds_of(guild)
            .iter()
            .find(|s| s.id == sound)
            .cloned()
            .ok_or_else(|| NO_SUCH_SOUND.into())
    }
}

fn tab_record(tab: form::GuildTab) -> GuildTab {
    match tab {
        form::GuildTab::Overview => GuildTab::Overview,
        form::GuildTab::Access => GuildTab::Access,
        form::GuildTab::Moderation => GuildTab::Moderation,
        form::GuildTab::Leveling => GuildTab::Leveling,
        form::GuildTab::Roles => GuildTab::Roles,
        form::GuildTab::Emoji => GuildTab::Emoji,
        form::GuildTab::Soundboard => GuildTab::Soundboard,
    }
}

fn gate_record(gate: Gate) -> JoinGate {
    match gate {
        Gate::Open => JoinGate::Open,
        Gate::Rules => JoinGate::Rules,
        Gate::Pow => JoinGate::Pow,
    }
}

fn gate_of(gate: JoinGate) -> Gate {
    match gate {
        JoinGate::Open => Gate::Open,
        JoinGate::Rules => Gate::Rules,
        JoinGate::Pow => Gate::Pow,
    }
}

pub(crate) fn permission_record(p: Grant) -> Permission {
    match p {
        Grant::SendMessages => Permission::SendMessages,
        Grant::ReadMessageHistory => Permission::ReadMessageHistory,
        Grant::AddReactions => Permission::AddReactions,
        Grant::ManageChannels => Permission::ManageChannels,
        Grant::ManageMessages => Permission::ManageMessages,
        Grant::KickMembers => Permission::KickMembers,
        Grant::BanMembers => Permission::BanMembers,
        Grant::ManageRoles => Permission::ManageRoles,
        Grant::ManageGuild => Permission::ManageGuild,
        Grant::CreateInvite => Permission::CreateInvite,
        Grant::ManageEmojis => Permission::ManageEmojis,
        Grant::DisconnectMembers => Permission::DisconnectMembers,
        Grant::MoveMembers => Permission::MoveMembers,
        Grant::ManageXp => Permission::ManageXp,
        Grant::MentionEveryone => Permission::MentionEveryone,
        Grant::ManageEvents => Permission::ManageEvents,
    }
}

pub(crate) fn grant_of(p: Permission) -> Grant {
    match p {
        Permission::SendMessages => Grant::SendMessages,
        Permission::ReadMessageHistory => Grant::ReadMessageHistory,
        Permission::AddReactions => Grant::AddReactions,
        Permission::ManageChannels => Grant::ManageChannels,
        Permission::ManageMessages => Grant::ManageMessages,
        Permission::KickMembers => Grant::KickMembers,
        Permission::BanMembers => Grant::BanMembers,
        Permission::ManageRoles => Grant::ManageRoles,
        Permission::ManageGuild => Grant::ManageGuild,
        Permission::CreateInvite => Grant::CreateInvite,
        Permission::ManageEmojis => Grant::ManageEmojis,
        Permission::DisconnectMembers => Grant::DisconnectMembers,
        Permission::MoveMembers => Grant::MoveMembers,
        Permission::ManageXp => Grant::ManageXp,
        Permission::MentionEveryone => Grant::MentionEveryone,
        Permission::ManageEvents => Grant::ManageEvents,
    }
}

fn sort_of(sort: MemberSort) -> crate::protocol::MemberSort {
    match sort {
        MemberSort::Name => crate::protocol::MemberSort::Name,
        MemberSort::Level => crate::protocol::MemberSort::Level,
        MemberSort::Role => crate::protocol::MemberSort::Role,
        MemberSort::Rank => crate::protocol::MemberSort::Rank,
    }
}

fn sort_record(sort: crate::protocol::MemberSort) -> MemberSort {
    match sort {
        crate::protocol::MemberSort::Name => MemberSort::Name,
        crate::protocol::MemberSort::Level => MemberSort::Level,
        crate::protocol::MemberSort::Role => MemberSort::Role,
        crate::protocol::MemberSort::Rank => MemberSort::Rank,
    }
}

fn leveling_record(l: &crate::protocol::Leveling) -> LevelingDraft {
    LevelingDraft {
        enabled: l.enabled,
        per_message: l.per_message,
        per_reaction: l.per_reaction,
        per_voice_minute: l.per_voice_minute,
        cooldown_secs: l.cooldown_secs,
        channels: l.channels.iter().map(Id::to_string).collect(),
        tiers: l
            .tiers
            .iter()
            .map(|t| TierDraft {
                xp: t.xp,
                name: t.name.clone(),
                color: t.color.clone(),
                emoji: t.emoji.clone(),
            })
            .collect(),
        member_sort: sort_record(l.member_sort),
        level_up_post: match l.level_up_post {
            crate::protocol::LevelUpPost::Off => LevelUpPost::Off,
            crate::protocol::LevelUpPost::Earned => LevelUpPost::Earned,
            crate::protocol::LevelUpPost::Channel(c) => LevelUpPost::Channel {
                channel_id: c.to_string(),
            },
        },
        level_up_message: l.level_up_message.clone(),
    }
}

fn leveling_of(l: LevelingDraft) -> Answer<crate::protocol::Leveling> {
    Ok(crate::protocol::Leveling {
        enabled: l.enabled,
        per_message: l.per_message,
        per_reaction: l.per_reaction,
        per_voice_minute: l.per_voice_minute,
        cooldown_secs: l.cooldown_secs,
        channels: l.channels.iter().map(|c| id(c)).collect::<Answer<_>>()?,
        tiers: l
            .tiers
            .into_iter()
            .map(|t| crate::protocol::LevelTier {
                xp: t.xp,
                name: t.name,
                color: t.color,
                emoji: t.emoji,
            })
            .collect(),
        member_sort: sort_of(l.member_sort),
        level_up_post: match l.level_up_post {
            LevelUpPost::Off => crate::protocol::LevelUpPost::Off,
            LevelUpPost::Earned => crate::protocol::LevelUpPost::Earned,
            LevelUpPost::Channel { channel_id } => {
                crate::protocol::LevelUpPost::Channel(id(&channel_id)?)
            }
        },
        level_up_message: l.level_up_message,
    })
}

fn draft_record(d: &Draft) -> GuildSettingsDraft {
    GuildSettingsDraft {
        name: d.name.clone(),
        description: d.description.clone(),
        icon: d.icon.clone(),
        banner: d.banner.clone(),
        private: d.private,
        retention: d.retention.clone(),
        gate: gate_record(d.gate),
        rules: d.rules.clone(),
        leveling: leveling_record(&d.leveling),
        panic_mode: d.panic_mode,
    }
}

fn draft_of(d: GuildSettingsDraft) -> Answer<Draft> {
    Ok(Draft {
        name: d.name,
        description: d.description,
        icon: d.icon,
        banner: d.banner,
        private: d.private,
        retention: d.retention,
        gate: gate_of(d.gate),
        rules: d.rules,
        leveling: leveling_of(d.leveling)?,
        panic_mode: d.panic_mode,
    })
}

pub(crate) fn guild_settings(
    s: &AppState,
    settings: &ClientSettings,
    guild: Id,
) -> Option<GuildSettings> {
    let g = s.guilds.iter().find(|g| g.id == guild)?;
    let can = form::abilities(s, guild);
    let limits = &s.server_info.limits;
    let retention_cap = limits.max_message_retention_days;
    let (channels, hidden) = form::earning_channels(s, guild);
    let gate = |gate: Gate, label: &str, hint: &str| GateChoice {
        gate: gate_record(gate),
        label: crate::i18n::text(label, &[]),
        hint: crate::i18n::text(hint, &[]),
    };
    let adder = |by: &str, at: i64| form::provenance(by, &s.display_name(by), at);
    Some(GuildSettings {
        guild_id: guild.to_string(),
        name: g.name.clone(),
        tabs: form::tabs(can)
            .into_iter()
            .map(|t| {
                let (title, blurb) = t.heading();
                TabInfo {
                    tab: tab_record(t),
                    title: crate::i18n::label(title).to_string(),
                    blurb: crate::i18n::label(blurb).to_string(),
                }
            })
            .collect(),
        can: SettingsAbilities {
            manage: can.manage,
            roles: can.roles,
            emojis: can.emojis,
            sounds: can.sounds,
            ban: can.ban,
            owner: can.owner,
        },
        draft: draft_record(&Draft::of(g, limits)),
        limits: SettingsLimits {
            name_chars: form::NAME_MAX_CHARS as u32,
            description_chars: form::DESCRIPTION_MAX_CHARS as u32,
            rules_chars: form::RULES_MAX_CHARS as u32,
            retention_cap,
            max_xp_per_action: crate::protocol::MAX_XP_PER_ACTION,
            max_cooldown_secs: crate::protocol::MAX_XP_COOLDOWN,
            max_tiers: crate::protocol::MAX_TIERS as u32,
            tier_name_chars: crate::protocol::MAX_TIER_NAME as u32,
            level_up_message_chars: crate::protocol::MAX_LEVEL_UP_MESSAGE as u32,
            role_name_chars: 32,
            max_emojis: crate::protocol::MAX_EMOJIS_PER_GUILD as u32,
            emoji_bytes: form::MAX_EMOJI_BYTES as u64,
            shortcode_chars: crate::protocol::MAX_SHORTCODE_LEN as u32,
            max_sounds: MAX_SOUNDS_PER_GUILD as u32,
            sound_bytes: MAX_SOUND_BYTES as u64,
            sound_millis: (MAX_SOUND_SECS * 1000.0).round() as u32,
            sound_secs_text: MAX_SOUND_SECS.to_string(),
            sound_name_chars: MAX_SOUND_NAME_LEN as u32,
        },
        image_help: format!(
            "{}{}",
            crate::i18n::text("Icon: square works best. Banner: wide (about 4:1). ", &[]),
            crate::i18n::label(crate::profile_editor::IMAGE_HELP)
        ),
        invite: s.invites.get(&guild).cloned(),
        gates: vec![
            gate(Gate::Open, "join freely", "Anyone can join instantly."),
            gate(
                Gate::Rules,
                "accept rules",
                "Members see the rules and must accept before joining.",
            ),
            gate(
                Gate::Pow,
                "solve a challenge",
                "Members' devices solve a proof-of-work — slows automated raids.",
            ),
        ],
        retention_hint: match retention_cap {
            Some(cap) => crate::i18n::text(
                "Messages older than this are deleted (hourly sweep). This server keeps them at most {0} days, which also applies when blank.",
                &[cap.to_string()],
            ),
            None => crate::i18n::text(
                "Messages older than this are deleted (hourly sweep). Blank keeps everything forever.",
                &[],
            ),
        },
        bans: s
            .bans
            .get(&guild)
            .map(|users| {
                users
                    .iter()
                    .map(|u| BannedUser {
                        pubkey: u.pubkey.clone(),
                        username: u.username.clone(),
                    })
                    .collect()
            })
            .unwrap_or_default(),
        audit: form::audit_shown(s, guild)
            .into_iter()
            .map(|e| AuditRow {
                at_millis: e.at_ms,
                actor_name: s.display_name(&e.actor_pubkey),
                actor_pubkey: e.actor_pubkey,
                action: crate::i18n::label(&e.action).to_string(),
                target: e.target,
                detail: e.detail,
            })
            .collect(),
        earning_channels: channels
            .iter()
            .map(|c| EarningChannel {
                channel_id: c.id.to_string(),
                label: if matches!(c.kind, crate::protocol::ChannelKind::Voice) {
                    format!("🔊 {}", c.name)
                } else {
                    format!("# {}", c.name)
                },
            })
            .collect(),
        hidden_channels: hidden,
        level_up_channels: channels
            .iter()
            .filter(|c| c.kind == crate::protocol::ChannelKind::Text)
            .map(|c| EarningChannel {
                channel_id: c.id.to_string(),
                label: format!("# {}", c.name),
            })
            .collect(),
        roles: s
            .roles_of(guild)
            .iter()
            .map(|r| RoleRow {
                id: r.id.to_string(),
                name: r.name.clone(),
                color: r.color.clone(),
                position: r.position,
                permissions: r
                    .permissions
                    .iter()
                    .copied()
                    .map(permission_record)
                    .collect(),
            })
            .collect(),
        permissions: crate::role_admin::grants(can.owner)
            .into_iter()
            .map(|g| PermissionChoice {
                permission: permission_record(g.permission),
                label: crate::i18n::label(g.permission.label()).to_string(),
                description: crate::i18n::label(g.permission.description()).to_string(),
                owner_only: g.owner_only,
                locked: g.locked,
            })
            .collect(),
        member_sort: sort_record(g.leveling.member_sort),
        emojis: s
            .emojis_of(guild)
            .iter()
            .map(|e| GuildEmojiRow {
                id: e.id.to_string(),
                shortcode: e.shortcode.clone(),
                media: project::sentinel(&e.image),
                provenance: adder(&e.added_by, e.created_ms),
            })
            .collect(),
        sounds: s
            .sounds_of(guild)
            .iter()
            .map(|x| SoundRow {
                id: x.id.to_string(),
                name: x.name.clone(),
                emoji: x.emoji.clone(),
                provenance: adder(&x.added_by, x.created_ms),
                ready: crate::voice_controls::blob_of(s, x).is_some(),
                favorite: settings.soundboard_favorites.contains(&x.id),
            })
            .collect(),
        accent: g.accent.clone(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_snapshot_round_trips_its_draft_and_lists_only_my_tabs() {
        let mut s = AppState::empty();
        s.self_user = Some(crate::protocol::User {
            pubkey: "me".into(),
            username: "Me".into(),
        });
        let gid = Id::from_u128(4);
        s.guilds.push(
            serde_json::from_value(serde_json::json!({
                "id": gid, "name": "Club", "owner_pubkey": "me", "icon_image": "media:abc.png"
            }))
            .unwrap(),
        );
        let snap = guild_settings(&s, &ClientSettings::default(), gid).unwrap();
        assert!(snap.can.owner && snap.can.manage);
        assert_eq!(snap.tabs.len(), 7);
        assert_eq!(snap.draft.icon.as_deref(), Some("media:abc.png"));
        let draft = draft_of(snap.draft.clone()).unwrap();
        let g = &s.guilds[0];
        assert!(!form::changes(g, &s.server_info.limits, &draft).dirty());
        assert!(snap.permissions.iter().all(|p| !p.locked));
        assert_eq!(snap.gates.len(), 3);
        assert_eq!(
            (
                snap.limits.sound_millis,
                snap.limits.sound_secs_text.as_str()
            ),
            (5500, "5.5"),
            "the half second survives"
        );
    }
}
