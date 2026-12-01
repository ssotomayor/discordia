package com.discordia.app.ui.workspace

import com.discordia.app.model.Selection

/** The pager's pages, in order; the ordinal is the page index. */
enum class MobileTab { Channels, Chat, Members }

/**
 * `mobile_workspace.rs` `opens_chat`: not on entry, where a preselected DM must leave the list
 * showing, and not for the channel a guild pick on the rail brought with it.
 */
fun opensChat(previous: Selection, current: Selection, railPick: String?): Boolean =
    previous.channelId != null &&
        previous.dmMode == current.dmMode &&
        current.channelId != null &&
        railPick != current.channelId

/** `mobile-pager.js` `PAGE_MS`: a tab press turns the page in a short linear slide, shorter when nearer. */
fun pageTurnMillis(from: Float, to: Int): Int = (PAGE_MS * minOf(1f, kotlin.math.abs(to - from))).toInt()

private const val PAGE_MS = 120
