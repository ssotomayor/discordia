package com.discordia.app.ui.home

import com.discordia.app.model.BackupSummary
import com.discordia.app.model.RelayCount

/** `RecoveryPhrase` hides the words by itself after this long. */
const val REVEAL_FOR_MILLIS = 60_000L

enum class Reveal { Hidden, Confirming, Shown }

/**
 * `RecoveryPhrase`: two presses to show, and a timer that hides it. [generation] moves on every
 * show and hide, so a timer from an earlier showing finds it changed and does nothing.
 */
data class RevealState(val reveal: Reveal = Reveal.Hidden, val generation: Int = 0) {
    fun ask() = copy(reveal = Reveal.Confirming)
    fun cancel() = copy(reveal = Reveal.Hidden)
    fun show() = RevealState(Reveal.Shown, generation + 1)
    fun hide() = RevealState(Reveal.Hidden, generation + 1)
    fun expire(shownAt: Int) = if (shownAt == generation) copy(reveal = Reveal.Hidden) else this
}

enum class RelayHealth { None, Some, All }

fun relayHealth(relays: RelayCount): RelayHealth = when {
    relays.up == 0 -> RelayHealth.None
    relays.up < relays.total -> RelayHealth.Some
    else -> RelayHealth.All
}

/** `trim_start_matches`: every leading scheme goes, as the tooltip's host lines show it. */
fun relayHost(url: String): String {
    var host = url
    while (host.startsWith("wss://")) host = host.removePrefix("wss://")
    while (host.startsWith("ws://")) host = host.removePrefix("ws://")
    return host
}

/** `identity_backup::MIN_PASSWORD_CHARS`, counted in characters as Rust counts `chars()`. */
const val MIN_BACKUP_PASSWORD_CHARS = 8

fun passwordAcceptable(password: String): Boolean =
    password.codePointCount(0, password.length) >= MIN_BACKUP_PASSWORD_CHARS

/** The Back up form: unchecked is the one-press path; checked needs a long enough password, typed twice. */
data class BackupForm(val protect: Boolean = false, val password: String = "", val confirm: String = "") {
    val mismatch: Boolean get() = protect && confirm.isNotEmpty() && password != confirm
    val tooShort: Boolean get() = protect && password.isNotEmpty() && !passwordAcceptable(password)
    val ready: Boolean get() = !protect || (passwordAcceptable(password) && password == confirm)
}

/** What `GoogleSignIn` does with the backups it found: one opens straight away, a choice or a password asks. */
sealed interface RestoreNext {
    data object Empty : RestoreNext
    data class Choose(val found: List<BackupSummary>) : RestoreNext
    data class Unlock(val backup: BackupSummary) : RestoreNext
    data class Open(val backup: BackupSummary) : RestoreNext
}

fun restoreNext(found: List<BackupSummary>): RestoreNext = when (found.size) {
    0 -> RestoreNext.Empty
    1 -> pickBackup(found[0])
    else -> RestoreNext.Choose(found.sortedBy { it.displayName.lowercase() })
}

fun pickBackup(backup: BackupSummary): RestoreNext =
    if (backup.protected) RestoreNext.Unlock(backup) else RestoreNext.Open(backup)
