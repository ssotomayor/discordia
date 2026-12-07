package com.discordia.app.ui.chat

import com.discordia.app.i18n.I18n
import com.discordia.app.model.MessageRow
import java.time.Instant
import java.time.LocalDate
import java.time.ZoneId
import java.time.format.DateTimeFormatter
import java.util.Locale
import kotlin.math.abs
import kotlin.math.roundToInt

/** `GROUP_WINDOW_SECS`. */
const val GROUP_WINDOW_MILLIS = 300_000L

/** How one row is drawn: under a day divider when it opens a day, without a header when grouped. */
data class RowPlace(val row: MessageRow, val grouped: Boolean, val day: LocalDate?)

/**
 * `MessagePage`'s loop: a day divider wherever the local date changes (the first row always),
 * and `groups_with` — a reply always heads its own group.
 */
fun placeRows(rows: List<MessageRow>, zone: ZoneId): List<RowPlace> {
    var previousDay: LocalDate? = null
    return rows.mapIndexed { i, row ->
        val day = dayOf(row.createdAtMillis, zone)
        val newDay = i == 0 || day != previousDay
        previousDay = day
        val grouped = !newDay && groupsWith(rows[i - 1], row)
        RowPlace(row, grouped, if (newDay) day else null)
    }
}

fun groupsWith(previous: MessageRow, current: MessageRow): Boolean =
    current.reply == null &&
        previous.authorPubkey == current.authorPubkey &&
        abs(current.createdAtMillis - previous.createdAtMillis) < GROUP_WINDOW_MILLIS

/** Local, not UTC: a divider that says "Today" against a clock nobody reads moves the evening. */
fun dayOf(millis: Long, zone: ZoneId): LocalDate = Instant.ofEpochMilli(millis).atZone(zone).toLocalDate()

private val CLOCK = DateTimeFormatter.ofPattern("HH:mm", Locale.ROOT)
private val ENGLISH_DAY = DateTimeFormatter.ofPattern("EEE, MMM d, yyyy", Locale.ENGLISH)
private val OTHER_DAY = DateTimeFormatter.ofPattern("dd/MM/yyyy", Locale.ROOT)
private val EDITED = DateTimeFormatter.ofPattern("yyyy-MM-dd HH:mm", Locale.ROOT)
private val FILE_EXPIRY = DateTimeFormatter.ofPattern("MMM dd, yyyy", Locale.ENGLISH)

/** `%H:%M` in local time, as every row shows it. */
fun clockTime(millis: Long, zone: ZoneId): String = CLOCK.format(Instant.ofEpochMilli(millis).atZone(zone))

/** `%Y-%m-%d %H:%M`, the edited marker's title. */
fun editedTime(millis: Long, zone: ZoneId): String = EDITED.format(Instant.ofEpochMilli(millis).atZone(zone))

/** `%b %d, %Y`, a file's expiry. */
fun fileExpiry(millis: Long, zone: ZoneId): String = FILE_EXPIRY.format(Instant.ofEpochMilli(millis).atZone(zone))

/** `day_label`: chrono's `%a, %b` are English whatever the language, so only English gets them. */
fun dayLabel(day: LocalDate, today: LocalDate, english: Boolean, i18n: I18n): String = when {
    day == today -> i18n.t("Today")
    day == today.minusDays(1) -> i18n.t("Yesterday")
    english -> ENGLISH_DAY.format(day)
    else -> OTHER_DAY.format(day)
}

/** `typing_label`. */
fun typingLabel(names: List<String>, i18n: I18n): String? = when (names.size) {
    0 -> null
    1 -> i18n.t("{0} is typing…", names[0])
    2 -> i18n.t("{0} and {1} are typing…", names[0], names[1])
    else -> i18n.t("several people are typing…")
}

/** `reactors`: you first, then up to twelve names in all, then how many more. */
fun reactorsLabel(mine: Boolean, others: List<String>, count: Int, i18n: I18n): String {
    val names = mutableListOf<String>()
    if (mine) names.add(i18n.t("You"))
    names.addAll(others.take((REACTORS_SHOWN - names.size).coerceAtLeast(0)))
    val rest = (count - names.size).coerceAtLeast(0)
    val list = names.joinToString(", ")
    return if (rest == 0) list else i18n.t("{0} and {1} others", list, rest.toString())
}

private const val REACTORS_SHOWN = 12

/** `image_attachment::frame`: at most 400×300, never upscaled; null without a stored size (280×240). */
fun imageFrame(width: Int?, height: Int?): Pair<Int, Float>? {
    if (width == null || height == null || width <= 0 || height <= 0) return null
    val scale = minOf(400f / width, 300f / height, 1f)
    return (width * scale).roundToInt().coerceAtLeast(1) to width.toFloat() / height
}

/** [ScaleDownDp]'s factor: a [density] per image pixel at most, less if the box is smaller. */
fun scaleDown(srcWidth: Float, srcHeight: Float, boxWidth: Float, boxHeight: Float, density: Float): Float {
    if (srcWidth <= 0f || srcHeight <= 0f) return 1f
    return minOf(boxWidth / srcWidth, boxHeight / srcHeight, density)
}

/** `FileAttachment`'s size line. */
fun fileSize(bytes: Long): String = when {
    bytes < 1_000 -> "$bytes B"
    bytes < 1_000_000 -> String.format(Locale.ROOT, "%.1f KB", bytes / 1_000.0)
    else -> String.format(Locale.ROOT, "%.1f MB", bytes / 1_000_000.0)
}

/** `FileAttachment`'s badge: a short alphanumeric extension, else FILE. */
fun fileType(name: String): String {
    val dot = name.lastIndexOf('.')
    if (dot <= 0) return "FILE"
    val extension = name.substring(dot + 1)
    if (extension.isEmpty() || extension.length > 5 || !extension.all { it.code < 128 && it.isLetterOrDigit() }) return "FILE"
    return extension.uppercase(Locale.ROOT)
}

sealed interface EditOutcome {
    data object Cancel : EditOutcome
    data object Keep : EditOutcome
    data class Save(val text: String) : EditOutcome
}

/** `save_edit`: unchanged closes the editor, and only a row with media may be emptied. */
fun editOutcome(draft: String, original: String, hasMedia: Boolean): EditOutcome {
    val text = draft.trim()
    return when {
        text == original.trim() -> EditOutcome.Cancel
        text.isEmpty() && !hasMedia -> EditOutcome.Keep
        else -> EditOutcome.Save(text)
    }
}

/** `notify_typing`: one `Typing` per two seconds while the draft changes. */
const val TYPING_EVERY_MILLIS = 2_000L

fun shouldSendTyping(lastSent: Long?, now: Long): Boolean = lastSent == null || now - lastSent >= TYPING_EVERY_MILLIS
