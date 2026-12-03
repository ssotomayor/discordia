package com.discordia.app.core

import com.discordia.app.model.BotCommandRow
import com.discordia.app.model.BotCommands
import com.discordia.app.model.CommandChoice
import com.discordia.app.model.CommandDialog
import com.discordia.app.model.CommandField
import com.discordia.app.model.CommandFieldKind
import com.discordia.app.model.CommandInput
import com.discordia.app.model.CommandNoteRow
import com.discordia.app.model.CommandPerson
import com.discordia.app.model.EventForm
import com.discordia.app.model.EventFormChoices
import com.discordia.app.model.EventHost
import com.discordia.app.model.EventList
import com.discordia.app.model.EventRepeat
import com.discordia.app.model.EventRow
import com.discordia.app.model.FieldShownWhen
import com.discordia.app.model.FileLimits
import com.discordia.app.model.Member
import com.discordia.app.model.RepeatChoice
import java.io.File
import java.time.LocalDate
import java.util.Base64
import java.util.UUID
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext

/** [FakeCore]'s guild tools: file limits, events, and the dice bot's commands and private answers. */
internal class FakeTools(
    private val scope: CoroutineScope,
    private val me: () -> String?,
    private val operator: () -> Boolean,
    private val members: () -> List<Member>,
    private val hosts: (String) -> List<EventHost>,
    private val openTextChannel: () -> Pair<String, String>?,
) {
    private val limits = HashMap<String, MutableStateFlow<FileLimits?>>()
    private val events = HashMap<String, MutableList<EventRow>>()
    private val forms = HashMap<String, EventForm>()
    private val eventFlows = HashMap<String, MutableStateFlow<EventList>>()
    private val commandFlows = HashMap<String, MutableStateFlow<BotCommands?>>()
    private val notes = MutableStateFlow<List<Pair<String, CommandNoteRow>>>(emptyList())
    private val noteFlows = HashMap<String, MutableStateFlow<List<CommandNoteRow>>>()

    fun clear() {
        events.clear()
        forms.clear()
        notes.value = emptyList()
        publish()
    }

    /** Members came or went, someone's presence changed, or another channel opened. */
    fun publish() {
        for ((guild, flow) in limits) flow.value = limitsOf(guild)
        for ((guild, flow) in eventFlows) flow.value = eventListOf(guild)
        for ((key, flow) in commandFlows) {
            val (guild, bot) = key.split('|')
            flow.value = commandsOf(guild, bot)
        }
        for ((channel, flow) in noteFlows) flow.value = notes.value.filter { it.first == channel }.map { it.second }
    }

    fun fileLimits(guildId: String): StateFlow<FileLimits?> = limits.getOrPut(guildId) { MutableStateFlow(limitsOf(guildId)) }.asStateFlow()

    private val chosen = HashMap<String, FileLimits>()

    private fun limitsOf(guildId: String): FileLimits =
        (chosen[guildId] ?: FileLimits(10_000, 2_097, 2_097, 7, 10_000, 10_000, 10_000, 365, false)).copy(canEdit = operator())

    fun setFileLimits(guildId: String, filesKb: Long, avatarsKb: Long, stickersKb: Long, days: Int): Result<Unit> {
        val held = limitsOf(guildId)
        if (filesKb !in 1..held.maxFilesKb || avatarsKb !in 1..held.maxAvatarsKb || stickersKb !in 1..held.maxStickersKb || days !in 1..held.maxDays) {
            return Result.failure(
                CoreError("This server allows at most ${held.maxFilesKb} KB per file, ${held.maxAvatarsKb} KB per avatar, ${held.maxStickersKb} KB per sticker and ${held.maxDays} days."),
            )
        }
        chosen[guildId] = held.copy(filesKb = filesKb, avatarsKb = avatarsKb, stickersKb = stickersKb, days = days)
        publish()
        return Result.success(Unit)
    }

    fun guildEvents(guildId: String): StateFlow<EventList> = eventFlows.getOrPut(guildId) { MutableStateFlow(eventListOf(guildId)) }.asStateFlow()

    private fun eventListOf(guildId: String): EventList {
        val rows = events.getOrPut(guildId) { sampleEvents(guildId) }.toList()
        return EventList(true, operator(), rows, rows.count { it.upcoming }, rows.any { it.live })
    }

    fun eventForm(guildId: String, eventId: String?): Result<EventFormChoices> {
        val form = if (eventId == null) {
            val today = LocalDate.now()
            EventForm("", "", false, today.toString(), 20, 0, today.toString(), 21, 0, EventRepeat.Never, null, null)
        } else {
            forms[eventId] ?: return Result.failure(CoreError("That event is gone."))
        }
        val repeats = EventRepeat.entries.map { RepeatChoice(it, REPEAT_LABELS.getValue(it)) }
        return Result.success(EventFormChoices(form, hosts(guildId), repeats, COVER_BYTES, NAME_CHARS, DESCRIPTION_CHARS))
    }

    /** As `EventDraft::validated` refuses; the list words when it runs, as the core does. */
    fun saveEvent(guildId: String, eventId: String?, form: EventForm): Result<Unit> {
        val name = form.name.trim()
        if (name.isEmpty() || name.length > NAME_CHARS) return Result.failure(CoreError("an event name is 1..=$NAME_CHARS characters"))
        val start = runCatching { LocalDate.parse(form.startDate) }.getOrNull()
        val end = runCatching { LocalDate.parse(form.endDate) }.getOrNull()
        if (start == null || end == null || end < start ||
            (!form.allDay && end == start && form.endHour * 60 + form.endMinute <= form.startHour * 60 + form.startMinute)
        ) {
            return Result.failure(CoreError("an event ends after it starts and lasts at most 168 hours"))
        }
        val list = events.getOrPut(guildId) { sampleEvents(guildId) }
        val id = eventId ?: "event-${UUID.randomUUID()}"
        val time = "%02d:%02d".format(form.startHour, form.startMinute)
        val row = EventRow(
            id = id,
            name = name,
            description = form.description.trim(),
            whenText = if (form.allDay) "All day · ${form.startDate}" else "${form.startDate} · $time",
            live = false,
            upcoming = true,
            repeat = form.repeat,
            repeatLabel = REPEAT_LABELS[form.repeat]?.takeIf { form.repeat != EventRepeat.Never },
            hostChannelId = form.hostChannelId,
            hostLabel = hosts(guildId).firstOrNull { it.channelId == form.hostChannelId }?.label,
            cover = form.cover,
            allDay = form.allDay,
            createdBy = list.firstOrNull { it.id == eventId }?.createdBy ?: me().orEmpty(),
        )
        forms[id] = form.copy(name = name)
        val at = list.indexOfFirst { it.id == eventId }
        if (at >= 0) list[at] = row else list.add(0, row)
        publish()
        return Result.success(Unit)
    }

    fun deleteEvent(guildId: String, eventId: String) {
        events[guildId]?.removeAll { it.id == eventId }
        publish()
    }

    /** `read_file_with_limit` at the cover's limit, as a `data:` URL the form keeps. */
    suspend fun eventCover(path: String): Result<String> = withContext(Dispatchers.IO) {
        val file = File(path)
        val bytes = file.length()
        if (bytes == 0L || bytes > COVER_BYTES) return@withContext Result.failure(CoreError("Image too large (max $COVER_BYTES bytes)."))
        val mime = when (file.extension.lowercase()) {
            "jpg", "jpeg" -> "image/jpeg"
            "gif" -> "image/gif"
            "webp" -> "image/webp"
            else -> "image/png"
        }
        Result.success("data:$mime;base64," + Base64.getEncoder().encodeToString(file.readBytes()))
    }

    fun botCommands(guildId: String, botPubkey: String): StateFlow<BotCommands?> =
        commandFlows.getOrPut("$guildId|$botPubkey") { MutableStateFlow(commandsOf(guildId, botPubkey)) }.asStateFlow()

    private fun commandsOf(guildId: String, botPubkey: String): BotCommands? {
        val bot = members().firstOrNull { it.pubkey == botPubkey && it.bot && it.pubkey == FakeChat.BOT_KEY }?.takeIf { guildId.isNotEmpty() } ?: return null
        val channel = openTextChannel()
        return BotCommands(bot.pubkey, bot.online, channel?.first, channel?.second, bot.online && channel != null, DICE_COMMANDS)
    }

    /** `bot_command_form`: the fields the choices so far show, where a new one starts, and whether Run is on. */
    fun commandDialog(guildId: String, botPubkey: String, commandId: String, inputs: List<CommandInput>): CommandDialog? {
        val set = commandsOf(guildId, botPubkey) ?: return null
        val command = set.commands.firstOrNull { it.id == commandId } ?: return null
        val defaults = command.fields.mapNotNull { field ->
            val kind = field.kind as? CommandFieldKind.Choice ?: return@mapNotNull null
            kind.choices.firstOrNull()?.takeIf { field.required }?.let { CommandInput(field.id, it.value) }
        }
        val shown = shownFields(command, inputs)
        val runnable = set.usable && shown.all { field ->
            val input = inputs.firstOrNull { it.id == field.id }
            !field.required || (input != null && (input.value.isNotBlank() || input.members.isNotEmpty()))
        }
        val name = members().firstOrNull { it.pubkey == botPubkey }?.name ?: "dice"
        return CommandDialog(name, command, shown.map { it.id }, defaults, set.online, set.channelId, set.channelName, runnable)
    }

    private fun shownFields(command: BotCommandRow, inputs: List<CommandInput>): List<CommandField> = command.fields.filter { field ->
        val gate = field.shownWhen ?: return@filter true
        inputs.any { it.id == gate.option && it.value in gate.anyOf }
    }

    /** The selected guild's members: this fake holds no other guild's. */
    fun commandPeople(query: String, picked: List<String>): List<CommandPerson> {
        val needle = query.trim().lowercase()
        return members().asSequence()
            .filter { it.pubkey !in picked }
            .filter { needle.isEmpty() || needle in it.name.lowercase() || it.pubkey.startsWith(needle) }
            .take(PICKER_ROWS)
            .map { CommandPerson(it.pubkey, it.name, "npub1" + it.pubkey.take(12)) }
            .toList()
    }

    /** Checked as the dialog checks it; the dice bot answers privately a moment later, as `CommandResponse` does. */
    fun invoke(guildId: String, channelId: String, botPubkey: String, commandId: String, inputs: List<CommandInput>): Result<Unit> {
        val command = commandsOf(guildId, botPubkey)?.commands?.firstOrNull { it.id == commandId }
            ?: return Result.failure(CoreError("That command is no longer offered."))
        for (field in shownFields(command, inputs)) {
            val input = inputs.firstOrNull { it.id == field.id }
            val kind = field.kind
            if (kind is CommandFieldKind.Integer && !input?.value.isNullOrBlank()) {
                val value = input?.value?.trim()?.toLongOrNull() ?: return Result.failure(CoreError("${field.label} must be a whole number"))
                if (value !in kind.min..kind.max) return Result.failure(CoreError("${field.label} must be between ${kind.min} and ${kind.max}"))
            }
            if (kind is CommandFieldKind.Members && (input?.members?.size ?: 0) !in kind.min..kind.max && (field.required || input?.members?.isNotEmpty() == true)) {
                return Result.failure(CoreError("${field.label} takes ${kind.min} to ${kind.max} people"))
            }
            if (field.required && input == null) return Result.failure(CoreError("${field.label} is required"))
        }
        val bot = members().firstOrNull { it.pubkey == botPubkey } ?: return Result.success(Unit)
        scope.launch {
            delay(ANSWER)
            val text = when (commandId) {
                "roll" -> "🎲 You rolled ${(1..20).random()}."
                else -> "Teams for " + inputs.joinToString(", ") { input ->
                    input.value.ifEmpty { input.members.joinToString(" ") { key -> members().firstOrNull { it.pubkey == key }?.name ?: key.take(8) } }
                } + "."
            }
            notes.value = (notes.value + (channelId to CommandNoteRow("note-${UUID.randomUUID()}", bot.pubkey, bot.name, text))).takeLast(MAX_NOTES)
            publish()
        }
        return Result.success(Unit)
    }

    fun commandNotes(channelId: String): StateFlow<List<CommandNoteRow>> =
        noteFlows.getOrPut(channelId) { MutableStateFlow(notes.value.filter { it.first == channelId }.map { it.second }) }.asStateFlow()

    fun dismissNote(invocationId: String) {
        notes.value = notes.value.filterNot { it.second.invocationId == invocationId }
        publish()
    }

    /** One live now, one about to start, a weekly one, an all-day one and one that ended. */
    private fun sampleEvents(guildId: String): MutableList<EventRow> {
        val voice = hosts(guildId).firstOrNull { it.label.startsWith("🔊") }
        fun event(id: String, name: String, whenText: String, live: Boolean = false, upcoming: Boolean = true, repeat: EventRepeat = EventRepeat.Never, allDay: Boolean = false, description: String = "") =
            EventRow(
                id = "$guildId-$id",
                name = name,
                description = description,
                whenText = whenText,
                live = live,
                upcoming = upcoming,
                repeat = repeat,
                repeatLabel = REPEAT_LABELS[repeat]?.takeIf { repeat != EventRepeat.Never },
                hostChannelId = voice?.channelId,
                hostLabel = voice?.label,
                cover = null,
                allDay = allDay,
                createdBy = FakeChat.BOT_KEY,
            )
        return mutableListOf(
            event("catan", "Catan night", "Happening now · until 22:30", live = true, description = "Bring snacks. Base game and Seafarers."),
            event("soon", "Speedrun warm-up", "Today · 20:00"),
            event("weekly", "Weekly planning", "Monday · 18:00", repeat = EventRepeat.Weekly),
            event("jam", "Game jam", "All day · 12 – 14 December", allDay = true),
            event("past", "Launch party", "Ended", upcoming = false),
        )
    }

    private companion object {
        const val ANSWER = 600L
        const val MAX_NOTES = 20
        const val PICKER_ROWS = 50
        const val COVER_BYTES = 2_097_152L
        const val NAME_CHARS = 100
        const val DESCRIPTION_CHARS = 1000

        val REPEAT_LABELS = mapOf(
            EventRepeat.Never to "Does not repeat",
            EventRepeat.Daily to "Every day",
            EventRepeat.Weekly to "Every week",
            EventRepeat.Monthly to "Every month",
            EventRepeat.Yearly to "Every year",
        )

        /** Every field kind, and a field shown only for one choice. */
        val DICE_COMMANDS = listOf(
            BotCommandRow("roll", "Roll", "Roll a d20.", emptyList()),
            BotCommandRow(
                "teams",
                "Teams",
                "Split people into teams.",
                listOf(
                    CommandField(
                        "game",
                        "Game",
                        "",
                        required = true,
                        kind = CommandFieldKind.Choice(listOf(CommandChoice("catan", "Catan"), CommandChoice("smash", "Smash"))),
                        shownWhen = null,
                    ),
                    CommandField("players", "Players", "Who plays.", required = true, kind = CommandFieldKind.Members(2, 6), shownWhen = null),
                    CommandField(
                        "rounds",
                        "Rounds",
                        "",
                        required = false,
                        kind = CommandFieldKind.Integer(1, 9),
                        shownWhen = FieldShownWhen("game", listOf("smash")),
                    ),
                    CommandField("note", "Note", "Shown with the teams.", required = false, kind = CommandFieldKind.Text(80), shownWhen = null),
                ),
            ),
        )
    }
}
