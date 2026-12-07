package com.discordia.app.ui.tools

import com.discordia.app.model.SearchQuery

/** `ChatTools`' header buttons and the panel each opens. */
enum class ToolPanel { Search, Pins }

/** The server's page: Newer and Older step by it. */
const val SEARCH_PAGE = 100

fun newerOffset(offset: Int): Int = (offset - SEARCH_PAGE).coerceAtLeast(0)

fun olderOffset(offset: Int): Int = offset + SEARCH_PAGE

/** The form as saved state holds it. */
fun packSearch(query: SearchQuery): ArrayList<String> = arrayListOf(
    query.text,
    query.author,
    query.after,
    query.before,
    query.hasAttachment.toString(),
    query.pinnedOnly.toString(),
)

fun unpackSearch(packed: List<String>?): SearchQuery {
    val f = packed?.takeIf { it.size == 6 } ?: return SearchQuery()
    return SearchQuery(f[0], f[1], f[2], f[3], f[4].toBoolean(), f[5].toBoolean())
}
