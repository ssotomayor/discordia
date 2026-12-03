package com.discordia.app.core

import com.discordia.app.model.AppsPolicy
import com.discordia.app.model.ConnectionStatus
import com.discordia.app.model.GuildChoice
import com.discordia.app.model.ServerAppRow
import com.discordia.app.model.ServerAppsTab
import com.discordia.app.model.ServerSettingPins
import com.discordia.app.model.ServerSettingsChanges
import com.discordia.app.model.ServerSettingsForm
import com.discordia.app.model.ServerSettingsSnapshot
import com.discordia.app.ui.workspace.pubkeyFromInput
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.SharingStarted
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.combine
import kotlinx.coroutines.flow.stateIn
import kotlinx.coroutines.flow.update
import kotlinx.coroutines.launch

/**
 * [FakeCore]'s Server Settings: what the operator's server holds, a location pinned by the host
 * form, a history ceiling whose drop must be confirmed, and the apps policy with its lists.
 */
internal class FakeServerSettings(
    private val scope: CoroutineScope,
    private val workspace: FakeWorkspace,
    private val apps: FakeApps,
    private val connection: StateFlow<ConnectionStatus>,
    private val operator: () -> Boolean,
) {
    private var saved = SAMPLE
    private var loaded = false
    private var appsLoaded = false
    private var policy = AppsPolicy.Open
    private val approved = mutableListOf<String>()
    private val banned = mutableListOf(FakeApps.CURATOR_KEY)
    private val revision = MutableStateFlow(0L)

    private fun bump() = revision.update { it + 1 }

    val snapshot: StateFlow<ServerSettingsSnapshot?> =
        combine(revision, connection, workspace.guilds, apps.changes) { _, _, _, _ -> snapshotOf() }
            .stateIn(scope, SharingStarted.Eagerly, snapshotOf())

    fun clear() {
        loaded = false
        appsLoaded = false
        bump()
    }

    fun open() {
        if (!shown()) return
        scope.launch {
            delay(FETCH)
            loaded = true
            bump()
            delay(FETCH)
            appsLoaded = true
            bump()
        }
    }

    private fun shown(): Boolean = operator() && connection.value == ConnectionStatus.Ready

    private fun snapshotOf(): ServerSettingsSnapshot? {
        if (!shown()) return null
        val guilds = workspace.guilds.value
        val current = workspace.serverDefault
        val default = guilds.firstOrNull { it.id == current }
        val unlisted = when {
            current == null -> null
            default == null -> "A guild you're not in"
            workspace.isPublic(default.id) -> null
            else -> "${default.name} (private: newcomers land nowhere)"
        }
        return ServerSettingsSnapshot(
            form = saved.takeIf { loaded },
            pinned = ServerSettingPins(location = true),
            pinHint = "Set in the form you host from; change it there next time you host.",
            publishes = true,
            mediaUsedMb = "412.3",
            mediaMinMb = 16,
            defaultGuild = current,
            defaultChoices = guilds.filter { workspace.isPublic(it.id) }.map { GuildChoice(it.id, it.name) },
            unlistedDefault = unlisted,
            privateDefault = default != null && !workspace.isPublic(default.id),
            apps = if (appsLoaded) {
                ServerAppsTab(policy, approved.toList(), banned.toList(), apps.everyInstall().map { (guild, key, name) -> ServerAppRow(guild, key, name) })
            } else {
                null
            },
        )
    }

    fun changes(form: ServerSettingsForm): Result<ServerSettingsChanges> {
        if (!shown()) return Result.failure(CoreError(FakeAgents.NOT_OPERATOR))
        if (!loaded) return Result.failure(CoreError(NOT_LOADED))
        val shortens = runCatching { days(form.messageDays) }.getOrNull()?.let { shortensHistory(days(saved.messageDays), it) }
        return Result.success(ServerSettingsChanges(dirty = form != saved, shortensHistory = shortens))
    }

    fun save(form: ServerSettingsForm, confirmed: Boolean): Result<Unit> {
        if (!shown()) return Result.failure(CoreError(FakeAgents.NOT_OPERATOR))
        if (!loaded) return Result.failure(CoreError(NOT_LOADED))
        val problem = parse(form)
        if (problem != null) return Result.failure(CoreError(problem))
        if (!confirmed && shortensHistory(days(saved.messageDays), days(form.messageDays)) != null) {
            return Result.failure(CoreError("That deletes older messages. Confirm to save."))
        }
        saved = form.copy(name = form.name.trim(), description = form.description.trim(), lat = form.lat.trim(), lon = form.lon.trim())
        bump()
        return Result.success(Unit)
    }

    fun setPolicy(next: AppsPolicy) {
        if (!shown()) return
        policy = next
        bump()
    }

    fun setApproved(key: String, on: Boolean): Result<Unit> {
        if (!shown()) return Result.failure(CoreError(FakeAgents.NOT_OPERATOR))
        val hex = pubkeyFromInput(key).getOrElse { return Result.failure(CoreError(it.message.orEmpty())) }
        approved.remove(hex)
        if (on) approved += hex
        bump()
        return Result.success(Unit)
    }

    fun setBanned(key: String, on: Boolean): Result<Unit> {
        if (!shown()) return Result.failure(CoreError(FakeAgents.NOT_OPERATOR))
        val hex = pubkeyFromInput(key).getOrElse { return Result.failure(CoreError(it.message.orEmpty())) }
        banned.remove(hex)
        if (on) {
            banned += hex
            apps.removeEverywhere(hex)
        }
        bump()
        return Result.success(Unit)
    }

    /** `Form::parse`'s refusals: only what is not a number, the server checking the rest. */
    private fun parse(form: ServerSettingsForm): String? {
        val numbers = listOf(
            form.mediaMb to "Media storage",
            form.uploadKb to "Chat files",
            form.avatarKb to "Avatars and banners",
            form.stickerKb to "Emojis and stickers",
            form.fileDays to "File expiry",
            form.maxGuilds to "Guilds per person",
        )
        if (form.lat.isBlank() != form.lon.isBlank() || listOf(form.lat, form.lon).any { it.isNotBlank() && it.trim().toDoubleOrNull() == null }) {
            return "A location is a latitude and a longitude, or both left blank."
        }
        numbers.firstOrNull { it.first.trim().toLongOrNull()?.takeIf { n -> n >= 0 } == null }?.let { return "${it.second} must be a whole number." }
        if (form.messageDays.isNotBlank() && form.messageDays.trim().toIntOrNull() == null) return "Message history must be a whole number."
        if (form.maxTotalGuilds.isNotBlank() && form.maxTotalGuilds.trim().toIntOrNull() == null) return "Guilds on this server must be a whole number."
        return null
    }

    companion object {
        const val FETCH = 500L
        const val NOT_LOADED = "The server has not sent its settings yet."

        val SAMPLE = ServerSettingsForm(
            name = "purple-fox-42",
            description = "Game nights and book talk",
            listedPublic = true,
            lat = "52.5",
            lon = "13.4",
            mediaMb = "2048",
            uploadKb = "10000",
            avatarKb = "2000",
            stickerKb = "2000",
            fileDays = "30",
            messageDays = "365",
            maxGuilds = "5",
            maxTotalGuilds = "",
            operatorsOnly = false,
        )

        private fun days(text: String): Int? = text.trim().takeIf { it.isNotEmpty() }?.toInt()

        /** `shortens_history`: a lower ceiling deletes history for good. */
        fun shortensHistory(before: Int?, after: Int?): Int? = when {
            after == null -> null
            before == null -> after
            after < before -> after
            else -> null
        }
    }
}
