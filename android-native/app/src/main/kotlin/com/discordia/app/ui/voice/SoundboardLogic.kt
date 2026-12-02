package com.discordia.app.ui.voice

import com.discordia.app.i18n.StringKey
import com.discordia.app.model.SoundboardSound
import com.discordia.app.model.VoicePhase

/** Under the gateway's limit of ten sound notices per ten seconds. */
const val PLAY_COOLDOWN_MS = 1_000L

/** Every sound button stays disabled this long after a play. */
fun coolingDown(lastPlayMillis: Long?, nowMillis: Long): Boolean =
    lastPlayMillis != null && nowMillis - lastPlayMillis in 0L until PLAY_COOLDOWN_MS

/** `sound_groups`: favorites, then the rest, each narrowed by the search. */
fun soundGroups(sounds: List<SoundboardSound>, query: String): Pair<List<SoundboardSound>, List<SoundboardSound>> {
    val needle = query.trim().lowercase()
    return sounds.filter { needle in it.name.lowercase() }.partition { it.favorite }
}

/** Why nothing can be played right now, or null. */
fun soundsBlocked(phase: VoicePhase, deafened: Boolean): StringKey? = when {
    phase != VoicePhase.Connected -> StringKey("Waiting for voice to connect…")
    deafened -> StringKey("You're deafened")
    else -> null
}

/** The line in place of the grid: none, or why there is nothing to press. */
fun soundboardEmpty(total: Int, shown: Int, canManage: Boolean): StringKey? = when {
    total == 0 && canManage -> StringKey("No sounds yet — add them in guild settings, under Soundboard.")
    total == 0 -> StringKey("This guild has no sounds yet.")
    shown == 0 -> StringKey("No sounds match your search.")
    else -> null
}

/** A group's heading: the other sounds go unlabelled unless favorites sit above them. */
fun soundHeading(favorites: Boolean, hasFavorites: Boolean): StringKey? = when {
    favorites -> StringKey("Favorite sounds")
    hasFavorites -> StringKey("Other sounds")
    else -> null
}

/**
 * The panel's button: a tap opens the sounds and closes them, a long press does the same for the
 * volume, and either one switches an open popover to its own view.
 */
fun soundboardOpenAfter(open: Boolean, adjusting: Boolean, volumePress: Boolean): Boolean = !(open && adjusting == volumePress)
