package com.discordia.app.ui.tools

import com.discordia.app.i18n.StringKey
import com.discordia.app.model.CommandInput

/** The dialog's fields as the core takes them; the core checks them, not this. */
fun commandInputs(values: Map<String, String>, picked: Map<String, List<String>>): List<CommandInput> =
    (values.keys + picked.keys).map { id -> CommandInput(id, values[id].orEmpty(), picked[id].orEmpty()) }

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
