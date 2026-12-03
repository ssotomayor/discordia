package com.discordia.app.ui.chat

/**
 * Where a conversation was left (`SCROLL_JS` `keep`): the bottom-most visible row and how far
 * it was scrolled past, in the newest-first list. None kept means its bottom.
 */
data class ScrollAnchor(val key: String, val offset: Int)

sealed interface Opening {
    data object Bottom : Opening

    /** The unread divider's row, drawn a quarter of the way down the view. */
    data class Unread(val index: Int) : Opening
    data class Kept(val index: Int, val offset: Int) : Opening
}

/** `SCROLL_JS` `place`: the first unread, else where it was left, else the bottom. */
fun opening(newestFirstKeys: List<String>, firstUnreadId: String?, kept: ScrollAnchor?): Opening {
    val unread = firstUnreadId?.let(newestFirstKeys::indexOf) ?: -1
    if (unread >= 0) return Opening.Unread(unread)
    val left = kept?.let { newestFirstKeys.indexOf(it.key) } ?: -1
    if (left >= 0 && kept != null) return Opening.Kept(left, kept.offset)
    return Opening.Bottom
}

/**
 * `SCROLL_JS` `onScroll`: content changing under a reader never takes them off the bottom;
 * only their own scroll does, and reaching the bottom again follows.
 */
fun stillFollowing(wasFollowing: Boolean, atBottom: Boolean, personScrolling: Boolean): Boolean =
    atBottom || (wasFollowing && !personScrolling)

/**
 * How far to pull the unread row up from the bottom edge (newest-first, reversed): its top a
 * quarter of the way down, as `node.scrollTop = position(divider) - clientHeight / 4` puts it.
 */
fun unreadLift(viewport: Int, rowHeight: Int): Int = (viewport * 3 / 4 - rowHeight).coerceAtLeast(0)
