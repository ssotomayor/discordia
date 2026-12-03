package com.discordia.app.ui.chat

import com.discordia.app.model.MessageJump

/**
 * The list index of [jump]'s row, after the [notes] that sit below the newest row; null while the
 * core still pages back or the row has not reached the window yet.
 */
fun jumpIndex(jump: MessageJump?, keys: List<String>, notes: Int): Int? {
    if (jump == null || jump.loading) return null
    val at = keys.indexOf(jump.messageId)
    return if (at < 0) null else at + notes
}

/** `JUMP_JS`' glow: the accent's soft fill fading out over 1.6 s. */
const val JUMP_FLASH_MILLIS = 1600
