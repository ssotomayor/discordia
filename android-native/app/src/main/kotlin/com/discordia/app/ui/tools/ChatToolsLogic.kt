package com.discordia.app.ui.tools

import com.discordia.app.model.FilePolicy
import com.discordia.app.model.MessageRow
import com.discordia.app.model.MessageSearch
import com.discordia.app.model.ServerLimits
import java.time.LocalDate
import java.time.ZoneOffset

/** `ChatTools`' header buttons and the panel each opens. */
enum class ToolPanel { Search, Pins, Files }

/** The server's page: a full one means there may be older. */
const val SEARCH_PAGE = 100

/** The search form as typed; dates are the pickers' days, read as UTC. */
data class SearchForm(
    val text: String = "",
    val author: String? = null,
    val after: LocalDate? = null,
    val before: LocalDate? = null,
    val files: Boolean = false,
    val pins: Boolean = false,
)

/** `date_ms`: UTC midnight of the day, or of the next one for an inclusive end. */
fun dateMillis(date: LocalDate?, nextDay: Boolean): Long? =
    date?.let { (if (nextDay) it.plusDays(1) else it).atStartOfDay(ZoneOffset.UTC).toInstant().toEpochMilli() }

/**
 * `ChatTools`' `search`: the dates are checked even for the pins list, which then ignores them
 * and everything else but the pins.
 */
fun searchQuery(form: SearchForm, onlyPins: Boolean): Result<MessageSearch> {
    val after = dateMillis(form.after, nextDay = false)
    val before = dateMillis(form.before, nextDay = true)
    if (after != null && before != null && after >= before) {
        return Result.failure(IllegalArgumentException("The end date must follow the start date."))
    }
    return Result.success(
        MessageSearch(
            text = if (onlyPins) "" else form.text,
            author = form.author?.takeIf { !onlyPins && it.isNotEmpty() },
            afterMillis = if (onlyPins) null else after,
            beforeMillis = if (onlyPins) null else before,
            hasAttachment = !onlyPins && form.files,
            pinnedOnly = onlyPins || form.pins,
        ),
    )
}

/** The server's `search_messages`: text anywhere, any case; newest first, a page from [offset]. */
fun searchPage(rows: List<MessageRow>, search: MessageSearch, offset: Int): List<MessageRow> = rows
    .asSequence()
    .filter { search.text.isEmpty() || it.content.contains(search.text, ignoreCase = true) }
    .filter { search.author == null || it.authorPubkey == search.author }
    .filter { search.afterMillis == null || it.createdAtMillis >= search.afterMillis }
    .filter { search.beforeMillis == null || it.createdAtMillis < search.beforeMillis }
    .filter { !search.hasAttachment || it.image != null || it.attachment != null }
    .filter { !search.pinnedOnly || it.pinned }
    .sortedWith(compareByDescending<MessageRow> { it.createdAtMillis }.thenByDescending { it.id })
    .drop(offset)
    .take(SEARCH_PAGE)
    .toList()

fun hasNewer(offset: Int): Boolean = offset > 0

fun hasOlder(results: Int): Boolean = results == SEARCH_PAGE

fun newerOffset(offset: Int): Int = (offset - SEARCH_PAGE).coerceAtLeast(0)

/** `FileLimits`' four fields, in kilobytes and days. */
data class FileLimitsForm(val filesKb: String, val avatarsKb: String, val stickersKb: String, val days: String) {
    companion object {
        fun of(policy: FilePolicy) = FileLimitsForm(
            (policy.maxBytes / 1000).toString(),
            (policy.maxAvatarBytes / 1000).toString(),
            (policy.maxStickerBytes / 1000).toString(),
            policy.retentionDays.toString(),
        )
    }
}

/** `FileLimits`' submit: the policy to send, or null when any field is out of the server's range. */
fun filePolicyOf(form: FileLimitsForm, limits: ServerLimits): FilePolicy? {
    val files = form.filesKb.toLongOrNull()?.takeIf { it in 1..limits.maxUploadBytes / 1000 } ?: return null
    val avatars = form.avatarsKb.toLongOrNull()?.takeIf { it in 1..limits.maxAvatarBytes / 1000 } ?: return null
    val stickers = form.stickersKb.toLongOrNull()?.takeIf { it in 1..limits.maxStickerBytes / 1000 } ?: return null
    val days = form.days.toIntOrNull()?.takeIf { it in 1..limits.maxFileRetentionDays } ?: return null
    return FilePolicy(files * 1000, days, avatars * 1000, stickers * 1000)
}

/** The refusal's four numbers, in its order. */
fun limitArguments(limits: ServerLimits): Array<String> = arrayOf(
    (limits.maxUploadBytes / 1000).toString(),
    (limits.maxAvatarBytes / 1000).toString(),
    (limits.maxStickerBytes / 1000).toString(),
    limits.maxFileRetentionDays.toString(),
)
