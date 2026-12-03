package com.discordia.app.core

import com.discordia.app.model.CroppedImage
import com.discordia.app.model.EventDraft
import com.discordia.app.model.EventRepeat
import com.discordia.app.model.FilePolicy
import com.discordia.app.model.GuildEvent
import com.discordia.app.model.GuildEvents
import com.discordia.app.model.ServerLimits
import java.io.File
import java.util.UUID
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.withContext

/** [FakeCore]'s guild tools: file limits and events. */
internal class FakeTools(
    private val me: () -> String?,
    private val operator: () -> Boolean,
    private val media: FakeMedia,
) {
    private val policies = HashMap<String, FilePolicy>()
    private val policyFlow = MutableStateFlow(FilePolicy())
    val filePolicy: StateFlow<FilePolicy> = policyFlow.asStateFlow()
    val serverLimits: StateFlow<ServerLimits> = MutableStateFlow(ServerLimits()).asStateFlow()

    private val events = HashMap<String, MutableList<GuildEvent>>()
    private val eventFlow = MutableStateFlow(GuildEvents())
    val guildEvents: StateFlow<GuildEvents> = eventFlow.asStateFlow()

    private var guildId: String? = null

    fun select(guildId: String?) {
        this.guildId = guildId
        publish()
    }

    fun clear() {
        guildId = null
        events.clear()
        publish()
    }

    /** Members came or went, or someone's presence changed. */
    fun publish() {
        val guild = guildId
        policyFlow.value = guild?.let { policies[it] } ?: FilePolicy()
        eventFlow.value = if (guild == null) {
            GuildEvents()
        } else {
            GuildEvents(guild, events.getOrPut(guild) { sampleEvents(guild) }.toList(), canManage = operator(), available = true)
        }
    }

    fun setPolicy(guildId: String, policy: FilePolicy) {
        policies[guildId] = policy
        publish()
    }

    /** A cover from the form is a picture [prepareCover] wrote; it becomes a sentinel as the server stores it. */
    fun save(guildId: String, eventId: String?, draft: EventDraft) {
        val list = events.getOrPut(guildId) { sampleEvents(guildId) }
        val cover = draft.cover?.let { cover ->
            if (cover.startsWith("media:")) cover else runCatching { media.store(File(cover).readBytes(), "png") }.getOrNull()
        }
        val event = GuildEvent(
            id = eventId ?: "event-${UUID.randomUUID()}",
            guildId = guildId,
            name = draft.name,
            description = draft.description,
            startsAtMillis = draft.startsAtMillis,
            endsAtMillis = draft.endsAtMillis,
            channelId = draft.channelId,
            repeat = draft.repeat,
            cover = cover,
            createdBy = list.firstOrNull { it.id == eventId }?.createdBy ?: me().orEmpty(),
            allDay = draft.allDay,
        )
        val at = list.indexOfFirst { it.id == eventId }
        if (at >= 0) list[at] = event else list.add(event)
        publish()
    }

    fun delete(guildId: String, eventId: String) {
        events[guildId]?.removeAll { it.id == eventId }
        publish()
    }

    /** The avatar limit, as `read_file_with_limit` holds a cover to it; this fake does not shrink one. */
    suspend fun prepareCover(guildId: String, path: String): Result<CroppedImage> {
        val bytes = withContext(Dispatchers.IO) { File(path).length() }
        val limit = (policies[guildId] ?: FilePolicy()).maxAvatarBytes
        if (bytes == 0L || bytes > limit) return Result.failure(CoreError("Image too large (max $limit bytes)."))
        return Result.success(CroppedImage(path, bytes))
    }

    /** One live now, one starting in a minute (to watch it go live), a weekly one, and an all-day one. */
    private fun sampleEvents(guildId: String): MutableList<GuildEvent> {
        val now = System.currentTimeMillis()
        fun event(id: String, name: String, start: Long, length: Long, repeat: EventRepeat = EventRepeat.Never, allDay: Boolean = false, host: String? = "$guildId/voice", description: String = "") =
            GuildEvent("$guildId-$id", guildId, name, description, start, start + length, host, repeat, null, FakeChat.BOT_KEY, allDay)
        return mutableListOf(
            event("catan", "Catan night", now - 30 * MINUTE, 3 * HOUR, description = "Bring snacks. Base game and Seafarers."),
            event("soon", "Speedrun warm-up", now + MINUTE, HOUR),
            event("weekly", "Weekly planning", now - 8 * DAY + 2 * HOUR, HOUR, EventRepeat.Weekly, host = "$guildId/planning"),
            event("jam", "Game jam", now + 3 * DAY, 2 * DAY, allDay = true, host = null),
            event("past", "Launch party", now - 10 * DAY, 2 * HOUR),
        )
    }

    private companion object {
        const val MINUTE = 60_000L
        const val HOUR = 3_600_000L
        const val DAY = 86_400_000L
    }
}
