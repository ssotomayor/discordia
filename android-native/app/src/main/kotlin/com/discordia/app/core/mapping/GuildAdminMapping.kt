package com.discordia.app.core.mapping

import com.discordia.app.model.AuditRow
import com.discordia.app.model.BannedUser
import com.discordia.app.model.CatalogEntry
import com.discordia.app.model.DraftState
import com.discordia.app.model.EarningChannel
import com.discordia.app.model.GateChoice
import com.discordia.app.model.GuildEmojiRow
import com.discordia.app.model.GuildHub
import com.discordia.app.model.GuildInvite
import com.discordia.app.model.GuildSettings
import com.discordia.app.model.GuildSettingsDraft
import com.discordia.app.model.GuildTab
import com.discordia.app.model.HubFinish
import com.discordia.app.model.JoinGate
import com.discordia.app.model.LevelUpPost
import com.discordia.app.model.LevelingDraft
import com.discordia.app.model.MemberSort
import com.discordia.app.model.Permission
import com.discordia.app.model.PermissionChoice
import com.discordia.app.model.RoleRow
import com.discordia.app.model.SettingsAbilities
import com.discordia.app.model.SettingsLimits
import com.discordia.app.model.SoundRow
import com.discordia.app.model.SoundUpload
import com.discordia.app.model.StagedSound
import com.discordia.app.model.TabInfo
import com.discordia.app.model.TierDraft
import com.discordia.app.ffi.AuditRow as FfiAuditRow
import com.discordia.app.ffi.CatalogEntry as FfiCatalogEntry
import com.discordia.app.ffi.DraftState as FfiDraftState
import com.discordia.app.ffi.GuildHub as FfiGuildHub
import com.discordia.app.ffi.GuildInvite as FfiGuildInvite
import com.discordia.app.ffi.GuildSettings as FfiGuildSettings
import com.discordia.app.ffi.GuildSettingsDraft as FfiGuildSettingsDraft
import com.discordia.app.ffi.GuildTab as FfiGuildTab
import com.discordia.app.ffi.HubFinish as FfiHubFinish
import com.discordia.app.ffi.JoinGate as FfiJoinGate
import com.discordia.app.ffi.LevelUpPost as FfiLevelUpPost
import com.discordia.app.ffi.LevelingDraft as FfiLevelingDraft
import com.discordia.app.ffi.MemberSort as FfiMemberSort
import com.discordia.app.ffi.Permission as FfiPermission
import com.discordia.app.ffi.SettingsLimits as FfiSettingsLimits
import com.discordia.app.ffi.SoundUpload as FfiSoundUpload
import com.discordia.app.ffi.StagedSound as FfiStagedSound
import com.discordia.app.ffi.TierDraft as FfiTierDraft

// Invites, Add guild and guild settings: `model/GuildAdmin.kt` mirrors these records field for field.

fun guildInvite(i: FfiGuildInvite) = GuildInvite(
    guildId = i.guildId,
    guildName = i.guildName,
    code = i.code,
    addresses = i.addresses,
    selfHosted = i.selfHosted,
    `public` = i.`public`,
    message = i.message,
    canInvite = i.canInvite,
    canRotate = i.canRotate,
)

fun hubFinish(f: FfiHubFinish) = when (f) {
    FfiHubFinish.JOINED -> HubFinish.Joined
    FfiHubFinish.RULES -> HubFinish.Rules
}

fun catalogEntry(e: FfiCatalogEntry) = CatalogEntry(e.id, e.name, e.icon, e.memberCount.toInt())

fun guildHub(h: FfiGuildHub) = GuildHub(
    ready = h.ready,
    mayCreate = h.mayCreate,
    busy = h.busy,
    error = h.error,
    finished = h.finished?.let(::hubFinish),
    catalog = h.catalog.map(::catalogEntry),
    catalogLoading = h.catalogLoading,
    catalogLoaded = h.catalogLoaded,
    hasMore = h.hasMore,
    nameMaxChars = h.nameMaxChars.toInt(),
)

fun guildTab(t: FfiGuildTab) = when (t) {
    FfiGuildTab.OVERVIEW -> GuildTab.Overview
    FfiGuildTab.ACCESS -> GuildTab.Access
    FfiGuildTab.MODERATION -> GuildTab.Moderation
    FfiGuildTab.LEVELING -> GuildTab.Leveling
    FfiGuildTab.ROLES -> GuildTab.Roles
    FfiGuildTab.EMOJI -> GuildTab.Emoji
    FfiGuildTab.SOUNDBOARD -> GuildTab.Soundboard
}

fun joinGate(g: FfiJoinGate) = when (g) {
    FfiJoinGate.OPEN -> JoinGate.Open
    FfiJoinGate.RULES -> JoinGate.Rules
    FfiJoinGate.POW -> JoinGate.Pow
}

fun ffiJoinGate(g: JoinGate) = when (g) {
    JoinGate.Open -> FfiJoinGate.OPEN
    JoinGate.Rules -> FfiJoinGate.RULES
    JoinGate.Pow -> FfiJoinGate.POW
}

fun memberSort(s: FfiMemberSort) = when (s) {
    FfiMemberSort.NAME -> MemberSort.Name
    FfiMemberSort.LEVEL -> MemberSort.Level
    FfiMemberSort.ROLE -> MemberSort.Role
    FfiMemberSort.RANK -> MemberSort.Rank
}

fun ffiMemberSort(s: MemberSort) = when (s) {
    MemberSort.Name -> FfiMemberSort.NAME
    MemberSort.Level -> FfiMemberSort.LEVEL
    MemberSort.Role -> FfiMemberSort.ROLE
    MemberSort.Rank -> FfiMemberSort.RANK
}

fun permission(p: FfiPermission) = when (p) {
    FfiPermission.SEND_MESSAGES -> Permission.SendMessages
    FfiPermission.READ_MESSAGE_HISTORY -> Permission.ReadMessageHistory
    FfiPermission.ADD_REACTIONS -> Permission.AddReactions
    FfiPermission.MANAGE_CHANNELS -> Permission.ManageChannels
    FfiPermission.MANAGE_MESSAGES -> Permission.ManageMessages
    FfiPermission.KICK_MEMBERS -> Permission.KickMembers
    FfiPermission.BAN_MEMBERS -> Permission.BanMembers
    FfiPermission.MANAGE_ROLES -> Permission.ManageRoles
    FfiPermission.MANAGE_GUILD -> Permission.ManageGuild
    FfiPermission.CREATE_INVITE -> Permission.CreateInvite
    FfiPermission.MANAGE_EMOJIS -> Permission.ManageEmojis
    FfiPermission.DISCONNECT_MEMBERS -> Permission.DisconnectMembers
    FfiPermission.MOVE_MEMBERS -> Permission.MoveMembers
    FfiPermission.MANAGE_XP -> Permission.ManageXp
    FfiPermission.MENTION_EVERYONE -> Permission.MentionEveryone
    FfiPermission.MANAGE_EVENTS -> Permission.ManageEvents
}

fun ffiPermission(p: Permission) = when (p) {
    Permission.SendMessages -> FfiPermission.SEND_MESSAGES
    Permission.ReadMessageHistory -> FfiPermission.READ_MESSAGE_HISTORY
    Permission.AddReactions -> FfiPermission.ADD_REACTIONS
    Permission.ManageChannels -> FfiPermission.MANAGE_CHANNELS
    Permission.ManageMessages -> FfiPermission.MANAGE_MESSAGES
    Permission.KickMembers -> FfiPermission.KICK_MEMBERS
    Permission.BanMembers -> FfiPermission.BAN_MEMBERS
    Permission.ManageRoles -> FfiPermission.MANAGE_ROLES
    Permission.ManageGuild -> FfiPermission.MANAGE_GUILD
    Permission.CreateInvite -> FfiPermission.CREATE_INVITE
    Permission.ManageEmojis -> FfiPermission.MANAGE_EMOJIS
    Permission.DisconnectMembers -> FfiPermission.DISCONNECT_MEMBERS
    Permission.MoveMembers -> FfiPermission.MOVE_MEMBERS
    Permission.ManageXp -> FfiPermission.MANAGE_XP
    Permission.MentionEveryone -> FfiPermission.MENTION_EVERYONE
    Permission.ManageEvents -> FfiPermission.MANAGE_EVENTS
}

fun tierDraft(t: FfiTierDraft) = TierDraft(t.xp.toLong(), t.name, t.color, t.emoji)

fun ffiTierDraft(t: TierDraft) = FfiTierDraft(t.xp.coerceAtLeast(0).toULong(), t.name, t.color, t.emoji)

fun levelingDraft(l: FfiLevelingDraft) = LevelingDraft(
    enabled = l.enabled,
    perMessage = l.perMessage.toInt(),
    perReaction = l.perReaction.toInt(),
    perVoiceMinute = l.perVoiceMinute.toInt(),
    cooldownSecs = l.cooldownSecs.toInt(),
    channels = l.channels,
    tiers = l.tiers.map(::tierDraft),
    memberSort = memberSort(l.memberSort),
    levelUpPost = when (val post = l.levelUpPost) {
        is FfiLevelUpPost.Off -> LevelUpPost.Off
        is FfiLevelUpPost.Earned -> LevelUpPost.Earned
        is FfiLevelUpPost.Channel -> LevelUpPost.Channel(post.channelId)
    },
    levelUpMessage = l.levelUpMessage,
)

fun ffiLevelingDraft(l: LevelingDraft) = FfiLevelingDraft(
    enabled = l.enabled,
    perMessage = l.perMessage.coerceAtLeast(0).toUInt(),
    perReaction = l.perReaction.coerceAtLeast(0).toUInt(),
    perVoiceMinute = l.perVoiceMinute.coerceAtLeast(0).toUInt(),
    cooldownSecs = l.cooldownSecs.coerceAtLeast(0).toUInt(),
    channels = l.channels,
    tiers = l.tiers.map(::ffiTierDraft),
    memberSort = ffiMemberSort(l.memberSort),
    levelUpPost = when (val post = l.levelUpPost) {
        LevelUpPost.Off -> FfiLevelUpPost.Off
        LevelUpPost.Earned -> FfiLevelUpPost.Earned
        is LevelUpPost.Channel -> FfiLevelUpPost.Channel(post.channelId)
    },
    levelUpMessage = l.levelUpMessage,
)

fun guildSettingsDraft(d: FfiGuildSettingsDraft) = GuildSettingsDraft(
    name = d.name,
    description = d.description,
    icon = d.icon,
    banner = d.banner,
    `private` = d.`private`,
    retention = d.retention,
    gate = joinGate(d.gate),
    rules = d.rules,
    leveling = levelingDraft(d.leveling),
    panicMode = d.panicMode,
)

fun ffiGuildSettingsDraft(d: GuildSettingsDraft) = FfiGuildSettingsDraft(
    name = d.name,
    description = d.description,
    icon = d.icon,
    banner = d.banner,
    `private` = d.`private`,
    retention = d.retention,
    gate = ffiJoinGate(d.gate),
    rules = d.rules,
    leveling = ffiLevelingDraft(d.leveling),
    panicMode = d.panicMode,
)

fun draftState(d: FfiDraftState) = DraftState(d.dirty, d.nameEmpty, d.unsaved.map(::guildTab))

fun auditRow(a: FfiAuditRow) = AuditRow(a.atMillis, a.actorPubkey, a.actorName, a.action, a.target, a.detail)

fun settingsLimits(l: FfiSettingsLimits) = SettingsLimits(
    nameChars = l.nameChars.toInt(),
    descriptionChars = l.descriptionChars.toInt(),
    rulesChars = l.rulesChars.toInt(),
    retentionCap = l.retentionCap?.toInt(),
    maxXpPerAction = l.maxXpPerAction.toInt(),
    maxCooldownSecs = l.maxCooldownSecs.toInt(),
    maxTiers = l.maxTiers.toInt(),
    tierNameChars = l.tierNameChars.toInt(),
    levelUpMessageChars = l.levelUpMessageChars.toInt(),
    roleNameChars = l.roleNameChars.toInt(),
    maxEmojis = l.maxEmojis.toInt(),
    emojiBytes = l.emojiBytes.toLong(),
    shortcodeChars = l.shortcodeChars.toInt(),
    maxSounds = l.maxSounds.toInt(),
    soundBytes = l.soundBytes.toLong(),
    soundMillis = l.soundMillis.toInt(),
    soundSecsText = l.soundSecsText,
    soundNameChars = l.soundNameChars.toInt(),
)

fun guildSettings(g: FfiGuildSettings) = GuildSettings(
    guildId = g.guildId,
    name = g.name,
    tabs = g.tabs.map { TabInfo(guildTab(it.tab), it.title, it.blurb) },
    can = SettingsAbilities(g.can.manage, g.can.roles, g.can.emojis, g.can.sounds, g.can.ban, g.can.owner),
    draft = guildSettingsDraft(g.draft),
    limits = settingsLimits(g.limits),
    imageHelp = g.imageHelp,
    invite = g.invite,
    gates = g.gates.map { GateChoice(joinGate(it.gate), it.label, it.hint) },
    retentionHint = g.retentionHint,
    bans = g.bans.map { BannedUser(it.pubkey, it.username) },
    audit = g.audit.map(::auditRow),
    earningChannels = g.earningChannels.map { EarningChannel(it.channelId, it.label) },
    hiddenChannels = g.hiddenChannels,
    levelUpChannels = g.levelUpChannels.map { EarningChannel(it.channelId, it.label) },
    roles = g.roles.map { RoleRow(it.id, it.name, it.color, it.position.toInt(), it.permissions.map(::permission)) },
    permissions = g.permissions.map { PermissionChoice(permission(it.permission), it.label, it.description, it.ownerOnly, it.locked) },
    memberSort = memberSort(g.memberSort),
    emojis = g.emojis.map { GuildEmojiRow(it.id, it.shortcode, it.media, it.provenance) },
    sounds = g.sounds.map { SoundRow(it.id, it.name, it.emoji, it.provenance, it.ready, it.favorite) },
    accent = g.accent,
)

fun stagedSound(s: FfiStagedSound) = StagedSound(s.key.toLong(), s.name, s.secs)

fun ffiSoundUpload(u: SoundUpload) = FfiSoundUpload(u.key.toULong(), u.name, u.emoji)
