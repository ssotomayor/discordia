package com.discordia.app.ui.settings

import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.lifecycle.SavedStateHandle
import androidx.lifecycle.ViewModel
import androidx.lifecycle.viewModelScope
import com.discordia.app.core.Core
import com.discordia.app.core.NotificationState
import com.discordia.app.core.Platform
import com.discordia.app.model.PushPreferences
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.Job
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch
import kotlinx.coroutines.withTimeoutOrNull

/**
 * The settings dialog's state beyond `ClientSettings`: the tab, the notification permission's
 * round trip, the push toggles' optimistic flips and the call recorder's folder.
 */
class SettingsViewModel(val core: Core, val platform: Platform, private val saved: SavedStateHandle) : ViewModel() {

    /** Kept while the dialog is closed, as the Dioxus dialog's signal is; it opens on General. */
    var tab by mutableStateOf(saved[TAB] ?: SettingsTab.General)
        private set

    fun showTab(next: SettingsTab) {
        tab = next
        saved[TAB] = next
    }

    var audio by mutableStateOf(saved[AUDIO] ?: AudioSection.Microphone)
        private set

    fun showAudio(section: AudioSection) {
        audio = section
        saved[AUDIO] = section
    }

    // Notifications (`dm_notifications::NotificationSettings`).

    var notifications by mutableStateOf<NotificationStatus>(NotificationStatus.Loading)
        private set
    var notificationsBusy by mutableStateOf(false)
        private set
    var push by mutableStateOf(PushPreferences())
        private set
    var pushFailed by mutableStateOf(false)
        private set
    val pushAvailable: Boolean = platform.pushAvailable()
    private var pending: Job? = null

    /** Read when the General tab opens, as the Dioxus panel reads on mount. */
    fun readNotifications() {
        if (notificationsBusy) return
        notifications = runCatching { NotificationStatus.Known(platform.notificationState()) }.getOrElse { NotificationStatus.Unavailable }
        viewModelScope.launch { push = core.pushPreferences() }
    }

    /** Asks Android, then waits out a pending permission prompt for up to 90 s as the Dioxus panel does. */
    fun toggleNotifications() {
        if (notificationsBusy || notifications == NotificationStatus.Loading) return
        val enable = !notifications.enabled()
        notificationsBusy = true
        notifications = NotificationStatus.Updating
        pending = viewModelScope.launch {
            val result = withTimeoutOrNull(PERMISSION_WAIT) {
                try {
                    var state = platform.enableNotifications(enable)
                    while (state == NotificationState.Pending) {
                        notifications = NotificationStatus.Known(state)
                        delay(PENDING_POLL)
                        state = platform.notificationState()
                    }
                    NotificationStatus.Known(state)
                } catch (error: CancellationException) {
                    throw error
                } catch (_: Exception) {
                    NotificationStatus.Unavailable
                }
            }
            notifications = result ?: NotificationStatus.Unavailable
            notificationsBusy = false
        }
    }

    /** `flip`: the box changes at once, and goes back to what was saved if saving failed. */
    fun flipPush(dms: Boolean, on: Boolean) {
        push = if (dms) push.copy(dms = on) else push.copy(mentions = on)
        pushFailed = false
        viewModelScope.launch {
            val result = if (dms) core.setDmAlerts(on) else core.setMentionAlerts(on)
            if (result.isFailure) {
                push = core.pushPreferences()
                pushFailed = true
            }
        }
    }

    // Call recording (`settings_dialog::CallRecording`): never saved.

    var recordingFolder by mutableStateOf(core.callRecordingFolder())
        private set
    var recordingError by mutableStateOf<String?>(null)
        private set

    fun setRecording(on: Boolean) {
        if (on) {
            core.startCallRecording()
                .onSuccess {
                    recordingFolder = it
                    recordingError = null
                }
                .onFailure { recordingError = it.message }
        } else {
            core.stopCallRecording()
            recordingFolder = null
        }
    }

    fun openRecordingFolder() {
        core.openCallRecordingFolder().onFailure { recordingError = it.message }
    }

    /** Not saved: the stats poll only while someone looks (`show_stats`). */
    var showStats by mutableStateOf(false)
        private set

    fun toggleStats(on: Boolean) {
        showStats = on
        core.setStatsPolling(on)
    }

    override fun onCleared() {
        pending?.cancel()
        if (showStats) core.setStatsPolling(false)
    }

    private companion object {
        const val TAB = "settings.tab"
        const val AUDIO = "settings.audio"
        const val PERMISSION_WAIT = 90_000L
        const val PENDING_POLL = 500L
    }
}
