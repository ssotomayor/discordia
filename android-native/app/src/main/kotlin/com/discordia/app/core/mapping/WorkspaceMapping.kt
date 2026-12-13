package com.discordia.app.core.mapping

import com.discordia.app.model.ActivityInfo
import com.discordia.app.model.ActivityKind
import com.discordia.app.model.AgentLabel
import com.discordia.app.model.Channel
import com.discordia.app.model.ChannelAccess
import com.discordia.app.model.ChannelKind
import com.discordia.app.model.ChannelPosition
import com.discordia.app.model.DividerStyle
import com.discordia.app.model.GlobalXp
import com.discordia.app.model.Guild
import com.discordia.app.model.GuildAbilities
import com.discordia.app.model.LevelProgress
import com.discordia.app.model.LevelTier
import com.discordia.app.model.Leveling
import com.discordia.app.model.Member
import com.discordia.app.model.MemberAbilities
import com.discordia.app.model.MemberSort
import com.discordia.app.model.MyAccount
import com.discordia.app.model.Presence
import com.discordia.app.model.ProfileCard
import com.discordia.app.model.RailState
import com.discordia.app.model.Role
import com.discordia.app.model.RulesPrompt
import com.discordia.app.model.ServerReach
import com.discordia.app.model.SwitchPrompt
import com.discordia.app.ffi.ActivityKind as FfiActivityKind
import com.discordia.app.ffi.Channel as FfiChannel
import com.discordia.app.ffi.ChannelAccess as FfiChannelAccess
import com.discordia.app.ffi.ChannelKind as FfiChannelKind
import com.discordia.app.ffi.ChannelPosition as FfiChannelPosition
import com.discordia.app.ffi.DividerStyle as FfiDividerStyle
import com.discordia.app.ffi.Guild as FfiGuild
import com.discordia.app.ffi.LevelProgress as FfiLevelProgress
import com.discordia.app.ffi.Member as FfiMember
import com.discordia.app.ffi.MemberSort as FfiMemberSort
import com.discordia.app.ffi.MyAccount as FfiMyAccount
import com.discordia.app.ffi.Presence as FfiPresence
import com.discordia.app.ffi.ProfileCard as FfiProfileCard
import com.discordia.app.ffi.RailState as FfiRailState
import com.discordia.app.ffi.Role as FfiRole
import com.discordia.app.ffi.RulesPrompt as FfiRulesPrompt
import com.discordia.app.ffi.ServerReach as FfiServerReach
import com.discordia.app.ffi.SwitchPrompt as FfiSwitchPrompt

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
