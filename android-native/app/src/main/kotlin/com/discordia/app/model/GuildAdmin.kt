package com.discordia.app.model

import androidx.compose.runtime.Immutable

// The FFI's invite, Add guild and guild settings records, one to one; `UInt` is `Int`, `ULong` is `Long`.

/** `GuildInvite`: the invite dialog, read after `openGuildInvite`. */
@Immutable
data class GuildInvite(
    val guildId: String,
    val guildName: String,
    /** The guild's standing code; null while it is fetched. */
    val code: String?,
    /** What a friend adds as a server, best first; empty when only this machine reaches it. */
    val addresses: List<String>,
    /** With no address: the hint says to turn on direct connections rather than to ask the operator. */
    val selfHosted: Boolean,
    val `public`: Boolean,
    /** "Copy invite message": both steps, once there are an address and a code. */
    val message: String?,
    val canInvite: Boolean,
    val canRotate: Boolean,
)

/** `HubFinish`: the last request succeeded, until the next `openGuildHub`. */
enum class HubFinish { Joined, Rules }

/** A public guild not joined yet; [icon] is its icon text, the name's first letter without one. */
@Immutable
data class CatalogEntry(val id: String, val name: String, val icon: String?, val memberCount: Int)

/** `GuildHub`: Add guild's state, filtered by the Explore search. */
@Immutable
data class GuildHub(
    val ready: Boolean = false,
    val mayCreate: Boolean = false,
    /** A request waits for the server, and nothing else may start. */
    val busy: Boolean = false,
    val error: String? = null,
    val finished: HubFinish? = null,
    val catalog: List<CatalogEntry> = emptyList(),
    val catalogLoading: Boolean = false,
    /** A page has arrived: an empty list means "No more public guilds here". */
    val catalogLoaded: Boolean = false,
    val hasMore: Boolean = false,
    val nameMaxChars: Int = 64,
)

/** `GuildTab`, in the order the settings list them. [Files] is this app's own page: the core never names it. */
enum class GuildTab { Overview, Access, Files, Moderation, Leveling, Roles, Emoji, Soundboard }

/** [title] and [blurb] arrive in the client's language. */
@Immutable
data class TabInfo(val tab: GuildTab, val title: String, val blurb: String)

/** Hides dead-end UI only (trap 5). [sounds] is Manage guild: a sound plays into every call. */
@Immutable
data class SettingsAbilities(
    val manage: Boolean = false,
    val roles: Boolean = false,
    val emojis: Boolean = false,
    val sounds: Boolean = false,
    val ban: Boolean = false,
    /** Only the owner may grant Manage Roles and Manage Guild. */
    val owner: Boolean = false,
)

/** `protocol::JoinGate`. */
enum class JoinGate { Open, Rules, Pow }

@Immutable
data class GateChoice(val gate: JoinGate, val label: String, val hint: String)

/** A rank as typed: [color] `#rrggbb` or null for the theme's, [emoji] a character or a guild `:code:`. */
@Immutable
data class TierDraft(val xp: Long, val name: String, val color: String?, val emoji: String)

/** [channels] empty means every channel pays; [tiers] as typed, sorted by the server. */
@Immutable
data class LevelingDraft(
    val enabled: Boolean,
    val perMessage: Int,
    val perReaction: Int,
    val perVoiceMinute: Int,
    val cooldownSecs: Int,
    val channels: List<String>,
    val tiers: List<TierDraft>,
    val memberSort: MemberSort,
    val levelUpPost: LevelUpPost = LevelUpPost.Off,
    /** `{user}`, `{level}` and `{rank}` are filled in by the server. */
    val levelUpMessage: String = DEFAULT_LEVEL_UP_MESSAGE,
)

/** `protocol::LevelUpPost`: [Earned] is the text channel the point came from; a voice minute, the first one. */
@Immutable
sealed interface LevelUpPost {
    data object Off : LevelUpPost
    data object Earned : LevelUpPost
    data class Channel(val channelId: String) : LevelUpPost
}

const val DEFAULT_LEVEL_UP_MESSAGE = "Congratulations {user}, you've reached level {level}!"

/** Everything the one Save covers; `GuildSettings.draft` is it as saved. */
@Immutable
data class GuildSettingsDraft(
    val name: String,
    val description: String,
    /** A kept `media:` sentinel, handed back unchanged, or what `profilePicture` made. */
    val icon: String?,
    val banner: String?,
    /** Invite-only: hidden from Explore. */
    val `private`: Boolean,
    /** Days as typed; blank keeps them, up to the server's cap. */
    val retention: String,
    val gate: JoinGate,
    val rules: String,
    val leveling: LevelingDraft,
    /** Lockdown: every new join refused. */
    val panicMode: Boolean,
)

/** What Save would send: whether it is offered, and the tabs with an edit not saved yet. */
@Immutable
data class DraftState(val dirty: Boolean = false, val nameEmpty: Boolean = false, val unsaved: List<GuildTab> = emptyList())

@Immutable
data class BannedUser(val pubkey: String, val username: String)

/** [actorName] resolved at read (trap 8); [action] in the client's English. */
@Immutable
data class AuditRow(
    val atMillis: Long,
    val actorPubkey: String,
    val actorName: String,
    val action: String,
    val target: String,
    val detail: String,
)

/** [label] is `# name` or `🔊 name`. */
@Immutable
data class EarningChannel(val channelId: String, val label: String)

/** `protocol::Permission`. */
enum class Permission {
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

/** A role as the editor holds it; [color] is `#rrggbb` as stored. */
@Immutable
data class RoleRow(val id: String, val name: String, val color: String?, val position: Int, val permissions: List<Permission>)

/** [locked]: owner-only and I am not the owner, so the box is off. */
@Immutable
data class PermissionChoice(
    val permission: Permission,
    val label: String,
    val description: String,
    val ownerOnly: Boolean,
    val locked: Boolean,
)

/** [provenance] is "added by Ana · 2026-08-14", or null when nothing is known. */
@Immutable
data class GuildEmojiRow(val id: String, val shortcode: String, val media: String, val provenance: String?)

/** [ready]: its audio is here; [favorite] is this device's star. */
@Immutable
data class SoundRow(
    val id: String,
    val name: String,
    val emoji: String?,
    val provenance: String?,
    val ready: Boolean,
    val favorite: Boolean,
)

/** A checked file waiting for Add; [key] is what `addSounds`, `discardSound` and `previewStagedSound` take. */
@Immutable
data class StagedSound(val key: Long, val name: String, val secs: Float)

@Immutable
data class SoundUpload(val key: Long, val name: String, val emoji: String?)

@Immutable
data class SettingsLimits(
    val nameChars: Int,
    val descriptionChars: Int,
    val rulesChars: Int,
    /** The server's longest retention; null keeps messages forever when blank. */
    val retentionCap: Int?,
    val maxXpPerAction: Int,
    val maxCooldownSecs: Int,
    val maxTiers: Int,
    val tierNameChars: Int,
    val levelUpMessageChars: Int,
    val roleNameChars: Int,
    val maxEmojis: Int,
    val emojiBytes: Long,
    val shortcodeChars: Int,
    val maxSounds: Int,
    val soundBytes: Long,
    /** The length cap; 5.5 s is 5500. */
    val soundMillis: Int,
    /** The cap as the hint writes its `{1}` ("5.5"). */
    val soundSecsText: String,
    val soundNameChars: Int,
)

/** `GuildSettings`: one snapshot for every tab, read after `openGuildSettings`. */
@Immutable
data class GuildSettings(
    val guildId: String,
    val name: String,
    /** Only the tabs I may use, in order; empty means nothing to show. */
    val tabs: List<TabInfo>,
    val can: SettingsAbilities,
    val draft: GuildSettingsDraft,
    val limits: SettingsLimits,
    val imageHelp: String,
    /** Access: the standing code, null while it is fetched. */
    val invite: String?,
    val gates: List<GateChoice>,
    val retentionHint: String,
    val bans: List<BannedUser>,
    /** Newest first, at most 50. */
    val audit: List<AuditRow>,
    val earningChannels: List<EarningChannel>,
    /** "Hidden channels never earn." is shown. */
    val hiddenChannels: Boolean,
    /** The text channels a level-up may be posted in. */
    val levelUpChannels: List<EarningChannel>,
    /** Top first. */
    val roles: List<RoleRow>,
    val permissions: List<PermissionChoice>,
    /** As saved; `setMemberSort` applies at once. */
    val memberSort: MemberSort,
    val emojis: List<GuildEmojiRow>,
    val sounds: List<SoundRow>,
    /** `#rrggbb`; null follows each person's theme. */
    val accent: String?,
)
