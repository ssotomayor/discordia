package com.discordia.app.ui.guild

import com.discordia.app.model.FileLimits
import com.discordia.app.model.GuildTab
import com.discordia.app.model.TabInfo
import com.discordia.app.ui.tools.FileLimitValues
import com.discordia.app.ui.tools.FileLimitsForm
import com.discordia.app.ui.tools.fileLimitValues
import com.discordia.app.ui.tools.limitArguments

/** The Files page's upload limits and keep-for as typed: megabytes and days. */
data class FilesForm(val filesMb: String, val avatarsMb: String, val stickersMb: String, val days: String) {
    companion object {
        fun of(values: FileLimitValues) =
            FilesForm(mbText(values.filesKb), mbText(values.avatarsKb), mbText(values.stickersKb), values.days.toString())
    }
}

/** What is stored, without this server's ceilings. */
fun storedValues(limits: FileLimits) = FileLimitValues(limits.filesKb, limits.avatarsKb, limits.stickersKb, limits.days)

/** Kilobytes as megabytes, exactly: 2097 is "2.097" and 10000 is "10". The server's kilobyte is 1000 bytes. */
fun mbText(kb: Long): String {
    val rest = (kb % 1000).toString().padStart(3, '0').trimEnd('0')
    return if (rest.isEmpty()) (kb / 1000).toString() else "${kb / 1000}.$rest"
}

/** Megabytes as typed, in whole kilobytes; null when it is no number or is finer than a kilobyte. */
fun kbOfMb(text: String): Long? {
    val typed = text.trim().replace(',', '.')
    val whole = typed.substringBefore('.')
    val rest = typed.substringAfter('.', "").trimEnd('0')
    if (whole.isEmpty() && typed.substringAfter('.', "").isEmpty()) return null
    if (!whole.all { it in '0'..'9' } || !rest.all { it in '0'..'9' } || whole.length > 12 || rest.length > 3) return null
    return whole.ifEmpty { "0" }.toLong() * 1000 + rest.padEnd(3, '0').toLong()
}

/** What Save sends, through the kilobyte form's own reading; null when a field is not a number. */
fun filesFormValues(form: FilesForm): FileLimitValues? {
    val files = kbOfMb(form.filesMb) ?: return null
    val avatars = kbOfMb(form.avatarsMb) ?: return null
    val stickers = kbOfMb(form.stickersMb) ?: return null
    return fileLimitValues(FileLimitsForm(files.toString(), avatars.toString(), stickers.toString(), form.days))
}

/** `file_policy`'s check, made before anything is sent: each at least 1 and within this server's ceiling. */
fun withinCeilings(values: FileLimitValues, limits: FileLimits): Boolean =
    values.filesKb in 1..limits.maxFilesKb &&
        values.avatarsKb in 1..limits.maxAvatarsKb &&
        values.stickersKb in 1..limits.maxStickersKb &&
        values.days in 1..limits.maxDays

/** The refusal's four numbers, the sizes in megabytes, in its order. */
fun ceilingArguments(limits: FileLimits): Array<String> =
    limitArguments(limits).mapIndexed { at, value -> if (at < 3) mbText(value.toLong()) else value }.toTypedArray()

/** How many of the four fields no longer read as what is stored. */
fun countLimitChanges(stored: FileLimitValues, form: FilesForm): Int = listOf(
    kbOfMb(form.filesMb) != stored.filesKb,
    kbOfMb(form.avatarsMb) != stored.avatarsKb,
    kbOfMb(form.stickersMb) != stored.stickersKb,
    form.days.trim().toIntOrNull() != stored.days,
).count { it }

/** The form with what it was filled from, as saved state holds them. */
fun packLimits(stored: FileLimitValues, form: FilesForm): ArrayList<String> = arrayListOf(
    stored.filesKb.toString(), stored.avatarsKb.toString(), stored.stickersKb.toString(), stored.days.toString(),
    form.filesMb, form.avatarsMb, form.stickersMb, form.days,
)

fun unpackLimits(packed: List<String>?): Pair<FileLimitValues, FilesForm>? {
    val f = packed?.takeIf { it.size == 8 } ?: return null
    val stored = fileLimitValues(FileLimitsForm(f[0], f[1], f[2], f[3])) ?: return null
    return stored to FilesForm(f[4], f[5], f[6], f[7])
}

/** Files & retention sits after Access for whoever may manage the guild; the core lists every other page. */
fun withFilesPage(tabs: List<TabInfo>, files: TabInfo, manage: Boolean): List<TabInfo> {
    if (!manage) return tabs
    val after = tabs.indexOfFirst { it.tab == GuildTab.Access }
    return tabs.toMutableList().apply { add(after + 1, files) }
}

/** The index's marks: retention is drawn on Files though the core counts it under Moderation. */
fun unsavedPages(unsaved: List<GuildTab>, limitsDirty: Boolean): List<GuildTab> =
    (unsaved.map { if (it == GuildTab.Moderation) GuildTab.Files else it } + listOfNotNull(GuildTab.Files.takeIf { limitsDirty })).distinct()
