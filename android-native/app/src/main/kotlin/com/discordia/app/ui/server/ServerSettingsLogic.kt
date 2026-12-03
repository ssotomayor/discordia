package com.discordia.app.ui.server

import com.discordia.app.model.ServerSettingsChanges
import com.discordia.app.model.ServerSettingsForm

/** The dialog's sections, in its order. */
enum class ServerSection { Identity, Storage, Guilds, Apps }

/** Guilds applies its default at once, so Save shows there only once something else moved. */
fun saveShown(section: ServerSection, dirty: Boolean): Boolean = section != ServerSection.Apps && (section != ServerSection.Guilds || dirty)

/** What Save does: a lower history ceiling deletes for good, so it asks first. */
sealed interface SaveStep {
    data class Confirm(val days: Int) : SaveStep

    data object Send : SaveStep
}

fun saveStep(changes: ServerSettingsChanges): SaveStep = changes.shortensHistory?.let { SaveStep.Confirm(it) } ?: SaveStep.Send

/**
 * `SettingsForm` is keyed by what the server holds: a save, or another operator's, starts the form
 * again from it. [before] null is a recreated sheet, whose form as typed is kept.
 */
fun adoptSaved(before: ServerSettingsForm?, next: ServerSettingsForm?, typed: ServerSettingsForm?): ServerSettingsForm? = when {
    next == null -> typed
    before == null -> typed ?: next
    next != before -> next
    else -> typed ?: next
}

/** [ServerSettingsForm] as saved state holds it. */
object ServerFormCodec {
    private const val FIELDS = 14

    fun encode(f: ServerSettingsForm): ArrayList<String> = arrayListOf(
        f.name, f.description, f.listedPublic.toString(), f.lat, f.lon, f.mediaMb, f.uploadKb, f.avatarKb,
        f.stickerKb, f.fileDays, f.messageDays, f.maxGuilds, f.maxTotalGuilds, f.operatorsOnly.toString(),
    )

    fun decode(p: List<String>): ServerSettingsForm? {
        if (p.size != FIELDS) return null
        return ServerSettingsForm(
            name = p[0],
            description = p[1],
            listedPublic = p[2].toBoolean(),
            lat = p[3],
            lon = p[4],
            mediaMb = p[5],
            uploadKb = p[6],
            avatarKb = p[7],
            stickerKb = p[8],
            fileDays = p[9],
            messageDays = p[10],
            maxGuilds = p[11],
            maxTotalGuilds = p[12],
            operatorsOnly = p[13].toBoolean(),
        )
    }
}
