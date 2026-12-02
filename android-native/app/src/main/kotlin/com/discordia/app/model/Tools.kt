package com.discordia.app.model

import androidx.compose.runtime.Immutable

/**
 * `protocol::Poll` as one person sees it. [voters] are names per option, resolved now (trap 8),
 * and empty for an anonymous poll; [mine] are option indexes.
 */
@Immutable
data class Poll(
    val options: List<String>,
    val anonymous: Boolean,
    val multiple: Boolean,
    val changeable: Boolean,
    val closesAtMillis: Long?,
    val closedAtMillis: Long?,
    val counts: List<Int>,
    val voters: List<List<String>>,
    val mine: List<Int>,
    /** The author, or `ManageMessages` here: `PollCard`'s `can_end` before it checks the poll is open. */
    val canEnd: Boolean,
) {
    fun isOpen(nowMillis: Long): Boolean = closedAtMillis == null && (closesAtMillis == null || nowMillis < closesAtMillis)

    val total: Int get() = counts.sum()
}

/** `protocol::MessageSearch`; the dates are UTC milliseconds, [beforeMillis] exclusive. */
@Immutable
data class MessageSearch(
    val text: String = "",
    val author: String? = null,
    val afterMillis: Long? = null,
    val beforeMillis: Long? = null,
    val hasAttachment: Boolean = false,
    val pinnedOnly: Boolean = false,
)

/** `protocol::FilePolicy`, the guild's. */
@Immutable
data class FilePolicy(
    val maxBytes: Long = 10_000_000L,
    val retentionDays: Int = 7,
    val maxAvatarBytes: Long = 2L * 1024 * 1024,
    val maxStickerBytes: Long = 2L * 1024 * 1024,
)

/** `protocol::ServerLimits`: the ceilings a guild's [FilePolicy] may reach. */
@Immutable
data class ServerLimits(
    val maxUploadBytes: Long = 10_000_000L,
    val maxAvatarBytes: Long = 10_000_000L,
    val maxStickerBytes: Long = 10_000_000L,
    val maxFileRetentionDays: Int = 365,
)

/** `protocol::EventRepeat`. */
enum class EventRepeat { Never, Daily, Weekly, Monthly, Yearly }

/** `protocol::GuildEvent`: [startsAtMillis] is the first run; a repeating one moves on from it. */
@Immutable
data class GuildEvent(
    val id: String,
    val guildId: String,
    val name: String,
    val description: String,
    val startsAtMillis: Long,
    val endsAtMillis: Long,
    /** A text or voice channel; only one I can see reaches me with it (trap 30). */
    val channelId: String?,
    val repeat: EventRepeat,
    val cover: String?,
    val createdBy: String,
    val allDay: Boolean,
)

/** `protocol::EventDraft`. [cover] is the `media:` sentinel it has, or a picture [com.discordia.app.core.Core.prepareEventCover] wrote. */
@Immutable
data class EventDraft(
    val name: String,
    val description: String,
    val startsAtMillis: Long,
    val endsAtMillis: Long,
    val channelId: String?,
    val repeat: EventRepeat,
    val cover: String?,
    val allDay: Boolean,
)

/** The selected guild's events. [available] is `server_events`; [canManage] is `ManageEvents`. */
@Immutable
data class GuildEvents(
    val guildId: String? = null,
    val events: List<GuildEvent> = emptyList(),
    val canManage: Boolean = false,
    val available: Boolean = false,
)

/**
 * `bookmarks::SavedMessage`. [conversation] is the store's key for its `Conversation`, [label]
 * how the dialog names it ("@name" or "guild · #channel") and [origin] the server's address.
 */
@Immutable
data class SavedMessage(
    val conversation: String,
    val label: String,
    val origin: String?,
    val id: String,
    val authorName: String,
    val content: String,
    val createdAtMillis: Long,
    /** A `media:` sentinel; null with [hasImage] is "Image unavailable". */
    val image: String?,
    val hasImage: Boolean,
    val attachmentName: String?,
)

/** `bookmarks::State`: newest saved first. */
@Immutable
data class Bookmarks(
    val messages: List<SavedMessage> = emptyList(),
    val loaded: Boolean = false,
    val busy: Boolean = false,
    val error: Boolean = false,
)

/** `protocol::Choice`. */
@Immutable
data class CommandChoice(val value: String, val label: String)

/** `protocol::ShownWhen`. */
@Immutable
data class ShownWhen(val option: String, val anyOf: List<String>)

/** `protocol::OptionKind`. */
sealed interface OptionKind {
    data class Text(val maxLen: Int) : OptionKind
    data class Integer(val min: Long, val max: Long) : OptionKind
    data class Choice(val choices: List<CommandChoice>) : OptionKind
    data class Members(val min: Int, val max: Int) : OptionKind
}

/** `protocol::CommandOption`. */
@Immutable
data class CommandOption(
    val id: String,
    val label: String,
    val description: String,
    val required: Boolean,
    val kind: OptionKind,
    val shownWhen: ShownWhen? = null,
)

/** `protocol::BotCommand`, offered only where its permission holds (trap 5). */
@Immutable
data class BotCommand(val id: String, val label: String, val description: String, val options: List<CommandOption>)

/** `protocol::ArgValue`. */
sealed interface ArgValue {
    data class Text(val text: String) : ArgValue
    data class Integer(val value: Long) : ArgValue
    data class Choice(val value: String) : ArgValue
    data class Members(val pubkeys: List<String>) : ArgValue
}

/** `protocol::CommandArg`. */
@Immutable
data class CommandArg(val id: String, val value: ArgValue)

/** `protocol::BotCommandSet` for a bot of the selected guild, with its name and whether it is online. */
@Immutable
data class BotCommandSet(val botPubkey: String, val botName: String, val online: Boolean, val commands: List<BotCommand>)

/** `state::CommandNote`: a bot's private answer, held by this session only. */
@Immutable
data class CommandNote(val invocationId: String, val botName: String, val channelId: String, val content: String)
