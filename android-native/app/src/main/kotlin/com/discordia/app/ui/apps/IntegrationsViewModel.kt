package com.discordia.app.ui.apps

import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.lifecycle.SavedStateHandle
import androidx.lifecycle.ViewModel
import androidx.lifecycle.viewModelScope
import com.discordia.app.core.Core
import com.discordia.app.model.AppConsent
import com.discordia.app.model.GuildAgents
import com.discordia.app.model.Integrations
import com.discordia.app.model.Intent
import com.discordia.app.model.Permission
import kotlinx.coroutines.Job
import kotlinx.coroutines.launch

/**
 * The Integrations sheet's fields, kept across Activity recreation; what the core says is read
 * again. [open] starts afresh, as the dialog's mount did; [attach] only resumes.
 */
class IntegrationsViewModel(val core: Core, private val saved: SavedStateHandle) : ViewModel() {

    var guildId by mutableStateOf(saved.get<String>(GUILD))
        private set
    var integrations by mutableStateOf<Integrations?>(null)
        private set
    var agents by mutableStateOf(GuildAgents())
        private set

    var key by mutableStateOf(saved.get<String>(KEY).orEmpty())
        private set
    var keyError by mutableStateOf<String?>(null)
        private set

    var manualOpen by mutableStateOf(saved.get<Boolean>(MANUAL) == true)
        private set
    var manualKey by mutableStateOf(saved.get<String>(MANUAL_KEY).orEmpty())
        private set
    var manualName by mutableStateOf(saved.get<String>(MANUAL_NAME).orEmpty())
        private set
    var manualPermissions by mutableStateOf(restore(MANUAL_PERMISSIONS, Permission.entries, DEFAULT_PERMISSIONS))
        private set
    var manualIntents by mutableStateOf(restore(MANUAL_INTENTS, Intent.entries, DEFAULT_INTENTS))
        private set
    var confirming by mutableStateOf(saved.get<Boolean>(CONFIRMING) == true)
        private set
    var manualError by mutableStateOf<String?>(null)
        private set

    /** "Add here"'s consent for one of my agents; asked again rather than kept. */
    var agentConsent by mutableStateOf<AppConsent?>(null)
        private set
    var agentError by mutableStateOf<String?>(null)
        private set

    private var attached: String? = null
    private var watchers: List<Job> = emptyList()

    fun open(guildId: String) {
        detach()
        this.guildId = guildId
        saved[GUILD] = guildId
        storeKey("")
        keyError = null
        storeManualOpen(false)
        resetManual()
        agentConsent = null
        agentError = null
    }

    fun attach(guildId: String) {
        if (attached == guildId) return
        if (this.guildId != guildId) open(guildId)
        attached = guildId
        core.openIntegrations(guildId)
        watchers = listOf(
            viewModelScope.launch { core.integrations(guildId).collect { integrations = it } },
            viewModelScope.launch { core.guildAgents(guildId).collect { agents = it } },
        )
    }

    fun close() {
        detach()
        guildId = null
        saved[GUILD] = null
        storeKey("")
        resetManual()
        if (integrations?.lookup != null) core.clearAppLookup()
        integrations = null
    }

    private fun detach() {
        watchers.forEach { it.cancel() }
        watchers = emptyList()
        attached = null
    }

    // Install an app by its key.

    fun typeKey(text: String) {
        storeKey(text)
        keyError = null
        core.clearAppLookup()
    }

    fun lookUp() {
        val id = guildId ?: return
        val input = key
        viewModelScope.launch {
            core.lookUpApp(id, input).onSuccess { keyError = null }.onFailure { keyError = it.message }
        }
    }

    fun install(consent: AppConsent) {
        val id = guildId ?: return
        viewModelScope.launch {
            core.installApp(id, consent.botPubkey)
                .onSuccess { storeKey("") }
                .onFailure { keyError = it.message }
        }
    }

    fun approveUpdate(botPubkey: String) {
        val id = guildId ?: return
        viewModelScope.launch { core.approveAppUpdate(id, botPubkey) }
    }

    fun uninstall(botPubkey: String) {
        val id = guildId ?: return
        viewModelScope.launch { core.uninstallApp(id, botPubkey) }
    }

    // Install without a manifest.

    fun toggleManual() = storeManualOpen(!manualOpen)

    fun typeManualKey(text: String) {
        manualKey = text
        saved[MANUAL_KEY] = text
    }

    fun typeManualName(text: String) {
        manualName = text
        saved[MANUAL_NAME] = text
    }

    fun togglePermission(permission: Permission) {
        storePermissions(if (permission in manualPermissions) manualPermissions - permission else manualPermissions + permission)
    }

    fun toggleIntent(intent: Intent) {
        storeIntents(if (intent in manualIntents) manualIntents - intent else manualIntents + intent)
        storeConfirming(false)
    }

    fun cancelConfirm() = storeConfirming(false)

    fun submitManual() {
        val id = guildId ?: return
        val grants = integrations?.intents.orEmpty()
        when (val step = manualStep(manualKey, manualIntents, grants, confirming)) {
            is ManualStep.Refuse -> manualError = step.message
            ManualStep.Confirm -> {
                manualError = null
                storeConfirming(true)
            }
            is ManualStep.Install -> {
                val name = manualName
                val permissions = manualPermissions
                val intents = manualIntents
                viewModelScope.launch {
                    core.installBotManually(id, step.key, name, permissions, intents)
                        .onSuccess { resetManual() }
                        .onFailure { manualError = it.message }
                }
            }
        }
    }

    private fun resetManual() {
        typeManualKey("")
        typeManualName("")
        storePermissions(DEFAULT_PERMISSIONS)
        storeIntents(DEFAULT_INTENTS)
        storeConfirming(false)
        manualError = null
    }

    // My agents.

    fun addAgent(pubkey: String) {
        val id = guildId ?: return
        agentError = null
        viewModelScope.launch {
            core.agentConsent(id, pubkey).onSuccess { agentConsent = it }.onFailure { agentError = it.message }
        }
    }

    fun installAgent(consent: AppConsent) {
        val id = guildId ?: return
        viewModelScope.launch {
            core.installAgent(id, consent.botPubkey)
                .onSuccess { agentConsent = null }
                .onFailure { agentError = it.message }
        }
    }

    // Saved state.

    private fun storeKey(text: String) {
        key = text
        saved[KEY] = text
    }

    private fun storeManualOpen(open: Boolean) {
        manualOpen = open
        saved[MANUAL] = open
    }

    private fun storePermissions(next: List<Permission>) {
        manualPermissions = next
        saved[MANUAL_PERMISSIONS] = ArrayList(next.map { it.name })
    }

    private fun storeIntents(next: List<Intent>) {
        manualIntents = next
        saved[MANUAL_INTENTS] = ArrayList(next.map { it.name })
    }

    private fun storeConfirming(on: Boolean) {
        confirming = on
        saved[CONFIRMING] = on
    }

    private fun <T : Enum<T>> restore(key: String, entries: List<T>, fallback: List<T>): List<T> =
        saved.get<ArrayList<String>>(key)?.mapNotNull { name -> entries.firstOrNull { it.name == name } } ?: fallback

    private companion object {
        const val GUILD = "integrations.guild"
        const val KEY = "integrations.key"
        const val MANUAL = "integrations.manual"
        const val MANUAL_KEY = "integrations.manualKey"
        const val MANUAL_NAME = "integrations.manualName"
        const val MANUAL_PERMISSIONS = "integrations.manualPermissions"
        const val MANUAL_INTENTS = "integrations.manualIntents"
        const val CONFIRMING = "integrations.confirming"

        val DEFAULT_PERMISSIONS = listOf(Permission.SendMessages)
        val DEFAULT_INTENTS = listOf(Intent.GuildMessages)
    }
}
