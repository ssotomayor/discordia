package com.discordia.app.ui.workspace

import com.discordia.app.i18n.StringKey
import com.discordia.app.model.Channel
import com.discordia.app.model.ChannelKind
import com.discordia.app.model.ChannelPosition
import com.discordia.app.model.VoiceOccupant
import com.discordia.app.model.VoiceSignal

/** `ChannelsColumn`: one guild's channels in draw order, dividers among them by position. */
fun orderedChannels(channels: List<Channel>, guildId: String?): List<Channel> =
    if (guildId == null) {
        emptyList()
    } else {
        channels.filter { it.guildId == guildId }.sortedWith(compareBy<Channel> { it.position }.thenBy { it.name })
    }

/**
 * `reorder_positions`: [guild] is every channel in draw order. Only the slots between the two
 * rows are reused when they are distinct; otherwise the whole guild is numbered afresh.
 */
fun reorderPositions(guild: List<Channel>, moved: String, target: String): List<ChannelPosition> {
    if (moved == target) return emptyList()
    val from = guild.indexOfFirst { it.id == moved }
    val to = guild.indexOfFirst { it.id == target }
    if (from < 0 || to < 0) return emptyList()
    val order = guild.toMutableList()
    order.add(to, order.removeAt(from))
    val lo = minOf(from, to)
    val hi = maxOf(from, to)
    val slots = guild.subList(lo, hi + 1).map { it.position }.sorted()
    val window = guild.subList((lo - 1).coerceAtLeast(0), minOf(hi + 2, guild.size)).map { it.position }.sorted()
    if (window.zipWithNext().all { (a, b) -> a != b }) {
        return order.subList(lo, hi + 1).zip(slots)
            .filter { (channel, slot) -> channel.position != slot }
            .map { (channel, slot) -> ChannelPosition(channel.id, slot) }
    }
    return order.mapIndexedNotNull { i, channel -> if (channel.position != i) ChannelPosition(channel.id, i) else null }
}

/** The channel menu's Move up / Move down: the row's neighbours in draw order. */
fun neighbours(order: List<Channel>, channelId: String): Pair<String?, String?> {
    val at = order.indexOfFirst { it.id == channelId }
    if (at < 0) return null to null
    return order.getOrNull(at - 1)?.id to order.getOrNull(at + 1)?.id
}

/** What a row shows beside its name: a count wins over the plain dot. */
sealed interface Badge {
    data object None : Badge
    data object Dot : Badge
    data class Count(val text: String) : Badge
}

/** A text channel: the dot only while nothing mentions me, the red count once something does. */
fun channelBadge(unread: Boolean, mentions: Int): Badge = when {
    mentions > 0 -> Badge.Count(mentions.toString())
    unread -> Badge.Dot
    else -> Badge.None
}

/** A guild tile: `MentionBadge` over the unread dot. */
fun guildBadge(unread: Boolean, mentions: Int): Badge = channelBadge(unread, mentions)

/** A DM row and the DM home: a count or nothing. */
fun countBadge(count: Int): Badge = if (count > 0) Badge.Count(count.toString()) else Badge.None

enum class ChannelMenuItem { InviteToVoice, Mute, WhoCanSee, Edit, MoveUp, MoveDown, ReadOnly, Markdown, Delete }

/** Whether a long press opens the menu at all: a divider only for managers, a voice row also to invite. */
fun opensChannelMenu(kind: ChannelKind, canManage: Boolean, canInviteToVoice: Boolean): Boolean = when {
    kind.isDivider -> canManage
    kind == ChannelKind.Voice -> canManage || canInviteToVoice
    else -> true
}

/** `ChannelMenuPopover`'s items in its order, each under its condition. */
fun channelMenuItems(
    kind: ChannelKind,
    canManage: Boolean,
    canInviteToVoice: Boolean,
    hasAbove: Boolean,
    hasBelow: Boolean,
): List<ChannelMenuItem> = buildList {
    if (canInviteToVoice) add(ChannelMenuItem.InviteToVoice)
    if (kind == ChannelKind.Text) add(ChannelMenuItem.Mute)
    if (canManage && kind.canBeHidden) add(ChannelMenuItem.WhoCanSee)
    if (canManage) {
        add(ChannelMenuItem.Edit)
        if (hasAbove) add(ChannelMenuItem.MoveUp)
        if (hasBelow) add(ChannelMenuItem.MoveDown)
        if (kind == ChannelKind.Text) {
            add(ChannelMenuItem.ReadOnly)
            add(ChannelMenuItem.Markdown)
        }
        add(ChannelMenuItem.Delete)
    }
}

/** `voice_invite::can_invite_to`: only from inside the call, and only as a person in the guild. */
fun canInviteToVoice(channel: Channel, myVoiceChannel: String?, selfIsMember: Boolean): Boolean =
    channel.kind == ChannelKind.Voice && myVoiceChannel == channel.id && selfIsMember

/** `sanitize::TOPIC`: the form stops where the server would cut. */
const val TOPIC_MAX_CHARS = 120
const val CHANNEL_NAME_MAX = 64

/** What a voice occupant's screen button says, and whether it can be pressed. */
fun screenButton(occupant: VoiceOccupant, inThisCall: Boolean): Pair<StringKey, Boolean> {
    val canWatch = occupant.sharing && inThisCall && !occupant.isSelf
    val label = when {
        !canWatch -> StringKey("Sharing their screen")
        occupant.watchingScreen -> StringKey("Stop watching their screen")
        else -> StringKey("Watch their screen")
    }
    return label to canWatch
}

/** The camera button's words: yours, not watchable from outside the call, or a toggle. */
fun cameraButton(occupant: VoiceOccupant, inThisCall: Boolean): Pair<StringKey, Boolean> {
    val canWatch = occupant.camera && inThisCall && !occupant.isSelf
    val label = when {
        occupant.isSelf -> StringKey("Your camera")
        !canWatch -> StringKey("Their camera is on — join the channel to watch")
        occupant.watchingCamera -> StringKey("Hide their camera")
        else -> StringKey("Watch their camera")
    }
    return label to canWatch
}

/** `occupant_diagnostics_tooltip`'s first line, which is what the signal bars mean. */
fun signalLabel(signal: VoiceSignal, isSelf: Boolean): StringKey = when (signal) {
    VoiceSignal.Excellent -> StringKey("Connection: Excellent")
    VoiceSignal.Good -> StringKey("Connection: Good")
    VoiceSignal.Poor ->
        if (isSelf) StringKey("Connection: Reduced (your audio)") else StringKey("Connection: Reduced")
    VoiceSignal.Lost -> StringKey("Connection: Disrupted")
    VoiceSignal.Unknown -> StringKey("Connection: Unavailable")
}

/** `UserPanel`'s npub under the name: ten characters, an ellipsis, the last four. */
fun shortNpub(npub: String): String =
    if (npub.length > 18) "${npub.take(10)}…${npub.takeLast(4)}" else npub

/** `identity::truncate_pubkey`. */
fun truncatePubkey(pubkey: String): String =
    if (pubkey.length <= 12) pubkey else "${pubkey.take(8)}…${pubkey.takeLast(4)}"
