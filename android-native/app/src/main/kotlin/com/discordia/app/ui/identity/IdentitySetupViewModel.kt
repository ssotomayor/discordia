package com.discordia.app.ui.identity

import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.lifecycle.SavedStateHandle
import androidx.lifecycle.ViewModel
import androidx.lifecycle.viewModelScope
import com.discordia.app.core.Core
import com.discordia.app.model.FoundIdentity
import com.discordia.app.model.IdentityDraft
import com.discordia.app.model.truncateUsername
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.launch

enum class SetupStep { Choose, Create, RestorePhrase, ImportKey }

/**
 * `identity_setup.rs`. The step, name and error survive process death; the draft key, the
 * phrase and the private key never reach saved state, so a restored Create falls back to Choose.
 */
class IdentitySetupViewModel(private val core: Core, private val saved: SavedStateHandle) : ViewModel() {

    val identities: StateFlow<List<FoundIdentity>> = core.identities

    private val draftFlow = MutableStateFlow<IdentityDraft?>(null)
    val draft: StateFlow<IdentityDraft?> = draftFlow.asStateFlow()

    val step: StateFlow<SetupStep> = saved.getStateFlow(STEP, SetupStep.Choose)
    val error: StateFlow<String?> = saved.getStateFlow(ERROR, null)

    private val busyFlow = MutableStateFlow(false)
    val busy: StateFlow<Boolean> = busyFlow.asStateFlow()

    var displayName by mutableStateOf(saved.get<String>(NAME) ?: "")
        private set
    var phrase by mutableStateOf("")
    var privateKey by mutableStateOf("")
    var reveal by mutableStateOf(false)

    /** The key whose ✕ was pressed once: deleting is not undoable, so the second press acts. */
    var confirmingForget by mutableStateOf<String?>(null)

    init {
        if (step.value == SetupStep.Create) saved[STEP] = SetupStep.Choose
    }

    fun editName(value: String) {
        displayName = truncateUsername(value)
        saved[NAME] = displayName
    }

    fun choose(next: SetupStep) {
        saved[ERROR] = null
        saved[STEP] = next
    }

    fun back() {
        draftFlow.value = null
        phrase = ""
        privateKey = ""
        reveal = false
        saved[STEP] = SetupStep.Choose
    }

    fun create() = perform {
        saved[ERROR] = null
        core.draftIdentity().map { draft ->
            draftFlow.value = draft
            editName(draft.suggestedName)
            saved[STEP] = SetupStep.Create
        }
    }

    fun confirm() {
        val draft = draftFlow.value ?: return
        val name = displayName.trim()
        if (name.isEmpty()) return
        perform(signsIn = true) { core.confirmIdentity(draft, name) }
    }

    fun restore() = perform(signsIn = true) { core.restoreFromPhrase(phrase.trim(), displayName.trim()) }

    fun importKey() = perform(signsIn = true) { core.importPrivateKey(privateKey.trim(), displayName.trim()) }

    fun signIn(pubkey: String) {
        confirmingForget = null
        perform(signsIn = true) { core.signIn(pubkey) }
    }

    fun forget(pubkey: String) {
        if (confirmingForget != pubkey) {
            confirmingForget = pubkey
            return
        }
        confirmingForget = null
        perform { core.forget(pubkey) }
    }

    /** Runs one core call at a time; one that [signsIn] leaves the setup as a next visit should find it. */
    private fun perform(signsIn: Boolean = false, action: suspend () -> Result<Unit>) {
        if (busyFlow.value) return
        busyFlow.value = true
        viewModelScope.launch {
            action()
                .onSuccess { if (signsIn) back() }
                .onFailure { saved[ERROR] = it.message ?: it.toString() }
            busyFlow.value = false
        }
    }

    private companion object {
        const val STEP = "step"
        const val NAME = "displayName"
        const val ERROR = "error"
    }
}
