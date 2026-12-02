package com.discordia.app.ui.tools

import com.discordia.app.i18n.StringKey
import com.discordia.app.model.ArgValue
import com.discordia.app.model.BotCommand
import com.discordia.app.model.Channel
import com.discordia.app.model.ChannelKind
import com.discordia.app.model.CommandArg
import com.discordia.app.model.CommandOption
import com.discordia.app.model.OptionKind
import com.discordia.app.model.Selection

/** Enough to find someone by typing; the rest are a narrower search away. */
const val PICKER_ROWS = 50

/** `protocol::option_shown`: whether [option] is asked, given the arguments before it. */
fun optionShown(option: CommandOption, earlier: List<CommandArg>): Boolean {
    val shownWhen = option.shownWhen ?: return true
    return earlier.any { arg ->
        arg.id == shownWhen.option && (arg.value as? ArgValue.Choice)?.value?.let { it in shownWhen.anyOf } == true
    }
}

/** `arg_of`: one field as the server takes it; null when left empty. */
fun argOf(option: CommandOption, values: Map<String, String>, picked: Map<String, List<String>>): Result<ArgValue?> {
    val raw = values[option.id]?.trim().orEmpty()
    val value: ArgValue? = when (option.kind) {
        is OptionKind.Text -> raw.takeIf { it.isNotEmpty() }?.let { ArgValue.Text(it) }
        is OptionKind.Integer -> if (raw.isEmpty()) {
            null
        } else {
            ArgValue.Integer(raw.toLongOrNull() ?: return Result.failure(IllegalArgumentException("${option.label} must be a whole number")))
        }
        is OptionKind.Choice -> raw.takeIf { it.isNotEmpty() }?.let { ArgValue.Choice(it) }
        is OptionKind.Members -> picked[option.id]?.takeIf { it.isNotEmpty() }?.let { ArgValue.Members(it) }
    }
    return Result.success(value)
}

/**
 * `build_args`: the form as the server accepts it, checked as the server checks it. A field the
 * current choices hide is left out even if it was filled in.
 */
fun buildArgs(command: BotCommand, values: Map<String, String>, picked: Map<String, List<String>>): Result<List<CommandArg>> {
    val args = ArrayList<CommandArg>()
    for (option in command.options) {
        if (!optionShown(option, args)) continue
        val value = argOf(option, values, picked).getOrElse { return Result.failure(it) } ?: continue
        args.add(CommandArg(option.id, value))
    }
    return checkArgs(command, args)
}

/** `shown_options`: the fields to draw, in order, for the choices made so far. */
fun shownOptions(command: BotCommand, values: Map<String, String>): List<CommandOption> {
    val choices = ArrayList<CommandArg>()
    val shown = ArrayList<CommandOption>()
    for (option in command.options) {
        if (!optionShown(option, choices)) continue
        val value = values[option.id]
        if (option.kind is OptionKind.Choice && !value.isNullOrEmpty()) choices.add(CommandArg(option.id, ArgValue.Choice(value)))
        shown.add(option)
    }
    return shown
}

/** `first_choices`: a required choice starts on its first value. */
fun firstChoices(command: BotCommand): Map<String, String> = command.options
    .filter { it.required }
    .mapNotNull { option -> (option.kind as? OptionKind.Choice)?.choices?.firstOrNull()?.let { option.id to it.value } }
    .toMap()

/** Someone a Members field may pick. */
data class Person(val pubkey: String, val name: String, val npub: String)

/** `person_matches`: a name anywhere in it, or the start of a key in either spelling. */
fun personMatches(person: Person, needle: String): Boolean {
    val n = needle.trim().lowercase()
    return n.isEmpty() || n in person.name.lowercase() || person.pubkey.startsWith(n) || person.npub.startsWith(n)
}

/** The picker's list: not yet picked, matching, at most [PICKER_ROWS]. */
fun pickerMatches(people: List<Person>, chosen: List<String>, needle: String): List<Person> =
    people.asSequence().filter { it.pubkey !in chosen && personMatches(it, needle) }.take(PICKER_ROWS).toList()

/** A pick: one replaces, several add up to [max]. */
fun pickMember(chosen: List<String>, pubkey: String, max: Int): List<String> = when {
    max == 1 -> listOf(pubkey)
    chosen.size < max -> chosen + pubkey
    else -> chosen
}

/** `selected_text_channel`: where a command runs, the open text channel of the selected guild. */
fun commandChannel(selection: Selection, channels: List<Channel>): Channel? =
    channels.firstOrNull { it.id == selection.channelId && it.guildId == selection.guildId && it.kind == ChannelKind.Text }

/** `where_it_runs`. */
fun whereItRuns(online: Boolean, channelName: String?): Pair<StringKey, String?> = when {
    !online -> StringKey("offline") to null
    channelName == null -> StringKey("open a text channel to use them") to null
    else -> StringKey("runs in #{0}") to channelName
}

/** `protocol::unsafe_to_display`. */
fun unsafeToDisplay(codePoint: Int): Boolean =
    Character.getType(codePoint) == Character.CONTROL.toInt() ||
        codePoint == 0x2028 || codePoint == 0x2029 ||
        codePoint in 0x202A..0x202E || codePoint in 0x2066..0x2069

/** `protocol::sanitize_line`. */
fun sanitizeLine(raw: String, maxChars: Int): String {
    val kept = StringBuilder(raw.length)
    raw.codePoints().forEach { if (!unsafeToDisplay(it)) kept.appendCodePoint(it) }
    val trimmed = kept.toString().trim()
    val end = if (charCount(trimmed) > maxChars) trimmed.offsetByCodePoints(0, maxChars) else trimmed.length
    return trimmed.substring(0, end).trim()
}

private fun isPubkeyHex(s: String): Boolean = s.length == 64 && s.all { it in '0'..'9' || it in 'a'..'f' || it in 'A'..'F' }

/** `protocol::check_args`: the arguments in option order, or why the server would refuse them. */
fun checkArgs(command: BotCommand, args: List<CommandArg>): Result<List<CommandArg>> {
    fun refuse(message: String): Result<List<CommandArg>> = Result.failure(IllegalArgumentException(message))
    args.forEachIndexed { i, a ->
        if (command.options.none { it.id == a.id }) return refuse("'${command.label}' has no option '${a.id}'")
        if (args.subList(0, i).any { it.id == a.id }) return refuse("option '${a.id}' was sent twice")
    }
    val out = ArrayList<CommandArg>(command.options.size)
    for (option in command.options) {
        val given = args.firstOrNull { it.id == option.id }?.value
        if (!optionShown(option, out)) {
            if (given != null) return refuse("${option.label} doesn't apply to that choice")
            continue
        }
        val kind = option.kind
        val value: ArgValue? = when {
            given == null -> null
            kind is OptionKind.Text && given is ArgValue.Text ->
                sanitizeLine(given.text, kind.maxLen).trim().takeIf { it.isNotEmpty() }?.let { ArgValue.Text(it) }
            kind is OptionKind.Integer && given is ArgValue.Integer -> {
                if (given.value < kind.min || given.value > kind.max) return refuse("${option.label} must be between ${kind.min} and ${kind.max}")
                given
            }
            kind is OptionKind.Choice && given is ArgValue.Choice -> {
                if (kind.choices.none { it.value == given.value }) return refuse("${option.label} has no choice '${given.value}'")
                given
            }
            kind is OptionKind.Members && given is ArgValue.Members -> {
                val unique = ArrayList<String>(given.pubkeys.size)
                for (key in given.pubkeys) {
                    if (!isPubkeyHex(key)) return refuse("${option.label} names something that is not a key")
                    if (key !in unique) unique.add(key)
                }
                if (unique.size < kind.min || unique.size > kind.max) return refuse("${option.label} takes ${kind.min} to ${kind.max} people")
                unique.takeIf { it.isNotEmpty() }?.let { ArgValue.Members(it) }
            }
            else -> return refuse("${option.label} got the wrong kind of value")
        }
        when {
            value != null -> out.add(CommandArg(option.id, value))
            option.required -> return refuse("${option.label} is required")
        }
    }
    return Result.success(out)
}
