package com.discordia.app.ui.chat

/** What `message_jump` does next with the history held. */
sealed interface JumpStep {
    data object Show : JumpStep

    /** Not in reach: another conversation, a DM (its history is the relays', trap 7), or older than it could be. */
    data object GiveUp : JumpStep

    /** One more page before [beforeMillis], contiguous with what is held so no gap opens. */
    data class Fetch(val beforeMillis: Long) : JumpStep

    /** Nothing held yet to page back from. */
    data object Wait : JumpStep
}

/** `ChatView`'s jump effect; [heldIds] oldest first, [atMillis] the time the target is known to precede. */
fun jumpStep(selected: Boolean, isDm: Boolean, heldIds: List<String>, oldestMillis: Long?, target: String, atMillis: Long): JumpStep {
    val found = target in heldIds
    if (!selected || (!found && (isDm || (oldestMillis != null && oldestMillis < atMillis)))) return JumpStep.GiveUp
    if (found) return JumpStep.Show
    return oldestMillis?.let { JumpStep.Fetch(it) } ?: JumpStep.Wait
}

/** `JUMP_JS`' glow: the accent's soft fill fading out over 1.6 s. */
const val JUMP_FLASH_MILLIS = 1600
