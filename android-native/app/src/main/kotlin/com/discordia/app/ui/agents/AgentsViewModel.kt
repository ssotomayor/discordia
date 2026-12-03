package com.discordia.app.ui.agents

import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.lifecycle.SavedStateHandle
import androidx.lifecycle.ViewModel
import androidx.lifecycle.viewModelScope
import com.discordia.app.core.Core
import com.discordia.app.core.Platform
import com.discordia.app.model.AgentEditor
import com.discordia.app.model.AgentForm
import com.discordia.app.model.AgentPlace
import com.discordia.app.model.AgentsPanel
import com.discordia.app.model.CropShape
import com.discordia.app.model.PresetChoice
import com.discordia.app.model.ServerAgentEditor
import com.discordia.app.ui.chat.IMAGE_EXTENSIONS
import com.discordia.app.ui.components.discardPicked
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.Job
import kotlinx.coroutines.launch

/**
 * The Agents panel, over Home and a server alike: which agent is open and its form, kept across
 * Activity recreation. An API key being typed lives only here, never in saved state.
 */
class AgentsViewModel(val core: Core, private val platform: Platform, private val saved: SavedStateHandle) : ViewModel() {

    var open by mutableStateOf(saved.get<Boolean>(OPEN) == true)
        private set
    var panel by mutableStateOf(AgentsPanel())
        private set
    var pick by mutableStateOf(restorePick())
        private set
    var editor by mutableStateOf<AgentEditor?>(null)
        private set
    var serverEditor by mutableStateOf<ServerAgentEditor?>(null)
        private set
    var form by mutableStateOf(saved.get<ArrayList<String>>(FORM)?.let(AgentFormCodec::decode))
        private set

    /** The server agent's guilds, offer and per-guild budget, as edited. */
    var guilds by mutableStateOf(saved.get<ArrayList<String>>(GUILDS).orEmpty().toList())
        private set
    var offered by mutableStateOf(saved.get<Boolean>(OFFERED) == true)
        private set
    var guildDailyTokens by mutableStateOf(saved.get<Long>(GUILD_TOKENS) ?: 0L)
        private set

    var apiKey by mutableStateOf("")
        private set
    var busy by mutableStateOf(false)
        private set
    var error by mutableStateOf<String?>(null)
        private set
    var models by mutableStateOf<List<String>>(emptyList())
        private set
    var question by mutableStateOf(saved.get<String>(QUESTION).orEmpty())
        private set
    var reply by mutableStateOf<String?>(null)
        private set
    var confirmDelete by mutableStateOf(false)
        private set
    var crop by mutableStateOf(restoreCrop())
        private set
    var pictureNote by mutableStateOf<String?>(null)
        private set

    private var loadJob: Job? = null

    init {
        viewModelScope.launch { core.agents.collect { panel = it } }
    }

    fun show() {
        storeOpen(true)
        core.openAgents()
    }

    /** The panel on screen: a recreated one reads its editor again and keeps the form as typed. */
    fun attach() {
        core.openAgents()
        val current = pick ?: return
        if (editor == null && serverEditor == null) load(current, keepForm = form != null)
    }

    fun close() {
        storeOpen(false)
        choose(null)
    }

    fun choose(next: AgentPick?) {
        storePick(next)
        editor = null
        serverEditor = null
        storeForm(null)
        resetTransient()
        storeQuestion("")
        if (next != null) load(next, keepForm = false)
    }

    private fun resetTransient() {
        apiKey = ""
        busy = false
        error = null
        models = emptyList()
        reply = null
        confirmDelete = false
        pictureNote = null
        closeCrop()
    }

    private fun load(target: AgentPick, keepForm: Boolean) {
        loadJob?.cancel()
        loadJob = viewModelScope.launch {
            when (target) {
                is AgentPick.Mine -> core.agentEditor(target.pubkey)
                    .onSuccess {
                        if (pick != target) return@onSuccess
                        editor = it
                        if (!keepForm) storeForm(it.form)
                    }
                    .onFailure { if (pick == target) choose(null) }
                is AgentPick.OnServer -> core.serverAgentEditor(target.pubkey)
                    .onSuccess {
                        if (pick != target) return@onSuccess
                        serverEditor = it
                        if (!keepForm) {
                            storeForm(it.form)
                            storeServerFields(it.guilds, it.offered, it.guildDailyTokens)
                        }
                    }
                    .onFailure { if (pick == target) choose(null) }
            }
        }
    }

    fun edit(change: (AgentForm) -> AgentForm) {
        form?.let { storeForm(change(it)) }
    }

    fun choosePreset(choice: PresetChoice) {
        val current = form ?: return
        val next = withPreset(current, choice)
        if (next != current) models = emptyList()
        storeForm(next)
    }

    fun typeKey(text: String) {
        apiKey = text
    }

    fun typeQuestion(text: String) = storeQuestion(text)

    fun toggleGuild(guildId: String, on: Boolean) = storeServerFields(guilds.filter { it != guildId } + listOfNotNull(guildId.takeIf { on }), offered, guildDailyTokens)

    fun offerToOthers(on: Boolean) = storeServerFields(guilds, on, guildDailyTokens)

    fun typeGuildTokens(tokens: Long) = storeServerFields(guilds, offered, tokens)

    fun askDelete() {
        confirmDelete = true
    }

    // What the editor's buttons do.

    fun save() {
        val target = pick ?: return
        val current = form ?: return
        val key = apiKey
        busy = true
        error = null
        viewModelScope.launch {
            when (target) {
                is AgentPick.Mine -> core.saveAgent(target.pubkey, current, key)
                    .onSuccess { made -> choose(AgentPick.Mine(made)) }
                    .onFailure { error = it.message }
                is AgentPick.OnServer -> core.saveServerAgent(target.pubkey, current, guilds, offered, guildDailyTokens, key)
                    .onSuccess {
                        apiKey = ""
                        if (target.pubkey == null) choose(null) else load(target, keepForm = true)
                    }
                    .onFailure { error = it.message }
            }
            busy = false
        }
    }

    fun delete() {
        val target = pick ?: return
        viewModelScope.launch {
            val pubkey = keyOf(target) ?: return@launch
            val result = if (target is AgentPick.Mine) core.deleteAgent(pubkey) else core.deleteServerAgent(pubkey)
            result.onSuccess { choose(null) }.onFailure { error = it.message }
        }
    }

    fun setEnabled(on: Boolean) {
        val pubkey = (pick as? AgentPick.Mine)?.pubkey ?: return
        viewModelScope.launch { core.setAgentEnabled(pubkey, on).onFailure { error = it.message } }
    }

    fun stopOn(place: AgentPlace) {
        val pubkey = (pick as? AgentPick.Mine)?.pubkey ?: return
        viewModelScope.launch { core.stopAgentOn(pubkey, place).onFailure { error = it.message } }
    }

    fun message() {
        val pubkey = (pick as? AgentPick.Mine)?.pubkey ?: return
        viewModelScope.launch { core.messageAgent(pubkey).onSuccess { close() }.onFailure { error = it.message } }
    }

    fun listModels() {
        val target = pick ?: return
        val current = form ?: return
        busy = true
        error = null
        viewModelScope.launch {
            core.agentModels(keyOf(target), current, apiKey, target is AgentPick.OnServer)
                .onSuccess { models = it }
                .onFailure { error = it.message }
            busy = false
        }
    }

    fun tryIt() {
        val target = pick ?: return
        val current = form ?: return
        val asked = question.trim()
        if (asked.isEmpty()) return
        busy = true
        error = null
        reply = null
        viewModelScope.launch {
            core.tryAgent(keyOf(target), current, apiKey, asked, target is AgentPick.OnServer)
                .onSuccess { reply = it }
                .onFailure { error = it.message }
            busy = false
        }
    }

    private fun keyOf(target: AgentPick): String? = when (target) {
        is AgentPick.Mine -> target.pubkey
        is AgentPick.OnServer -> target.pubkey
    }

    // Pictures: through the crop editor, as the profile's are.

    fun pickPicture(shape: CropShape) {
        viewModelScope.launch {
            val picked = try {
                platform.pickDocument(IMAGE_EXTENSIONS)
            } catch (cancelled: CancellationException) {
                throw cancelled
            } catch (failure: Exception) {
                pictureNote = failure.message
                null
            }
            val path = picked ?: return@launch
            dropCrop()
            pictureNote = null
            storeCrop(path to shape)
        }
    }

    fun cropped(shape: CropShape, value: String) {
        edit { if (shape == CropShape.Banner) it.copy(banner = value) else it.copy(avatar = value) }
        closeCrop()
    }

    fun closeCrop() {
        dropCrop()
        storeCrop(null)
    }

    private fun dropCrop() {
        crop?.let { (path, _) -> viewModelScope.launch(Dispatchers.IO) { discardPicked(path) } }
    }

    override fun onCleared() {
        crop?.let { discardPicked(it.first) }
    }

    // Saved state.

    private fun storeOpen(on: Boolean) {
        open = on
        saved[OPEN] = on
    }

    private fun storePick(next: AgentPick?) {
        pick = next
        saved[PICK] = when (next) {
            null -> null
            is AgentPick.Mine -> arrayListOf("mine", next.pubkey.orEmpty())
            is AgentPick.OnServer -> arrayListOf("server", next.pubkey.orEmpty())
        }
    }

    private fun restorePick(): AgentPick? {
        val parts = saved.get<ArrayList<String>>(PICK)?.takeIf { it.size == 2 } ?: return null
        val key = parts[1].ifEmpty { null }
        return when (parts[0]) {
            "mine" -> AgentPick.Mine(key)
            "server" -> AgentPick.OnServer(key)
            else -> null
        }
    }

    private fun storeForm(next: AgentForm?) {
        form = next
        saved[FORM] = next?.let(AgentFormCodec::encode)
    }

    private fun storeServerFields(nextGuilds: List<String>, nextOffered: Boolean, tokens: Long) {
        guilds = nextGuilds
        offered = nextOffered
        guildDailyTokens = tokens
        saved[GUILDS] = ArrayList(nextGuilds)
        saved[OFFERED] = nextOffered
        saved[GUILD_TOKENS] = tokens
    }

    private fun storeQuestion(text: String) {
        question = text
        saved[QUESTION] = text
    }

    private fun storeCrop(next: Pair<String, CropShape>?) {
        crop = next
        saved[CROP] = next?.let { arrayListOf(it.first, it.second.name) }
    }

    private fun restoreCrop(): Pair<String, CropShape>? {
        val parts = saved.get<ArrayList<String>>(CROP)?.takeIf { it.size == 2 } ?: return null
        val shape = CropShape.entries.firstOrNull { it.name == parts[1] } ?: return null
        return parts[0] to shape
    }

    private companion object {
        const val OPEN = "agents.open"
        const val PICK = "agents.pick"
        const val FORM = "agents.form"
        const val GUILDS = "agents.guilds"
        const val OFFERED = "agents.offered"
        const val GUILD_TOKENS = "agents.guildTokens"
        const val QUESTION = "agents.question"
        const val CROP = "agents.crop"
    }
}
