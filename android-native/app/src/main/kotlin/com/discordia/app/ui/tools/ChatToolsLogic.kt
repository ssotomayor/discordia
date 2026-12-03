package com.discordia.app.ui.tools

import com.discordia.app.model.FileLimits
import com.discordia.app.model.SearchQuery

/** `ChatTools`' header buttons and the panel each opens. */
enum class ToolPanel { Search, Pins, Files }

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

/** `FileLimits`' four fields as typed, in kilobytes and days. */
data class FileLimitsForm(val filesKb: String, val avatarsKb: String, val stickersKb: String, val days: String) {
    companion object {
        fun of(limits: FileLimits) = FileLimitsForm(
            limits.filesKb.toString(),
            limits.avatarsKb.toString(),
            limits.stickersKb.toString(),
            limits.days.toString(),
        )
    }
}

data class FileLimitValues(val filesKb: Long, val avatarsKb: Long, val stickersKb: Long, val days: Int)

/** Null when a field is not a whole number; the range is the core's to check. */
fun fileLimitValues(form: FileLimitsForm): FileLimitValues? {
    val files = form.filesKb.trim().toLongOrNull() ?: return null
    val avatars = form.avatarsKb.trim().toLongOrNull() ?: return null
    val stickers = form.stickersKb.trim().toLongOrNull() ?: return null
    val days = form.days.trim().toIntOrNull() ?: return null
    return FileLimitValues(files, avatars, stickers, days)
}

/** The refusal's four numbers, in its order. */
fun limitArguments(limits: FileLimits): Array<String> = arrayOf(
    limits.maxFilesKb.toString(),
    limits.maxAvatarsKb.toString(),
    limits.maxStickersKb.toString(),
    limits.maxDays.toString(),
)
