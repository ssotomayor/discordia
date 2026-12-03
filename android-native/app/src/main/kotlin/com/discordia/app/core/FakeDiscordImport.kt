package com.discordia.app.core

import android.graphics.Bitmap
import android.graphics.Canvas
import android.graphics.Paint
import com.discordia.app.model.DiscordImport
import com.discordia.app.model.DiscordImportChannel
import com.discordia.app.model.DiscordImportEmoji
import com.discordia.app.model.DiscordImportPlan
import com.discordia.app.model.DiscordImportProgress
import com.discordia.app.model.DiscordImportRole
import com.discordia.app.model.DiscordImportStep
import com.discordia.app.model.DiscordServer
import java.io.ByteArrayOutputStream
import java.util.Base64
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.Job
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext

/**
 * [FakeCore]'s Discord import: a token Discord rejects when short, three servers, a plan with
 * pictures, and an import that walks its stages to a new guild, or that the server refuses.
 */
internal class FakeDiscordImport(
    private val scope: CoroutineScope,
    private val workspace: FakeWorkspace,
) {
    private var token = ""
    private val state = MutableStateFlow(DiscordImport())
    val snapshot: StateFlow<DiscordImport> = state.asStateFlow()
    private var job: Job? = null
    private var made = 0

    val locked: Boolean get() = state.value.locked

    fun open() {
        if (locked) return
        reset()
    }

    fun setToken(next: String) {
        token = next
        publish(state.value)
    }

    fun find() {
        if (!state.value.canFind) return
        val typed = token
        publish(state.value.copy(busy = true, error = null))
        job = scope.launch {
            delay(ASK)
            publish(
                when {
                    typed.trim().length < GOOD_TOKEN -> state.value.copy(busy = false, error = "Discord rejected that token")
                    typed.trim().startsWith("lonely") -> state.value.copy(busy = false, error = "that bot is not in any server yet — invite it first")
                    else -> state.value.copy(busy = false, step = DiscordImportStep.Servers, servers = SERVERS)
                },
            )
        }
    }

    fun choose(serverId: String): Result<Unit> {
        val server = state.value.servers.firstOrNull { it.id == serverId } ?: return Result.failure(CoreError("That server is not in the list."))
        publish(state.value.copy(step = DiscordImportStep.Reading, reading = server.name, error = null))
        job = scope.launch {
            val plan = withContext(Dispatchers.Default) { plan(server) }
            delay(READ)
            if (state.value.step == DiscordImportStep.Reading) publish(state.value.copy(step = DiscordImportStep.Preview, plan = plan, reading = null))
        }
        return Result.success(Unit)
    }

    fun back() {
        val now = state.value
        when (now.step) {
            DiscordImportStep.Servers -> publish(now.copy(step = DiscordImportStep.Token, servers = emptyList(), error = null))
            DiscordImportStep.Preview -> publish(now.copy(step = DiscordImportStep.Servers, plan = null, error = null))
            else -> Unit
        }
    }

    fun start() {
        val plan = state.value.plan?.takeIf { state.value.step == DiscordImportStep.Preview } ?: return
        publish(state.value.copy(step = DiscordImportStep.Starting, plan = null, error = null))
        job = scope.launch {
            delay(STEP * 2)
            val stages = listOf(
                "Creating the guild" to 1,
                "Channels" to plan.channels.size,
                "Roles" to plan.roles.size,
                "Emojis" to plan.emojis.size,
                "Pictures" to 2,
            )
            val total = stages.sumOf { it.second }
            var done = 0
            for ((stage, count) in stages) {
                repeat(count) {
                    done++
                    publish(state.value.copy(step = DiscordImportStep.Running, progress = DiscordImportProgress(stage, done, total, done * 100 / total)))
                    delay(STEP)
                }
            }
            if (plan.name == REFUSED) {
                publish(state.value.copy(step = DiscordImportStep.Failed, progress = null, failure = REFUSED_WHY))
                return@launch
            }
            val id = "g-imported-${++made}"
            workspace.addGuild(id, plan.name, owner = null, listed = false)
            val summary = "${plan.channels.size} of ${plan.channels.size} channels, ${plan.roles.size} of ${plan.roles.size} roles, " +
                "${plan.emojis.size} of ${plan.emojis.size} emojis"
            publish(state.value.copy(step = DiscordImportStep.Done, progress = null, guildId = id, summary = summary))
        }
    }

    fun close(): Boolean {
        if (locked) return false
        reset()
        return true
    }

    fun openGuild() = reset()

    fun clear() {
        job?.cancel()
        reset()
    }

    private fun reset() {
        token = ""
        publish(DiscordImport())
    }

    /** What the core derives every pull: the token only as whether one is typed. */
    private fun publish(next: DiscordImport) {
        val running = next.step == DiscordImportStep.Starting || next.step == DiscordImportStep.Running
        state.value = next.copy(tokenSet = token.isNotBlank(), canFind = token.isNotBlank() && !next.busy, locked = running)
    }

    private fun plan(server: DiscordServer): DiscordImportPlan = DiscordImportPlan(
        name = server.name,
        description = "Imported from Discord: ${server.name}.",
        icon = square(0xFF5865F2.toInt(), 128),
        banner = square(0xFFE0A050.toInt(), 96),
        channels = listOf(
            DiscordImportChannel("announcements", voice = false, topic = "News", slowmodeSecs = 0, readOnly = true),
            DiscordImportChannel("general", voice = false, topic = null, slowmodeSecs = 0, readOnly = false),
            DiscordImportChannel("memes", voice = false, topic = null, slowmodeSecs = 30, readOnly = false),
            DiscordImportChannel("Lounge", voice = true, topic = null, slowmodeSecs = 0, readOnly = false),
            DiscordImportChannel("Gaming", voice = true, topic = null, slowmodeSecs = 0, readOnly = false),
        ),
        roles = listOf(
            DiscordImportRole("Admin", "#e74c3c"),
            DiscordImportRole("Moderator", "#3498db"),
            DiscordImportRole("Regular", null),
        ),
        emojis = EMOJI_COLORS.mapIndexed { i, color -> DiscordImportEmoji("blob$i", square(color, 32)) },
        skipped = listOf("Messages and threads", "Stage and forum channels", "Per-channel permission overwrites"),
        writes = 1 + 5 + 3 + EMOJI_COLORS.size + 2,
    )

    /** A plain square as Discord's CDN would hand over a picture: PNG in a `data:` URL. */
    private fun square(color: Int, size: Int): String {
        val bitmap = Bitmap.createBitmap(size, size, Bitmap.Config.ARGB_8888)
        Canvas(bitmap).drawRect(0f, 0f, size.toFloat(), size.toFloat(), Paint().apply { this.color = color })
        val out = ByteArrayOutputStream()
        bitmap.compress(Bitmap.CompressFormat.PNG, 100, out)
        bitmap.recycle()
        return "data:image/png;base64," + Base64.getEncoder().encodeToString(out.toByteArray())
    }

    private companion object {
        const val ASK = 900L
        const val READ = 1_200L
        const val STEP = 250L

        /** Discord's bot tokens are about seventy characters. */
        const val GOOD_TOKEN = 50

        const val REFUSED = "Overflow Club"
        const val REFUSED_WHY = "the server did not create the guild; it may have refused (guild limit?) — see the toast"

        val SERVERS = listOf(DiscordServer("1093", "Game Night HQ"), DiscordServer("2210", "Reading Circle"), DiscordServer("3307", REFUSED))
        val EMOJI_COLORS = List(30) { i -> (0xFF000000.toInt()) or ((i * 8_388_607 / 30) and 0xFFFFFF) }
    }
}
