package com.discordia.app.ui.home

import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.lifecycle.SavedStateHandle
import androidx.lifecycle.ViewModel
import androidx.lifecycle.viewModelScope
import com.discordia.app.core.Core
import com.discordia.app.core.Platform
import com.discordia.app.model.DirectoryAnswer
import kotlinx.coroutines.Job
import kotlinx.coroutines.launch

/**
 * `HomeView` and `ConnectForm`: whether Social is open and on a conversation, the Join form and
 * the public list. The form survives process death; the directory is fetched again.
 */
class HomeViewModel(val core: Core, private val platform: Platform, private val saved: SavedStateHandle) : ViewModel() {

    var social by mutableStateOf(saved.get<Boolean>(SOCIAL) ?: false)
        private set

    /** `MobileSocial`'s `chat`: the conversation rather than the list. */
    var chat by mutableStateOf(saved.get<Boolean>(CHAT) ?: false)
        private set

    var accountOpen by mutableStateOf(saved.get<Boolean>(ACCOUNT) ?: false)
        private set

    var code by mutableStateOf(saved.get<String>(CODE) ?: "")
        private set
    var address by mutableStateOf(saved.get<String>(ADDRESS) ?: "")
        private set
    var picked by mutableStateOf(restorePicked())
        private set

    var lookingUp by mutableStateOf(false)
        private set

    /** The lookup's or the address's failure, shown before the session's own error. */
    var formError by mutableStateOf(saved.get<String>(FORM_ERROR))
        private set

    /** Null while the list loads. */
    var directory by mutableStateOf<List<DirectoryAnswer>?>(null)
        private set
    private var directoryJob: Job? = null

    init {
        refreshDirectory()
    }

    /** Closing Social leaves its conversation too: `MobileSocial` opens on the list each time it mounts. */
    fun showSocial(open: Boolean) {
        social = open
        saved[SOCIAL] = open
        if (open) showAccount(false) else showChat(false)
    }

    fun showChat(open: Boolean) {
        chat = open
        saved[CHAT] = open
    }

    fun showAccount(open: Boolean) {
        accountOpen = open
        saved[ACCOUNT] = open
    }

    fun editCode(value: String) {
        code = value
        saved[CODE] = value
    }

    fun editAddress(value: String) {
        address = value
        saved[ADDRESS] = value
    }

    /** A host's row picked: its code fills the field, and is asked of the rendezvous that listed it. */
    fun pick(host: Listed) {
        editCode(host.host.shortcode)
        storePicked(Picked(host.rendezvous, host.host.shortcode))
    }

    fun enter(host: Listed) = launchConnect { core.joinByCode(host.host.shortcode, host.rendezvous) }

    fun submit() {
        val rendezvous = core.rendezvousServers.value
        when (joinBy(address, code, rendezvous)) {
            JoinBy.Url -> launchConnect { core.connectAddress(address.trim()) }
            JoinBy.Code -> {
                val typed = code.trim()
                val through = codeRendezvous(typed, picked, rendezvous)
                launchConnect(lookup = through == null) { core.joinByCode(typed, through) }
            }
            JoinBy.Nothing -> Unit
        }
    }

    fun reconnect() {
        storeFormError(null)
        core.reconnect()
    }

    fun refreshDirectory() {
        directoryJob?.cancel()
        directory = null
        directoryJob = viewModelScope.launch { directory = core.discoverServers() }
    }

    fun copy(text: String): Boolean = platform.copyText(text)

    private fun launchConnect(lookup: Boolean = false, action: suspend () -> Result<Unit>) {
        if (lookingUp) return
        storeFormError(null)
        lookingUp = lookup
        viewModelScope.launch {
            action().onFailure { storeFormError(it.message ?: it.toString()) }
            lookingUp = false
        }
    }

    private fun storeFormError(message: String?) {
        formError = message
        saved[FORM_ERROR] = message
    }

    private fun storePicked(value: Picked?) {
        picked = value
        saved[PICKED] = value?.let { arrayListOf(it.rendezvous, it.code) }
    }

    private fun restorePicked(): Picked? =
        saved.get<ArrayList<String>>(PICKED)?.takeIf { it.size == 2 }?.let { Picked(it[0], it[1]) }

    private companion object {
        const val SOCIAL = "social"
        const val CHAT = "socialChat"
        const val ACCOUNT = "accountMenu"
        const val CODE = "code"
        const val ADDRESS = "address"
        const val PICKED = "picked"
        const val FORM_ERROR = "formError"
    }
}
