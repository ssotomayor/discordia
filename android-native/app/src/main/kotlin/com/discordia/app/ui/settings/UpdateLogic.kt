package com.discordia.app.ui.settings

import com.discordia.app.i18n.StringKey
import com.discordia.app.model.UpdateCheck
import com.discordia.app.model.UpdatePhase
import com.discordia.app.model.UpdateState
import java.util.Locale

/** `UpdateStatusIcon`'s `kind`. */
enum class UpdateIcon { Available, Busy, Success, Error, Local }

/** `UpdatePanel`'s heading, as Android words it. */
fun updateTitle(state: UpdateState): StringKey = when (state.phase) {
    UpdatePhase.Downloading -> StringKey("Downloading update…")
    UpdatePhase.Ready -> StringKey("Ready to install")
    UpdatePhase.Leaving -> StringKey("Closing your session…")
    UpdatePhase.Installing -> StringKey("Installing update…")
    UpdatePhase.Finished -> StringKey("Update installed. Open Discordia to continue.")
    UpdatePhase.Failed -> StringKey("Update failed")
    UpdatePhase.Offered -> when {
        state.offered -> StringKey("A new version is available")
        state.check == UpdateCheck.Searching -> StringKey("Checking for updates…")
        state.check == UpdateCheck.Failed -> StringKey("Could not check for updates")
        state.check == UpdateCheck.Current -> StringKey("You're up to date")
        state.check == UpdateCheck.Local -> StringKey("Local build")
        else -> StringKey("Keep Discordia up to date")
    }
}

/** `UpdatePanel`'s line under the heading. */
fun updateDetail(state: UpdateState): StringKey = when (state.phase) {
    UpdatePhase.Ready -> StringKey("Android will ask you to confirm installation. Your account and settings are kept.")
    UpdatePhase.Downloading -> StringKey("You can keep using Discordia.")
    UpdatePhase.Leaving, UpdatePhase.Installing, UpdatePhase.Finished ->
        StringKey("Allow updates from Discordia if Android asks, then confirm installation.")
    UpdatePhase.Offered, UpdatePhase.Failed -> when {
        state.check == UpdateCheck.Local && !state.offered ->
            StringKey("This is a local build. Automatic updates are available in published releases.")
        state.offered -> StringKey("Download now and install when it suits you.")
        state.check == UpdateCheck.Current -> StringKey("You're using the latest available version.")
        state.check == UpdateCheck.Failed -> StringKey("Check your connection and try again.")
        else -> StringKey("Check for a new version whenever you want.")
    }
}

/** `kind`: an install error outranks the phase. */
fun updateIcon(state: UpdateState): UpdateIcon = when {
    state.installError != null -> UpdateIcon.Error
    state.phase == UpdatePhase.Failed -> UpdateIcon.Error
    state.phase == UpdatePhase.Downloading || state.phase == UpdatePhase.Leaving || state.phase == UpdatePhase.Installing -> UpdateIcon.Busy
    state.phase == UpdatePhase.Ready || state.phase == UpdatePhase.Finished -> UpdateIcon.Success
    state.offered -> UpdateIcon.Available
    state.check == UpdateCheck.Searching -> UpdateIcon.Busy
    state.check == UpdateCheck.Failed -> UpdateIcon.Error
    state.check == UpdateCheck.Current -> UpdateIcon.Success
    state.check == UpdateCheck.Local -> UpdateIcon.Local
    else -> UpdateIcon.Available
}

/** The primary button `dxf-update-actions` shows, if any. */
enum class UpdatePrimary { Install, Download }

/** The update card's actions; each list is only what is drawn. */
data class UpdateActions(
    val primary: UpdatePrimary?,
    val primaryEnabled: Boolean,
    val cancel: Boolean,
    val releaseNotes: Boolean,
    val callNote: Boolean,
    val checkEnabled: Boolean,
)

/** `State::can_check`. */
fun canCheck(state: UpdateState): Boolean =
    state.check != UpdateCheck.Searching &&
        (state.phase == UpdatePhase.Offered || state.phase == UpdatePhase.Failed || state.phase == UpdatePhase.Ready)

fun updateActions(state: UpdateState): UpdateActions {
    val primary = when {
        !state.offered -> null
        state.phase == UpdatePhase.Ready -> UpdatePrimary.Install
        (state.phase == UpdatePhase.Offered || state.phase == UpdatePhase.Failed) && state.downloadable -> UpdatePrimary.Download
        else -> null
    }
    val enabled = when (primary) {
        UpdatePrimary.Install -> !state.inCall
        UpdatePrimary.Download -> state.check != UpdateCheck.Searching
        null -> false
    }
    return UpdateActions(
        primary = primary,
        primaryEnabled = enabled,
        cancel = state.offered && state.phase == UpdatePhase.Downloading,
        releaseNotes = state.offered && state.releaseUrl != null,
        callNote = state.phase == UpdatePhase.Ready && state.inCall,
        checkEnabled = canCheck(state),
    )
}

/** The progress line: a percentage when the size is known, else what has arrived. */
fun downloadPercent(state: UpdateState): Int? = state.total?.takeIf { it > 0 }?.let { total -> (state.downloaded.coerceAtMost(total) * 100 / total).toInt() }

/** `update::mib`. */
fun mib(bytes: Long): String = String.format(Locale.ROOT, "%.1f MB", bytes / (1024.0 * 1024.0))

/** `UpdateBanner`'s heading, null when it is not shown; a phone-width banner hides the line under it. */
fun bannerTitle(state: UpdateState): StringKey? {
    if (!state.offered || state.dismissed) return null
    return when (state.phase) {
        UpdatePhase.Downloading -> StringKey("Downloading update…")
        UpdatePhase.Ready -> StringKey("Ready to install")
        UpdatePhase.Leaving, UpdatePhase.Installing, UpdatePhase.Finished -> StringKey("Updating Discordia…")
        UpdatePhase.Failed -> StringKey("Update failed")
        UpdatePhase.Offered -> StringKey("A new update is available")
    }
}
