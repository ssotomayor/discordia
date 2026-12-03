package com.discordia.app.model

import androidx.compose.runtime.Immutable

// The FFI's chat tool records, one to one; `UInt` is `Int`, `ULong` is `Long`. Words arrive in the client's English.

/** `SearchQuery`: dates `YYYY-MM-DD` (UTC) or empty, [author] a pubkey or empty. */
@Immutable
data class SearchQuery(
    val text: String = "",
    val author: String = "",
    val after: String = "",
    val before: String = "",
    val hasAttachment: Boolean = false,
    val pinnedOnly: Boolean = false,
)

/** A page of matches, newest first; Newer asks [offset] − 100, Older [offset] + 100. */
@Immutable
data class SearchResults(val rows: List<MessageRow>, val offset: Int, val hasNewer: Boolean, val hasOlder: Boolean)

/** A guild's file limits in KB and days, with this server's ceilings; [canEdit] is Manage Guild. */
@Immutable
data class FileLimits(
    val filesKb: Long,
    val avatarsKb: Long,
    val stickersKb: Long,
    val days: Int,
    val maxFilesKb: Long,
    val maxAvatarsKb: Long,
    val maxStickersKb: Long,
    val maxDays: Int,
    val canEdit: Boolean,
)

/** One answer: [percent] fills the bar; [voters] are names joined, empty on an anonymous poll. */
@Immutable
data class PollAnswer(val text: String, val count: Int, val percent: Int, val chosen: Boolean, val voters: String)

/**
 * `PollCard`'s reading of a poll row, whose question is the row's content. [locked]: no press
 * counts (ended, or a final vote cast); [status] is "Poll ended", "Ends in 3 h", …; [finalNote]
 * shows "Votes are final".
 */
@Immutable
data class Poll(
    val answers: List<PollAnswer>,
    val multiple: Boolean,
    val anonymous: Boolean,
    val changeable: Boolean,
    val total: Int,
    val open: Boolean,
    val locked: Boolean,
    val canEnd: Boolean,
    val status: String,
    val finalNote: Boolean,
    val closesAtMillis: Long?,
)

/** [index] is what `createPoll` takes; [seconds] null is "Until I end it". */
@Immutable
data class PollDuration(val index: Int, val label: String, val seconds: Int?, val default: Boolean)

@Immutable
data class PollRules(
    val questionChars: Int,
    val answerChars: Int,
    val minAnswers: Int,
    val maxAnswers: Int,
    val durations: List<PollDuration>,
)

/** `protocol::EventRepeat`. */
enum class EventRepeat { Never, Daily, Weekly, Monthly, Yearly }

/** An event as the list shows it: [whenText] is "Happening now · until 21:00", the next run, or "Ended". */
@Immutable
data class EventRow(
    val id: String,
    val name: String,
    val description: String,
    val whenText: String,
    val live: Boolean,
    /** Has a current or next run. */
    val upcoming: Boolean,
    val repeat: EventRepeat,
    val repeatLabel: String?,
    val hostChannelId: String?,
    val hostLabel: String?,
    /** A `media:` sentinel or a `data:` URL; `Core.media` resolves either. */
    val cover: String?,
    val allDay: Boolean,
    val createdBy: String,
)

/** A guild's events: [enabled] is the server keeping them, [canManage] Manage Events; the next first, ended last. */
@Immutable
data class EventList(
    val enabled: Boolean = false,
    val canManage: Boolean = false,
    val events: List<EventRow> = emptyList(),
    /** The button's count. */
    val upcoming: Int = 0,
    val live: Boolean = false,
)

/** The form in local time: dates `YYYY-MM-DD`; for an all-day event [endDate] is the last day it covers. */
@Immutable
data class EventForm(
    val name: String,
    val description: String,
    val allDay: Boolean,
    val startDate: String,
    val startHour: Int,
    val startMinute: Int,
    val endDate: String,
    val endHour: Int,
    val endMinute: Int,
    val repeat: EventRepeat,
    val hostChannelId: String?,
    /** A kept `media:` sentinel, or what `eventCover` made. */
    val cover: String?,
)

/** [label] is `# name` or `🔊 name`. */
@Immutable
data class EventHost(val channelId: String, val label: String)

@Immutable
data class RepeatChoice(val repeat: EventRepeat, val label: String)

@Immutable
data class EventFormChoices(
    val form: EventForm,
    val hosts: List<EventHost>,
    val repeats: List<RepeatChoice>,
    val coverLimitBytes: Long,
    val nameChars: Int,
    val descriptionChars: Int,
)

/** `SavedRow`: [image] is a `media:` sentinel or a `data:` URL, resolved on its own server. */
@Immutable
data class SavedMessage(
    val id: String,
    val authorPubkey: String,
    val authorName: String,
    val content: String,
    val createdAtMillis: Long,
    val image: String?,
    val attachmentName: String?,
)

/**
 * One conversation's saved messages: [key] is what `removeBookmark` takes, [label] `@name` or
 * `guild · #channel`, [jumpChannelId] set for a DM and for a channel on this server.
 */
@Immutable
data class SavedGroup(
    val key: String,
    val label: String,
    val count: Int,
    val jumpChannelId: String?,
    val origin: String?,
    val messages: List<SavedMessage>,
)

/** [error] is "Could not access your saved messages": `reloadBookmarks` retries. */
@Immutable
data class SavedMessages(
    val loaded: Boolean = false,
    val busy: Boolean = false,
    val error: Boolean = false,
    val groups: List<SavedGroup> = emptyList(),
)

@Immutable
data class CommandChoice(val value: String, val label: String)

@Immutable
data class FieldShownWhen(val option: String, val anyOf: List<String>)

sealed interface CommandFieldKind {
    data class Text(val maxLen: Int) : CommandFieldKind
    data class Integer(val min: Long, val max: Long) : CommandFieldKind
    data class Choice(val choices: List<CommandChoice>) : CommandFieldKind
    data class Members(val min: Int, val max: Int) : CommandFieldKind
}

@Immutable
data class CommandField(
    val id: String,
    val label: String,
    val description: String,
    val required: Boolean,
    val kind: CommandFieldKind,
    val shownWhen: FieldShownWhen?,
)

/** A command I may press; with no [fields] a press runs it at once, otherwise it opens the dialog. */
@Immutable
data class BotCommandRow(val id: String, val label: String, val description: String, val fields: List<CommandField>)

/** A bot's commands on its profile card: [usable] is online and a text channel open, [channelId] where a press runs. */
@Immutable
data class BotCommands(
    val botPubkey: String,
    val online: Boolean,
    val channelId: String?,
    val channelName: String?,
    val usable: Boolean,
    val commands: List<BotCommandRow>,
)

/** A field's value: the text typed or the choice's value, or for Members the picked keys. */
@Immutable
data class CommandInput(val id: String, val value: String = "", val members: List<String> = emptyList())

/** The dialog for the inputs given: [shown] the field ids to draw now, [defaults] where a new one starts. */
@Immutable
data class CommandDialog(
    val botName: String,
    val command: BotCommandRow,
    val shown: List<String>,
    val defaults: List<CommandInput>,
    val online: Boolean,
    val channelId: String?,
    val channelName: String?,
    val runnable: Boolean,
)

/** Someone a Members field may pick. */
@Immutable
data class CommandPerson(val pubkey: String, val name: String, val npub: String)

/** `CommandNoteRow`: a bot's private answer, held by this session only. */
@Immutable
data class CommandNote(val invocationId: String, val botPubkey: String, val botName: String, val content: String)

/**
 * A jump underway in a channel: while [loading] older pages are fetched; then bring in the page
 * starting at [pageFirstId], scroll to [messageId], glow it, and say `jumpDone`.
 */
@Immutable
data class MessageJump(val channelId: String, val messageId: String, val pageFirstId: String, val loading: Boolean)
