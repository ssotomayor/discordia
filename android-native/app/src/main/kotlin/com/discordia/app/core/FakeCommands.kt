package com.discordia.app.core

import com.discordia.app.model.BotCommandRow
import com.discordia.app.model.BotCommands
import com.discordia.app.model.ChannelKind
import com.discordia.app.model.CommandChoice
import com.discordia.app.model.CommandDialog
import com.discordia.app.model.CommandField
import com.discordia.app.model.CommandFieldKind
import com.discordia.app.model.CommandInput
import com.discordia.app.model.CommandNoteRow
import com.discordia.app.model.CommandPerson
import com.discordia.app.model.FieldShownWhen
import com.discordia.app.model.Selection
import com.discordia.app.model.unsafeToDisplay
import com.discordia.app.ui.tools.charCount
import com.discordia.app.ui.workspace.npubOf
import java.util.UUID
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.SharingStarted
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.combine
import kotlinx.coroutines.flow.map
import kotlinx.coroutines.flow.stateIn
import kotlinx.coroutines.flow.update
import kotlinx.coroutines.launch

/**
 * [FakeCore]'s bot commands: the dice bot's buttons on its card, the dialog's checks as
 * `bot_command_form` and `protocol::check_args` make them, and its private answers.
 */
internal class FakeCommands(
    private val scope: CoroutineScope,
    private val workspace: FakeWorkspace,
    private val selection: StateFlow<Selection>,
    private val onRan: () -> Unit,
) {
    private class Note(val invocationId: String, val botPubkey: String, val channelId: String, val content: String)

    private val notes = MutableStateFlow<List<Note>>(emptyList())

    fun clear() {
        notes.value = emptyList()
    }

    fun botCommands(guildId: String, botPubkey: String): StateFlow<BotCommands?> =
        combine(workspace.members, workspace.channels, selection) { _, _, _ -> commandsOf(guildId, botPubkey) }
            .stateIn(scope, SharingStarted.WhileSubscribed(), commandsOf(guildId, botPubkey))

    private fun commandsOf(guildId: String, botPubkey: String): BotCommands? {
        val bot = workspace.membersOf(guildId).firstOrNull { it.pubkey == botPubkey && it.bot } ?: return null
        val commands = COMMANDS[botPubkey]?.takeIf { it.isNotEmpty() } ?: return null
        val channel = textChannel(guildId)
        return BotCommands(botPubkey, bot.online, channel?.first, channel?.second, bot.online && channel != null, commands)
    }

    private fun textChannel(guildId: String): Pair<String, String>? {
        val selected = selection.value.channelId ?: return null
        return workspace.channels.value
            .firstOrNull { it.id == selected && it.guildId == guildId && it.kind == ChannelKind.Text }
            ?.let { it.id to it.name }
    }

    private fun online(guildId: String, botPubkey: String): Boolean =
        workspace.membersOf(guildId).any { it.pubkey == botPubkey && it.bot && it.online }

    fun dialog(guildId: String, botPubkey: String, commandId: String, inputs: List<CommandInput>): CommandDialog? {
        val command = COMMANDS[botPubkey]?.firstOrNull { it.id == commandId } ?: return null
        val online = online(guildId, botPubkey)
        val channel = textChannel(guildId)
        return CommandDialog(
            botName = workspace.nameOf(botPubkey),
            command = command,
            shown = shownFields(command, inputs.associate { it.id to it.value }).map { it.id },
            defaults = firstChoices(command).map { (id, value) -> CommandInput(id, value, emptyList()) },
            online = online,
            channelId = channel?.first,
            channelName = channel?.second,
            runnable = online && channel != null,
        )
    }

    fun people(guildId: String, query: String, picked: List<String>): List<CommandPerson> =
        workspace.membersOf(guildId).asSequence()
            .filter { !it.bot && it.pubkey !in picked }
            .map { CommandPerson(it.pubkey, it.name, npubOf(it.pubkey)) }
            .filter { matches(it, query) }
            .take(PICKER_ROWS)
            .toList()

    /** `invocation`: refused as the dialog would refuse it; the bot answers a moment later, privately. */
    fun invoke(guildId: String, channelId: String, botPubkey: String, commandId: String, inputs: List<CommandInput>): Result<Unit> {
        val command = COMMANDS[botPubkey]?.firstOrNull { it.id == commandId } ?: return fail("That command is no longer offered.")
        if (!online(guildId, botPubkey)) return fail("That bot is offline.")
        if (workspace.channels.value.none { it.id == channelId && it.guildId == guildId && it.kind == ChannelKind.Text }) {
            return fail("Open a text channel to use it.")
        }
        val args = buildArgs(command, inputs).getOrElse { return Result.failure(it) }
        onRan()
        scope.launch {
            delay(ANSWER)
            val text = when (commandId) {
                "roll" -> "🎲 You rolled ${(1..20).random()}."
                else -> "Teams for " + args.joinToString(", ") { describe(it.second) } + "."
            }
            val note = Note(UUID.randomUUID().toString(), botPubkey, channelId, text)
            notes.update { (it + note).takeLast(MAX_NOTES) }
        }
        return Result.success(Unit)
    }

    fun notes(channelId: String): StateFlow<List<CommandNoteRow>> =
        notes.map { list -> rowsIn(list, channelId) }.stateIn(scope, SharingStarted.WhileSubscribed(), rowsIn(notes.value, channelId))

    private fun rowsIn(list: List<Note>, channelId: String): List<CommandNoteRow> =
        list.filter { it.channelId == channelId }.map { CommandNoteRow(it.invocationId, it.botPubkey, workspace.nameOf(it.botPubkey), it.content) }

    fun dismiss(invocationId: String) = notes.update { list -> list.filterNot { it.invocationId == invocationId } }

    private fun describe(value: Arg): String = when (value) {
        is Arg.Text -> value.text
        is Arg.Integer -> value.value.toString()
        is Arg.Choice -> value.value
        is Arg.Members -> value.pubkeys.joinToString(" ") { workspace.nameOf(it) }
    }

    /** `protocol::ArgValue`, which only the core builds. */
    private sealed interface Arg {
        data class Text(val text: String) : Arg
        data class Integer(val value: Long) : Arg
        data class Choice(val value: String) : Arg
        data class Members(val pubkeys: List<String>) : Arg
    }

    private fun shown(field: CommandField, earlier: List<Pair<String, Arg>>): Boolean {
        val rule = field.`when` ?: return true
        return earlier.any { (id, arg) -> id == rule.option && (arg as? Arg.Choice)?.value?.let { it in rule.anyOf } == true }
    }

    private fun shownFields(command: BotCommandRow, values: Map<String, String>): List<CommandField> {
        val choices = ArrayList<Pair<String, Arg>>()
        val out = ArrayList<CommandField>()
        for (field in command.fields) {
            if (!shown(field, choices)) continue
            val value = values[field.id]
            if (field.kind is CommandFieldKind.Choice && !value.isNullOrEmpty()) choices.add(field.id to Arg.Choice(value))
            out.add(field)
        }
        return out
    }

    private fun firstChoices(command: BotCommandRow): List<Pair<String, String>> = command.fields
        .filter { it.required }
        .mapNotNull { field -> (field.kind as? CommandFieldKind.Choice)?.choices?.firstOrNull()?.let { field.id to it.value } }

    private fun argOf(field: CommandField, input: CommandInput?): Result<Arg?> {
        val raw = input?.value?.trim().orEmpty()
        val arg: Arg? = when (field.kind) {
            is CommandFieldKind.Text -> raw.takeIf { it.isNotEmpty() }?.let { Arg.Text(it) }
            is CommandFieldKind.Integer -> if (raw.isEmpty()) {
                null
            } else {
                Arg.Integer(raw.toLongOrNull() ?: return Result.failure(CoreError("${field.label} must be a whole number")))
            }
            is CommandFieldKind.Choice -> raw.takeIf { it.isNotEmpty() }?.let { Arg.Choice(it) }
            is CommandFieldKind.Members -> input?.members?.takeIf { it.isNotEmpty() }?.let { Arg.Members(it) }
        }
        return Result.success(arg)
    }

    /** `build_args`, then `check_args`: a field the current choices hide is left out even if filled in. */
    private fun buildArgs(command: BotCommandRow, inputs: List<CommandInput>): Result<List<Pair<String, Arg>>> {
        val out = ArrayList<Pair<String, Arg>>()
        for (field in command.fields) {
            if (!shown(field, out)) continue
            val arg = argOf(field, inputs.firstOrNull { it.id == field.id }).getOrElse { return Result.failure(it) }
            val checked = when {
                arg == null -> null
                arg is Arg.Text && field.kind is CommandFieldKind.Text -> sanitizeLine(arg.text, field.kind.maxLen).takeIf { it.isNotEmpty() }?.let { Arg.Text(it) }
                arg is Arg.Integer && field.kind is CommandFieldKind.Integer -> {
                    if (arg.value < field.kind.min || arg.value > field.kind.max) {
                        return Result.failure(CoreError("${field.label} must be between ${field.kind.min} and ${field.kind.max}"))
                    }
                    arg
                }
                arg is Arg.Choice && field.kind is CommandFieldKind.Choice -> {
                    if (field.kind.choices.none { it.value == arg.value }) return Result.failure(CoreError("${field.label} has no choice '${arg.value}'"))
                    arg
                }
                arg is Arg.Members && field.kind is CommandFieldKind.Members -> {
                    val unique = arg.pubkeys.distinct()
                    if (unique.size < field.kind.min || unique.size > field.kind.max) {
                        return Result.failure(CoreError("${field.label} takes ${field.kind.min} to ${field.kind.max} people"))
                    }
                    Arg.Members(unique)
                }
                else -> return Result.failure(CoreError("${field.label} got the wrong kind of value"))
            }
            when {
                checked != null -> out.add(field.id to checked)
                field.required -> return Result.failure(CoreError("${field.label} is required"))
            }
        }
        return Result.success(out)
    }

    private fun fail(message: String): Result<Unit> = Result.failure(CoreError(message))

    companion object {
        const val ANSWER = 600L
        const val MAX_NOTES = 20
        const val PICKER_ROWS = 50

        /** `person_matches`: a name anywhere in it, or the start of a key in either spelling. */
        fun matches(person: CommandPerson, needle: String): Boolean {
            val n = needle.trim().lowercase()
            return n.isEmpty() || n in person.name.lowercase() || person.pubkey.startsWith(n) || person.npub.startsWith(n)
        }

        /** Every field kind, and a field shown only for one choice. */
        val COMMANDS = mapOf(
            FakeChat.BOT_KEY to listOf(
                BotCommandRow("roll", "Roll", "Roll a d20.", emptyList()),
                BotCommandRow(
                    "teams",
                    "Teams",
                    "Split people into teams.",
                    listOf(
                        CommandField("game", "Game", "", true, CommandFieldKind.Choice(listOf(CommandChoice("catan", "Catan"), CommandChoice("smash", "Smash"))), null),
                        CommandField("players", "Players", "Who plays.", true, CommandFieldKind.Members(2, 6), null),
                        CommandField("rounds", "Rounds", "", false, CommandFieldKind.Integer(1, 9), FieldShownWhen("game", listOf("smash"))),
                        CommandField("note", "Note", "Shown with the teams.", false, CommandFieldKind.Text(80), null),
                    ),
                ),
            ),
        )
    }
}

/** `protocol::sanitize_line`. */
internal fun sanitizeLine(raw: String, maxChars: Int): String {
    val kept = StringBuilder(raw.length)
    raw.codePoints().forEach { if (!unsafeToDisplay(it)) kept.appendCodePoint(it) }
    val trimmed = kept.toString().trim()
    val end = if (charCount(trimmed) > maxChars) trimmed.offsetByCodePoints(0, maxChars) else trimmed.length
    return trimmed.substring(0, end).trim()
}
