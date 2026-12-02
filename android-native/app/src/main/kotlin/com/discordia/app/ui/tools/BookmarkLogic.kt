package com.discordia.app.ui.tools

import com.discordia.app.model.SavedMessage

/** One conversation in the dialog's list, in the order its newest bookmark was saved. */
data class BookmarkGroup(val conversation: String, val label: String, val origin: String?, val count: Int)

fun bookmarkGroups(messages: List<SavedMessage>): List<BookmarkGroup> {
    val groups = LinkedHashMap<String, BookmarkGroup>()
    for (message in messages) {
        val held = groups[message.conversation]
        groups[message.conversation] = held?.copy(count = held.count + 1) ?: BookmarkGroup(message.conversation, message.label, message.origin, 1)
    }
    return groups.values.toList()
}

/** The picked conversation while it still has bookmarks, else the first. */
fun activeGroup(groups: List<BookmarkGroup>, selected: String?): String? =
    selected?.takeIf { key -> groups.any { it.conversation == key } } ?: groups.firstOrNull()?.conversation
