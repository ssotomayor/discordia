package com.discordia.app.ui.server

import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.lifecycle.SavedStateHandle
import androidx.lifecycle.ViewModel
import androidx.lifecycle.viewModelScope
import com.discordia.app.core.Core
import com.discordia.app.model.AppsPolicy
import com.discordia.app.model.ServerSettingsChanges
import com.discordia.app.model.ServerSettingsForm
import com.discordia.app.model.ServerSettingsSnapshot
import kotlinx.coroutines.Job
import kotlinx.coroutines.launch

/** Server Settings' form and section, kept across Activity recreation; one Save for the first three sections. */
class ServerSettingsViewModel(val core: Core, private val saved: SavedStateHandle) : ViewModel() {

    var open by mutableStateOf(saved.get<Boolean>(OPEN) == true)
        private set
    var section by mutableStateOf(saved.get<String>(SECTION)?.let { name -> ServerSection.entries.firstOrNull { it.name == name } } ?: ServerSection.Identity)
        private set
    var snapshot by mutableStateOf<ServerSettingsSnapshot?>(null)
        private set
    var form by mutableStateOf(saved.get<ArrayList<String>>(FORM)?.let(ServerFormCodec::decode))
        private set
    var changes by mutableStateOf(ServerSettingsChanges())
        private set

    /** "Messages older than {0} days will be deleted…", until Cancel or Delete and save. */
    var confirm by mutableStateOf(saved.get<Int>(CONFIRM))
        private set
    var error by mutableStateOf<String?>(null)
        private set
    var approveInput by mutableStateOf(saved.get<String>(APPROVE).orEmpty())
        private set
    var banInput by mutableStateOf(saved.get<String>(BAN).orEmpty())
        private set

    private var held: ServerSettingsForm? = null
    private var watcher: Job? = null
    private var changesJob: Job? = null

    fun show() {
        storeOpen(true)
        showSection(ServerSection.Identity)
        storeForm(null)
        storeConfirm(null)
        error = null
        held = null
    }

    fun attach() {
        if (watcher != null) return
        core.openServerSettings()
        watcher = viewModelScope.launch {
            core.serverSettings.collect { next ->
                snapshot = next
                val savedForm = next?.form
                val adopted = adoptSaved(held, savedForm, form)
                if (savedForm != null) held = savedForm
                if (adopted != form) storeForm(adopted) else refreshChanges()
            }
        }
    }

    fun close() {
        watcher?.cancel()
        watcher = null
        storeOpen(false)
        storeForm(null)
        storeConfirm(null)
        storeApprove("")
        storeBan("")
        held = null
        snapshot = null
    }

    fun showSection(next: ServerSection) {
        section = next
        saved[SECTION] = next.name
    }

    fun edit(change: (ServerSettingsForm) -> ServerSettingsForm) {
        form?.let { storeForm(change(it)) }
    }

    fun save() {
        when (val step = saveStep(changes)) {
            is SaveStep.Confirm -> storeConfirm(step.days)
            SaveStep.Send -> send(confirmed = false)
        }
    }

    fun cancelConfirm() = storeConfirm(null)

    fun deleteAndSave() = send(confirmed = true)

    private fun send(confirmed: Boolean) {
        val current = form ?: return
        viewModelScope.launch {
            core.saveServerSettings(current, confirmed)
                .onSuccess {
                    error = null
                    storeConfirm(null)
                }
                .onFailure { failure ->
                    val days = changes.shortensHistory
                    if (!confirmed && days != null) {
                        storeConfirm(days)
                    } else {
                        error = failure.message
                    }
                }
        }
    }

    fun setDefaultGuild(guildId: String?) = core.setDefaultGuild(guildId)

    fun choosePolicy(policy: AppsPolicy) = core.setAppsPolicy(policy)

    fun typeApprove(text: String) = storeApprove(text)

    fun typeBan(text: String) = storeBan(text)

    fun approve(key: String, on: Boolean) {
        viewModelScope.launch { core.setAppApproved(key, on).onSuccess { if (on) storeApprove("") } }
    }

    fun ban(key: String, on: Boolean) {
        viewModelScope.launch { core.setAppBanned(key, on).onSuccess { if (on && key == banInput) storeBan("") } }
    }

    private fun refreshChanges() {
        val current = form ?: return
        changesJob?.cancel()
        changesJob = viewModelScope.launch { core.serverSettingsChanges(current).onSuccess { changes = it } }
    }

    private fun storeOpen(on: Boolean) {
        open = on
        saved[OPEN] = on
    }

    private fun storeForm(next: ServerSettingsForm?) {
        form = next
        saved[FORM] = next?.let(ServerFormCodec::encode)
        if (next == null) changes = ServerSettingsChanges() else refreshChanges()
    }

    private fun storeConfirm(days: Int?) {
        confirm = days
        saved[CONFIRM] = days
    }

    private fun storeApprove(text: String) {
        approveInput = text
        saved[APPROVE] = text
    }

    private fun storeBan(text: String) {
        banInput = text
        saved[BAN] = text
    }

    private companion object {
        const val OPEN = "serverSettings.open"
        const val SECTION = "serverSettings.section"
        const val FORM = "serverSettings.form"
        const val CONFIRM = "serverSettings.confirm"
        const val APPROVE = "serverSettings.approve"
        const val BAN = "serverSettings.ban"
    }
}
