package com.gromi.app.ui.identity

import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.lifecycle.SavedStateHandle
import androidx.lifecycle.ViewModel
import androidx.lifecycle.viewModelScope
import com.gromi.app.core.Core
import com.gromi.app.model.BackupSummary
import com.gromi.app.model.FoundIdentity
import com.gromi.app.model.IdentityDraft
import com.gromi.app.model.truncateUsername
import com.gromi.app.ui.home.RestoreNext
import com.gromi.app.ui.home.pickBackup
import com.gromi.app.ui.home.restoreNext
import kotlinx.coroutines.Job
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.launch

enum class SetupStep { Choose, Create, RestorePhrase, ImportKey, Google }

/** `google_backup::Restore`: where bringing a backup back from Drive stands. */
sealed interface GooglePhase {
    data object Working : GooglePhase
    /** The account held no backup: a new identity is being made and saved to it. */
    data object Creating : GooglePhase
    data class Choosing(val found: List<BackupSummary>) : GooglePhase
    data class Unlock(val backup: BackupSummary) : GooglePhase
    data object Opening : GooglePhase
    data class Failed(val message: String) : GooglePhase
}

/**
 * `identity_setup.rs`. The step, name and error survive process death; the draft key, the
 * phrase and the private key never reach saved state, so a restored Create falls back to Choose.
 */
class IdentitySetupViewModel(private val core: Core, private val saved: SavedStateHandle) : ViewModel() {

    val identities: StateFlow<List<FoundIdentity>> = core.identities
    val googleAvailable: Boolean = core.googleDriveAvailable

    private val draftFlow = MutableStateFlow<IdentityDraft?>(null)
    val draft: StateFlow<IdentityDraft?> = draftFlow.asStateFlow()

    val step: StateFlow<SetupStep> = saved.getStateFlow(STEP, SetupStep.Choose)
    val error: StateFlow<String?> = saved.getStateFlow(ERROR, null)

    private val busyFlow = MutableStateFlow(false)
    val busy: StateFlow<Boolean> = busyFlow.asStateFlow()

    var displayName by mutableStateOf(saved.get<String>(NAME) ?: "")
        private set
    var phrase by mutableStateOf("")

    /** [phrase] a word per slot, as the restore step shows it; the core still receives [phrase]. */
    var slots by mutableStateOf(emptySlots())
        private set
    var privateKey by mutableStateOf("")
    var reveal by mutableStateOf(false)

    /** The key whose ✕ was pressed once: deleting is not undoable, so the second press acts. */
    var confirmingForget by mutableStateOf<String?>(null)

    var google by mutableStateOf<GooglePhase>(GooglePhase.Working)
        private set

    /** A backup's password: a secret, so never in saved state. */
    var backupPassword by mutableStateOf("")
    var unlockError by mutableStateOf<String?>(null)
        private set
    private var googleJob: Job? = null

    init {
        if (step.value == SetupStep.Create) saved[STEP] = SetupStep.Choose
        // `GoogleSignIn` starts its fetch when it mounts, so a restored Google step starts again.
        if (step.value == SetupStep.Google) fetchBackups()
    }

    /** `GoogleSignIn`: one backup opens straight away; it asks only for a choice or a password. */
    fun startGoogle() {
        saved[ERROR] = null
        saved[STEP] = SetupStep.Google
        fetchBackups()
    }

    fun fetchBackups() {
        googleJob?.cancel()
        google = GooglePhase.Working
        unlockError = null
        googleJob = viewModelScope.launch {
            core.googleBackups()
                .onSuccess { found -> follow(restoreNext(found)) }
                .onFailure { google = GooglePhase.Failed(it.message ?: it.toString()) }
        }
    }

    fun chooseBackup(backup: BackupSummary) {
        googleJob?.cancel()
        googleJob = viewModelScope.launch { follow(pickBackup(backup)) }
    }

    fun unlockBackup(backup: BackupSummary) {
        val typed = backupPassword
        if (typed.isEmpty()) return
        backupPassword = ""
        unlockError = null
        google = GooglePhase.Opening
        googleJob?.cancel()
        googleJob = viewModelScope.launch {
            core.restoreFromGoogle(backup.pubkey, typed)
                .onSuccess { leaveGoogle() }
                .onFailure {
                    unlockError = it.message ?: it.toString()
                    google = GooglePhase.Unlock(backup)
                }
        }
    }

    private suspend fun follow(next: RestoreNext) {
        when (next) {
            RestoreNext.Empty -> {
                google = GooglePhase.Creating
                core.createWithGoogleBackup()
                    .onSuccess { leaveGoogle() }
                    .onFailure { google = GooglePhase.Failed(it.message ?: it.toString()) }
            }
            is RestoreNext.Choose -> google = GooglePhase.Choosing(next.found)
            is RestoreNext.Unlock -> google = GooglePhase.Unlock(next.backup)
            is RestoreNext.Open -> {
                google = GooglePhase.Opening
                core.restoreFromGoogle(next.backup.pubkey, null)
                    .onSuccess { leaveGoogle() }
                    .onFailure { google = GooglePhase.Failed(it.message ?: it.toString()) }
            }
        }
    }

    private fun leaveGoogle() {
        backupPassword = ""
        back()
    }

    fun cancelGoogle() {
        googleJob?.cancel()
        backupPassword = ""
        unlockError = null
        back()
    }

    fun editName(value: String) {
        displayName = truncateUsername(value)
        saved[NAME] = displayName
    }

    /** Returns the slot the cursor moves to, when the edit ended a word or filled several. */
    fun editSlot(index: Int, text: String, inserted: String?): Int? {
        val edit = typeInSlot(slots, index, text, inserted)
        store(edit.slots)
        return edit.focus
    }

    fun pastePhrase(text: String) {
        if (phraseWords(text).isNotEmpty()) store(fillSlots(text))
    }

    private fun store(next: List<String>) {
        slots = next
        phrase = joinSlots(next)
    }

    fun choose(next: SetupStep) {
        saved[ERROR] = null
        saved[STEP] = next
    }

    fun back() {
        draftFlow.value = null
        phrase = ""
        slots = emptySlots()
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
