package com.discordia.app.ui.home

import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.lifecycle.ViewModel
import androidx.lifecycle.viewModelScope
import com.discordia.app.core.Core
import kotlinx.coroutines.Job
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch

/** `GoogleBackup`'s phases. */
sealed interface Backup {
    data object Idle : Backup
    data object Form : Backup
    data object Working : Backup
    data object Done : Backup
    data class Failed(val message: String) : Backup
}

/**
 * The account card's state that is not a plain field. Nothing here reaches saved state: the phrase
 * and the backup passwords are secrets, so a process death drops them and starts hidden.
 */
class AccountViewModel(val core: Core) : ViewModel() {

    var reveal by mutableStateOf(RevealState())
        private set

    /** Held only while shown; null otherwise. */
    var phrase by mutableStateOf<String?>(null)
        private set

    /** Set when the phrase was asked for and the core had none (trap 23). */
    var phraseMissing by mutableStateOf(false)
        private set

    private var hideJob: Job? = null

    var backup by mutableStateOf<Backup>(Backup.Idle)
        private set
    var backupForm by mutableStateOf(BackupForm())
        private set
    private var backupJob: Job? = null

    fun askReveal() {
        reveal = reveal.ask()
    }

    fun cancelReveal() {
        reveal = reveal.cancel()
    }

    fun showPhrase() {
        hideJob?.cancel()
        hideJob = viewModelScope.launch {
            val words = core.recoveryPhrase()
            if (words == null) {
                phraseMissing = true
                reveal = reveal.cancel()
                return@launch
            }
            phrase = words
            val shown = reveal.show()
            reveal = shown
            delay(REVEAL_FOR_MILLIS)
            reveal = reveal.expire(shown.generation)
            if (reveal.reveal != Reveal.Shown) phrase = null
        }
    }

    fun hidePhrase() {
        hideJob?.cancel()
        reveal = reveal.hide()
        phrase = null
    }

    fun openBackupForm() {
        backup = Backup.Form
    }

    fun editBackup(form: BackupForm) {
        backupForm = form
    }

    fun cancelBackup() {
        backupJob?.cancel()
        backupForm = BackupForm(protect = backupForm.protect)
        backup = Backup.Idle
    }

    fun backUp() {
        val form = backupForm
        if (!form.ready) return
        val password = form.password.takeIf { form.protect }
        backupForm = BackupForm(protect = form.protect)
        backup = Backup.Working
        backupJob = viewModelScope.launch {
            core.backUpToGoogle(password)
                .onSuccess { backup = Backup.Done }
                .onFailure { backup = Backup.Failed(it.message ?: it.toString()) }
        }
    }

    private var owner: String? = null

    /** Another account's phrase state and backup must not show under this one. */
    fun attach(pubkey: String) {
        if (owner != null && owner != pubkey) reset()
        owner = pubkey
    }

    /** The You tab left the screen: the phrase hides and an unsent form empties, but a backup underway finishes. */
    fun leave() {
        hidePhrase()
        phraseMissing = false
        if (backup != Backup.Working) cancelBackup()
    }

    /** The account went: the phrase hides and a backup underway stops. */
    fun reset() {
        hidePhrase()
        phraseMissing = false
        cancelBackup()
    }
}
