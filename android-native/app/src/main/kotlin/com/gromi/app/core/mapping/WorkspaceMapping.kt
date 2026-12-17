package com.gromi.app.core.mapping

import com.gromi.app.model.ActivityInfo
import com.gromi.app.model.ActivityKind
import com.gromi.app.model.AgentLabel
import com.gromi.app.model.Channel
import com.gromi.app.model.ChannelAccess
import com.gromi.app.model.ChannelKind
import com.gromi.app.model.ChannelPosition
import com.gromi.app.model.DividerStyle
import com.gromi.app.model.GlobalXp
import com.gromi.app.model.Guild
import com.gromi.app.model.GuildAbilities
import com.gromi.app.model.LevelProgress
import com.gromi.app.model.LevelTier
import com.gromi.app.model.Leveling
import com.gromi.app.model.Member
import com.gromi.app.model.MemberAbilities
import com.gromi.app.model.MemberSort
import com.gromi.app.model.MyAccount
import com.gromi.app.model.Presence
import com.gromi.app.model.ProfileCard
import com.gromi.app.model.RailState
import com.gromi.app.model.Role
import com.gromi.app.model.RulesPrompt
import com.gromi.app.model.ServerReach
import com.gromi.app.model.SwitchPrompt
import com.gromi.app.ffi.ActivityKind as FfiActivityKind
import com.gromi.app.ffi.Channel as FfiChannel
import com.gromi.app.ffi.ChannelAccess as FfiChannelAccess
import com.gromi.app.ffi.ChannelKind as FfiChannelKind
import com.gromi.app.ffi.ChannelPosition as FfiChannelPosition
import com.gromi.app.ffi.DividerStyle as FfiDividerStyle
import com.gromi.app.ffi.Guild as FfiGuild
import com.gromi.app.ffi.LevelProgress as FfiLevelProgress
import com.gromi.app.ffi.Member as FfiMember
import com.gromi.app.ffi.MemberSort as FfiMemberSort
import com.gromi.app.ffi.MyAccount as FfiMyAccount
import com.gromi.app.ffi.Presence as FfiPresence
import com.gromi.app.ffi.ProfileCard as FfiProfileCard
import com.gromi.app.ffi.RailState as FfiRailState
import com.gromi.app.ffi.Role as FfiRole
import com.gromi.app.ffi.RulesPrompt as FfiRulesPrompt
import com.gromi.app.ffi.ServerReach as FfiServerReach
import com.gromi.app.ffi.SwitchPrompt as FfiSwitchPrompt

fun guild(g: FfiGuild) = Guild(
    id = g.id,
    name = g.name,
    icon = g.icon,
    ownerPubkey = g.ownerPubkey,
    accent = g.accent,
    unread = g.unread,
    mentions = g.mentions.toInt(),
    muted = g.muted,
    liveEvent = g.liveEvent,
    leveling = Leveling(
        enabled = g.leveling.enabled,
        tiers = g.leveling.tiers.map { LevelTier(it.xp.toLong(), it.name, it.color, it.emoji, it.emojiMedia) },
        memberSort = when (g.leveling.memberSort) {
            FfiMemberSort.NAME -> MemberSort.Name
            FfiMemberSort.LEVEL -> MemberSort.Level
            FfiMemberSort.ROLE -> MemberSort.Role
            FfiMemberSort.RANK -> MemberSort.Rank
        },
    ),
    can = GuildAbilities(
        manageChannels = g.can.manageChannels,
        invite = g.can.invite,
        manageGuild = g.can.manageGuild,
        manageRoles = g.can.manageRoles,
        owner = g.can.owner,
        canBeDefault = g.can.canBeDefault,
        isDefault = g.can.isDefault,
        canDelete = g.can.canDelete,
    ),
    iconImage = g.iconImage,
    banner = g.banner,
)

fun channelKind(kind: FfiChannelKind) = when (kind) {
    FfiChannelKind.TEXT -> ChannelKind.Text
    FfiChannelKind.VOICE -> ChannelKind.Voice
    FfiChannelKind.CATEGORY -> ChannelKind.Category
    FfiChannelKind.DIVIDER -> ChannelKind.Divider
}

fun ffiChannelKind(kind: ChannelKind) = when (kind) {
    ChannelKind.Text -> FfiChannelKind.TEXT
    ChannelKind.Voice -> FfiChannelKind.VOICE
    ChannelKind.Category -> FfiChannelKind.CATEGORY
    ChannelKind.Divider -> FfiChannelKind.DIVIDER
}

fun ffiDivider(style: DividerStyle) = when (style) {
    DividerStyle.Title -> FfiDividerStyle.TITLE
    DividerStyle.Centered -> FfiDividerStyle.CENTERED
}

fun channel(c: FfiChannel) = Channel(
    id = c.id,
    guildId = c.guildId,
    name = c.name,
    kind = channelKind(c.kind),
    topic = c.topic,
    position = c.position.toInt(),
    readOnly = c.readOnly,
    markdown = c.markdown,
    divider = when (c.divider) {
        FfiDividerStyle.TITLE -> DividerStyle.Title
        FfiDividerStyle.CENTERED -> DividerStyle.Centered
    },
    access = c.access?.let { ChannelAccess(it.roles, it.users, it.visible, it.minLevel?.toInt()) },
    unread = c.unread,
    mentions = c.mentions.toInt(),
    muted = c.muted,
    ownMute = c.ownMute,
)

fun ffiAccess(access: ChannelAccess) =
    FfiChannelAccess(access.roles, access.users, access.visible, access.minLevel?.coerceAtLeast(1)?.toUInt())

fun ffiPosition(p: ChannelPosition) = FfiChannelPosition(p.channelId, p.position.coerceAtLeast(0).toUInt())

fun presence(p: FfiPresence) = when (p) {
    FfiPresence.ONLINE -> Presence.Online
    FfiPresence.AWAY -> Presence.Away
    FfiPresence.DND -> Presence.Dnd
    FfiPresence.OFFLINE -> Presence.Offline
}

fun member(m: FfiMember) = Member(
    pubkey = m.pubkey,
    name = m.name,
    online = m.online,
    mobile = m.mobile,
    bot = m.bot,
    username = m.username,
    presence = presence(m.presence),
    roles = m.roles,
    xp = m.xp.toLong(),
    owner = m.owner,
    operator = m.operator,
    agent = m.agent?.let { AgentLabel(it.provider, it.model) },
    subtitle = m.subtitle,
    subtitleIsActivity = m.subtitleIsActivity,
    inCall = m.inCall,
    voiceMuted = m.voiceMuted,
    voiceDeafened = m.voiceDeafened,
    isSelf = m.isSelf,
    can = MemberAbilities(m.can.kick, m.can.ban, m.can.roles, m.can.disconnect, m.can.adjustXp),
    avatar = m.avatar,
)

fun role(r: FfiRole) = Role(r.id, r.name, r.color, r.position.toInt())

fun levelProgress(p: FfiLevelProgress) = LevelProgress(
    level = p.level.toInt(),
    rank = p.rank,
    rankColor = p.rankColor,
    xp = p.xp.toLong(),
    target = p.target?.toLong(),
    nextLevel = p.nextLevel?.toInt(),
    nextRank = p.nextRank,
    percent = p.percent.toInt(),
)

fun myAccount(a: FfiMyAccount) = MyAccount(a.pubkey, a.name, a.npub, levelProgress(a.progress), a.avatar)

fun profileCard(p: FfiProfileCard) = ProfileCard(
    pubkey = p.pubkey,
    name = p.name,
    presence = presence(p.presence),
    customStatus = p.customStatus,
    activity = p.activity?.let {
        ActivityInfo(
            kind = when (it.kind) {
                FfiActivityKind.PLAYING -> ActivityKind.Playing
                FfiActivityKind.LISTENING -> ActivityKind.Listening
                FfiActivityKind.WATCHING -> ActivityKind.Watching
                FfiActivityKind.COMPETING -> ActivityKind.Competing
            },
            name = it.name,
            details = it.details,
            state = it.state,
            startedMillis = it.startedMillis,
        )
    },
    bio = p.bio,
    roles = p.roles.map(::role),
    progress = p.progress?.let(::levelProgress),
    global = p.global?.let { GlobalXp(it.xp.toLong(), it.servers.toInt()) },
    isSelf = p.isSelf,
    isContact = p.isContact,
    avatar = p.avatar,
    banner = p.banner,
)

fun rail(r: FfiRailState) = RailState(
    dmUnread = r.dmUnread.toInt(),
    switchingTo = r.switchingTo,
    reach = r.reach.mapValues { (_, reach) ->
        when (reach) {
            FfiServerReach.CHECKING -> ServerReach.Checking
            FfiServerReach.UP -> ServerReach.Up
            FfiServerReach.DOWN -> ServerReach.Down
            FfiServerReach.LOCAL -> ServerReach.Local
        }
    },
    downReason = r.downReason,
)

fun switchPrompt(p: FfiSwitchPrompt) = SwitchPrompt(p.label, p.callChannel, p.hostingOthers?.toInt())

fun rulesPrompt(p: FfiRulesPrompt) = RulesPrompt(p.guildName, p.rules)
