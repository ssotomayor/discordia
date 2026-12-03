package com.discordia.app.core

import com.discordia.app.model.AgentDisclosure
import com.discordia.app.model.AgentEditor
import com.discordia.app.model.AgentForm
import com.discordia.app.model.AgentLight
import com.discordia.app.model.AgentPlace
import com.discordia.app.model.AgentPreset
import com.discordia.app.model.AgentRow
import com.discordia.app.model.AgentRun
import com.discordia.app.model.AgentsPanel
import com.discordia.app.model.AppConsent
import com.discordia.app.model.GuildAgent
import com.discordia.app.model.GuildAgents
import com.discordia.app.model.GuildChoice
import com.discordia.app.model.Intent
import com.discordia.app.model.Permission
import com.discordia.app.model.PresetChoice
import com.discordia.app.model.ServerAgentEditor
import com.discordia.app.model.ServerAgentRow
import com.discordia.app.ui.workspace.pubkeyFromInput
import java.net.URI
import kotlin.random.Random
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
 * [FakeCore]'s agents: two of mine (one answering DMs with a server retrying, one paused), the
 * operator's server agents, a model list, a Try it that answers, and the consent to add one here.
 */
internal class FakeAgents(
    private val scope: CoroutineScope,
    private val workspace: FakeWorkspace,
    private val apps: FakeApps,
    private val operator: () -> Boolean,
    private val here: () -> AgentPlace?,
    private val myName: () -> String?,
    private val openDm: (String) -> Unit,
) {
    private class Mine(val pubkey: String, var form: AgentForm, var keySealed: Boolean, var enabled: Boolean, val places: MutableList<AgentPlace>)

    private class OnServer(
        val pubkey: String,
        var form: AgentForm,
        var guilds: List<String>,
        var offered: Boolean,
        var guildDailyTokens: Long,
        var keyHint: String,
        var online: Boolean,
        var status: String,
    )

    private val mine = mutableListOf(
        Mine(SAGE_KEY, SAGE, keySealed = true, enabled = true, places = mutableListOf(AgentPlace.Dial(FAR_URL, "chat.example.org"))),
        Mine(ARCHIVIST_KEY, ARCHIVIST, keySealed = false, enabled = false, places = mutableListOf()),
    )
    private val onServer = mutableListOf(
        OnServer(
            FakeWorkspace.AGENT_KEY,
            ARCHIVIST.copy(name = "scribe", prompt = "Summarise what was said when asked.", model = "llama3.1"),
            listOf("g-night"), offered = true, guildDailyTokens = 50_000, keyHint = "", online = true, status = "Online",
        ),
    )
    private var serverLoaded = false
    private val connecting = HashSet<Pair<String, AgentPlace>>()
    private var held: Triple<String, String, FakeApps.Manifest>? = null
    private val revision = MutableStateFlow(0L)

    private fun bump() = revision.update { it + 1 }

    val panel: StateFlow<AgentsPanel> =
        combine(revision, workspace.guilds) { _, _ -> panelOf() }.stateIn(scope, SharingStarted.Eagerly, panelOf())

    fun open() {
        if (!operator() || serverLoaded) return
        scope.launch {
            delay(FETCH)
            serverLoaded = true
            bump()
        }
    }

    fun clearSession() {
        serverLoaded = false
        held = null
        bump()
    }

    private fun panelOf(): AgentsPanel {
        val op = operator() && workspace.guilds.value.isNotEmpty()
        return AgentsPanel(
            mine = mine.map { agent ->
                val runs = runsOf(agent)
                AgentRow(agent.pubkey, agent.form.name, agent.form.preset, agent.form.model, bestOf(runs.map { it.light }), agent.enabled, agent.form.answerDms, runs)
            },
            operator = op,
            server = if (op && serverLoaded) onServer.map { ServerAgentRow(it.pubkey, it.form.name, it.form.model, it.online, if (it.online) "Online" else it.status) } else emptyList(),
            presets = PRESETS,
            serverPresets = PRESETS,
        )
    }

    private fun runsOf(agent: Mine): List<AgentRun> {
        val places = (if (agent.form.answerDms) listOf(AgentPlace.Dms) else emptyList()) + agent.places
        return places.map { place ->
            val label = when (place) {
                AgentPlace.Dms -> "Direct messages"
                AgentPlace.SelfHost -> "This computer's server"
                is AgentPlace.Dial -> place.label
            }
            when {
                !agent.enabled -> AgentRun(place, label, AgentLight.Off, "Not running")
                (agent.pubkey to place) in connecting -> AgentRun(place, label, AgentLight.Busy, "Connecting…")
                place is AgentPlace.Dial && place.url == FAR_URL -> AgentRun(place, label, AgentLight.Busy, "Retrying in 30s: connection refused")
                else -> AgentRun(place, label, AgentLight.On, "Online")
            }
        }
    }

    fun editor(pubkey: String?): Result<AgentEditor> {
        if (pubkey == null) {
            return Result.success(AgentEditor(null, draft(), false, "API key", disclosed(AgentPreset.Anthropic, ""), true, false, emptyList()))
        }
        val agent = mine.firstOrNull { it.pubkey == pubkey } ?: return Result.failure(CoreError(NO_AGENT))
        val needsKey = presetOf(agent.form.preset).needsKey
        return Result.success(
            AgentEditor(
                pubkey = agent.pubkey,
                form = agent.form,
                keySet = agent.keySealed,
                keyPlaceholder = if (needsKey) "Saved on this device. Type to replace it." else "API key",
                disclosed = disclosed(agent.form.preset, agent.form.baseUrl),
                enabled = agent.enabled,
                answersDms = agent.form.answerDms,
                runs = runsOf(agent),
            ),
        )
    }

    fun save(pubkey: String?, form: AgentForm, apiKey: String): Result<String> {
        val existing = pubkey?.let { key -> mine.firstOrNull { it.pubkey == key } ?: return Result.failure(CoreError(NO_AGENT)) }
        problem(form, hasKey = apiKey.isNotBlank() || existing != null)?.let { return Result.failure(CoreError(it)) }
        val kept = form.copy(
            name = form.name.trim(),
            model = form.model.trim(),
            baseUrl = form.baseUrl.trim(),
            dmAllow = form.dmAllow.lines().mapNotNull { pubkeyFromInput(it.trim()).getOrNull() }.joinToString("\n"),
        )
        val key = if (existing == null) {
            val made = Mine(hex(), kept, keySealed = apiKey.isNotBlank(), enabled = true, places = mutableListOf())
            mine += made
            made.pubkey
        } else {
            existing.form = kept
            if (apiKey.isNotBlank()) existing.keySealed = true
            existing.pubkey
        }
        bump()
        return Result.success(key)
    }

    fun delete(pubkey: String): Result<Unit> {
        if (!mine.removeAll { it.pubkey == pubkey }) return Result.failure(CoreError(NO_AGENT))
        bump()
        return Result.success(Unit)
    }

    fun setEnabled(pubkey: String, enabled: Boolean): Result<Unit> {
        val agent = mine.firstOrNull { it.pubkey == pubkey } ?: return Result.failure(CoreError(NO_AGENT))
        agent.enabled = enabled
        if (enabled) agent.places.forEach { connect(agent.pubkey, it) }
        bump()
        return Result.success(Unit)
    }

    fun stopOn(pubkey: String, place: AgentPlace): Result<Unit> {
        val agent = mine.firstOrNull { it.pubkey == pubkey } ?: return Result.failure(CoreError(NO_AGENT))
        agent.places.remove(place)
        bump()
        return Result.success(Unit)
    }

    suspend fun models(pubkey: String?, form: AgentForm, apiKey: String, server: Boolean): Result<List<String>> {
        keyProblem(pubkey, form, apiKey, server)?.let { return Result.failure(CoreError(it)) }
        delay(PROVIDER)
        val listed = MODELS[form.preset].orEmpty()
        if (listed.isEmpty()) return Result.failure(CoreError("The provider listed no models."))
        return Result.success(listed)
    }

    suspend fun tryIt(pubkey: String?, form: AgentForm, apiKey: String, question: String, server: Boolean): Result<String> {
        keyProblem(pubkey, form, apiKey, server)?.let { return Result.failure(CoreError(it)) }
        delay(PROVIDER * 2)
        val who = myName() ?: "you"
        val name = form.name.trim().ifEmpty { "the agent" }
        return Result.success("Hi $who, $name here. You asked: “${question.trim()}”.\nIn a guild I would answer that in the channel where I was mentioned.")
    }

    fun message(pubkey: String): Result<Unit> {
        mine.firstOrNull { it.pubkey == pubkey } ?: return Result.failure(CoreError(NO_AGENT))
        openDm(pubkey)
        return Result.success(Unit)
    }

    private fun keyProblem(pubkey: String?, form: AgentForm, apiKey: String, server: Boolean): String? {
        if (!presetOf(form.preset).needsKey || apiKey.isNotBlank()) return null
        val sealed = when {
            pubkey == null -> false
            server -> onServer.any { it.pubkey == pubkey }
            else -> mine.firstOrNull { it.pubkey == pubkey }?.keySealed == true
        }
        return if (sealed) null else "Paste an API key."
    }

    // The operator's.

    fun serverEditor(pubkey: String?): Result<ServerAgentEditor> {
        if (!operator()) return Result.failure(CoreError(NOT_OPERATOR))
        val view = pubkey?.let { key -> onServer.firstOrNull { it.pubkey == key } ?: return Result.failure(CoreError(NO_AGENT)) }
        val manageable = workspace.guilds.value.filter { it.can.manageGuild }.map { GuildChoice(it.id, it.name) }
        return Result.success(
            ServerAgentEditor(
                pubkey = view?.pubkey,
                form = view?.form ?: draft(),
                guilds = view?.guilds.orEmpty(),
                offered = view?.offered == true,
                guildDailyTokens = view?.guildDailyTokens ?: 0L,
                keyPlaceholder = view?.keyHint?.takeIf { it.isNotEmpty() }?.let { "Saved on the server, ending in $it. Type to replace it." } ?: "API key",
                disclosed = disclosed(view?.form?.preset ?: AgentPreset.Anthropic, view?.form?.baseUrl.orEmpty()),
                status = view?.let { if (it.online) "Online" else it.status },
                online = view?.online == true,
                manageable = manageable,
            ),
        )
    }

    fun saveOnServer(pubkey: String?, form: AgentForm, guilds: List<String>, offered: Boolean, guildDailyTokens: Long, apiKey: String): Result<Unit> {
        if (!operator()) return Result.failure(CoreError(NOT_OPERATOR))
        val view = pubkey?.let { key -> onServer.firstOrNull { it.pubkey == key } ?: return Result.failure(CoreError(NO_AGENT)) }
        problem(form, hasKey = apiKey.isNotBlank() || view != null)?.let { return Result.failure(CoreError(it)) }
        val kept = form.copy(name = form.name.trim(), model = form.model.trim(), baseUrl = form.baseUrl.trim(), answerDms = false, dmAllow = "")
        if (view == null) {
            val made = OnServer(hex(), kept, guilds, offered, guildDailyTokens, apiKey.trim().takeLast(4), online = false, status = "Starting…")
            onServer += made
            scope.launch {
                delay(CONNECT)
                made.online = true
                bump()
            }
        } else {
            view.form = kept
            view.guilds = guilds
            view.offered = offered
            view.guildDailyTokens = guildDailyTokens
            if (apiKey.isNotBlank()) view.keyHint = apiKey.trim().takeLast(4)
        }
        bump()
        return Result.success(Unit)
    }

    fun deleteOnServer(pubkey: String): Result<Unit> {
        if (!operator()) return Result.failure(CoreError(NOT_OPERATOR))
        onServer.removeAll { it.pubkey == pubkey }
        bump()
        return Result.success(Unit)
    }

    // A guild's Integrations.

    fun guildAgents(guildId: String): StateFlow<GuildAgents> =
        combine(revision, apps.changes, workspace.guilds) { _, _, _ -> guildAgentsOf(guildId) }
            .stateIn(scope, SharingStarted.WhileSubscribed(), guildAgentsOf(guildId))

    private fun guildAgentsOf(guildId: String): GuildAgents =
        GuildAgents(mine.map { GuildAgent(it.pubkey, it.form.name, it.form.model, apps.isInstalled(guildId, it.pubkey)) }, canAddHere = here() != null)

    fun consent(guildId: String, pubkey: String): Result<AppConsent> {
        val agent = mine.firstOrNull { it.pubkey == pubkey } ?: return Result.failure(CoreError(NO_AGENT))
        if (here() == null) return Result.failure(CoreError(NO_PLACE_HERE))
        val manifest = FakeApps.Manifest(
            name = agent.form.name,
            description = agent.form.bio,
            icon = "🤖",
            version = 1,
            permissions = listOf(Permission.SendMessages, Permission.ReadMessageHistory),
            intents = listOf(Intent.GuildMessages, Intent.MessageContent),
            commands = listOf("Ask"),
            agent = AgentDisclosure(disclosed(agent.form.preset, agent.form.baseUrl), agent.form.model),
            dialsOut = true,
        )
        held = Triple(guildId, pubkey, manifest)
        return Result.success(apps.consent(guildId, pubkey, manifest))
    }

    fun install(guildId: String, pubkey: String): Result<Unit> {
        val consent = held?.takeIf { it.first == guildId && it.second == pubkey } ?: return Result.failure(CoreError(FakeApps.NOT_LOOKED_UP))
        held = null
        apps.install(guildId, pubkey, consent.third).onFailure { return Result.failure(it) }
        val place = here() ?: return Result.success(Unit)
        val agent = mine.firstOrNull { it.pubkey == pubkey }
        if (agent != null && place !in agent.places) {
            agent.places += place
            connect(pubkey, place)
        }
        bump()
        return Result.success(Unit)
    }

    private fun connect(pubkey: String, place: AgentPlace) {
        connecting += pubkey to place
        scope.launch {
            delay(CONNECT)
            connecting -= pubkey to place
            bump()
        }
    }

    companion object {
        const val FETCH = 500L
        const val CONNECT = 1_500L
        const val PROVIDER = 600L
        const val NO_AGENT = "That agent is no longer here."
        const val NOT_OPERATOR = "Only this server's operator can do that."
        const val NO_PLACE_HERE = "This server has no address an agent could connect to."
        const val FAR_URL = "wss://chat.example.org"

        val SAGE_KEY = "5a9e" + "21".repeat(30)
        val ARCHIVIST_KEY = "a2c4" + "68".repeat(30)

        val PRESETS = listOf(
            PresetChoice(AgentPreset.Anthropic, "Anthropic", needsKey = true, editableAddress = false, defaultModel = "claude-opus-5-5", baseUrl = "https://api.anthropic.com"),
            PresetChoice(AgentPreset.OpenAi, "OpenAI", needsKey = true, editableAddress = false, defaultModel = "", baseUrl = "https://api.openai.com/v1"),
            PresetChoice(AgentPreset.OpenRouter, "OpenRouter", needsKey = true, editableAddress = false, defaultModel = "", baseUrl = "https://openrouter.ai/api/v1"),
            PresetChoice(AgentPreset.Groq, "Groq", needsKey = true, editableAddress = false, defaultModel = "openai/gpt-oss-20b", baseUrl = "https://api.groq.com/openai/v1"),
            PresetChoice(AgentPreset.Ollama, "Ollama (this computer)", needsKey = false, editableAddress = true, defaultModel = "", baseUrl = "http://127.0.0.1:11434/v1"),
            PresetChoice(AgentPreset.Custom, "Other (OpenAI-compatible)", needsKey = false, editableAddress = true, defaultModel = "", baseUrl = ""),
        )

        val MODELS = mapOf(
            AgentPreset.Anthropic to listOf("claude-opus-5-5", "claude-sonnet-5", "claude-haiku-5"),
            AgentPreset.OpenAi to listOf("gpt-5", "gpt-5-mini"),
            AgentPreset.OpenRouter to listOf("anthropic/claude-sonnet-5", "meta-llama/llama-4-maverick"),
            AgentPreset.Groq to listOf("openai/gpt-oss-20b", "llama-3.3-70b-versatile"),
            AgentPreset.Ollama to listOf("llama3.1", "qwen2.5:7b"),
        )

        val SAGE = AgentForm(
            name = "Sage",
            prompt = "A patient helper who answers questions about board games.",
            preset = AgentPreset.Anthropic,
            model = "claude-opus-5-5",
            baseUrl = "https://api.anthropic.com",
            acpCommand = "",
            perMemberPerHour = 20,
            dailyTokens = 200_000,
            answerDms = true,
            dmAllow = "",
            avatar = null,
            banner = null,
            bio = "Ask me about rules.",
        )
        val ARCHIVIST = SAGE.copy(
            name = "Archivist",
            prompt = "Keeps track of the book club's reading list.",
            preset = AgentPreset.Ollama,
            model = "llama3.1",
            baseUrl = "http://127.0.0.1:11434/v1",
            answerDms = false,
            bio = "",
        )

        fun draft(): AgentForm = SAGE.copy(name = "", prompt = "", answerDms = false, bio = "")

        fun presetOf(preset: AgentPreset): PresetChoice = PRESETS.firstOrNull { it.preset == preset } ?: PRESETS.first()

        /** `Preset::disclosed`: a company, or the host typed in. */
        fun disclosed(preset: AgentPreset, baseUrl: String): String = when (preset) {
            AgentPreset.Anthropic -> "Anthropic"
            AgentPreset.OpenAi -> "OpenAI"
            AgentPreset.OpenRouter -> "OpenRouter"
            AgentPreset.Groq -> "Groq"
            AgentPreset.Acp -> "a coding agent on its creator's computer"
            AgentPreset.Ollama, AgentPreset.Custom -> runCatching { URI(baseUrl.trim()).host }.getOrNull()?.takeIf { it.isNotEmpty() } ?: "a custom server"
        }

        /** `AgentEntry::problem`. */
        fun problem(form: AgentForm, hasKey: Boolean): String? = when {
            form.name.isBlank() -> "Give it a name."
            form.model.isBlank() -> "Choose a model."
            runCatching { URI(form.baseUrl.trim()).toURL() }.isFailure -> "The address must be a full URL."
            presetOf(form.preset).needsKey && !hasKey -> "Paste an API key."
            else -> null
        }

        /** `light_of`: on beats busy beats failed beats off. */
        fun bestOf(lights: List<AgentLight>): AgentLight = when {
            AgentLight.On in lights -> AgentLight.On
            AgentLight.Busy in lights -> AgentLight.Busy
            AgentLight.Failed in lights -> AgentLight.Failed
            else -> AgentLight.Off
        }

        fun hex(): String = Random.nextBytes(32).joinToString("") { "%02x".format(it.toInt() and 0xFF) }
    }
}
