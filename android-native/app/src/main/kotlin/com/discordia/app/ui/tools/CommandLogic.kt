package com.discordia.app.ui.tools

import com.discordia.app.i18n.StringKey
import com.discordia.app.model.CommandInput

/** A pick: one replaces, several add up to [max]. */
fun pickMember(chosen: List<String>, pubkey: String, max: Int): List<String> = when {
    max == 1 -> listOf(pubkey)
    chosen.size < max -> chosen + pubkey
    else -> chosen
}

/** `where_it_runs`. */
fun whereItRuns(online: Boolean, channelName: String?): Pair<StringKey, String?> = when {
    !online -> StringKey("offline") to null
    channelName == null -> StringKey("open a text channel to use them") to null
    else -> StringKey("runs in #{0}") to channelName
}

/** The field's input so far, empty when it has none. */
fun inputOf(inputs: List<CommandInput>, fieldId: String): CommandInput =
    inputs.firstOrNull { it.id == fieldId } ?: CommandInput(fieldId)

/** [next] in its field's place, or added after the rest. */
fun withInput(inputs: List<CommandInput>, next: CommandInput): List<CommandInput> =
    if (inputs.any { it.id == next.id }) inputs.map { if (it.id == next.id) next else it } else inputs + next

/** Saved state holds each input as its id, value and picked keys. */
fun packInputs(inputs: List<CommandInput>): ArrayList<String> =
    inputs.flatMapTo(ArrayList()) { listOf(it.id, it.value, it.members.joinToString(MEMBER_SEPARATOR)) }

fun unpackInputs(packed: List<String>?): List<CommandInput> = packed.orEmpty()
    .chunked(3)
    .filter { it.size == 3 }
    .map { (id, value, members) -> CommandInput(id, value, members.split(MEMBER_SEPARATOR).filter { it.isNotEmpty() }) }

/** Not a hex key's character. */
private const val MEMBER_SEPARATOR = ","
