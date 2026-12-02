package com.discordia.app.ui.settings

import com.discordia.app.core.NotificationState
import com.discordia.app.i18n.StringKey

/** What a tab can hold, named after the Dioxus component or block that draws it. */
enum class SettingsSection {
    Language, MobilePresence, Notifications, Level, GameActivity, TrayNotifications,
    MicDevices, OutputDevice, VoiceProfile, MicTest, MicVolume, VoiceQuality, AdvancedVoice, BypassSystemProcessing, AppSounds,
    Camera, ScreenShare, ScreenCaptureAcceleration, AdaptiveQuality,
    Updates, ConnectionStats, CallRecording,
}

/**
 * `SettingsDialog` on Android: each `cfg!`/`cfg(` gate evaluated for `target_os = "android"`. The
 * output device moves from Microphone to Sound; game activity, the tray, capture acceleration and
 * the raw-mic bypass are desktop's (`rawmic::supported` is Windows only).
 */
fun androidSections(tab: SettingsTab, audio: AudioSection): List<SettingsSection> = when (tab) {
    SettingsTab.General -> listOf(
        SettingsSection.Language,
        SettingsSection.MobilePresence,
        SettingsSection.Notifications,
        SettingsSection.Level,
    )
    SettingsTab.Audio -> when (audio) {
        AudioSection.Microphone -> listOf(
            SettingsSection.MicDevices,
            SettingsSection.VoiceProfile,
            SettingsSection.MicTest,
            SettingsSection.MicVolume,
            SettingsSection.VoiceQuality,
            SettingsSection.AdvancedVoice,
        )
        AudioSection.Sound -> listOf(SettingsSection.OutputDevice, SettingsSection.AppSounds)
    }
    SettingsTab.Video -> listOf(SettingsSection.Camera, SettingsSection.ScreenShare, SettingsSection.AdaptiveQuality)
    SettingsTab.Updates -> listOf(SettingsSection.Updates)
    SettingsTab.Diagnostics -> listOf(SettingsSection.ConnectionStats, SettingsSection.CallRecording)
}

/** `screenshare::QUALITY_PRESETS`: id, label, hint. */
class ScreenPreset(val id: String, val label: StringKey, val hint: StringKey)

val QUALITY_PRESETS = listOf(
    ScreenPreset("720", StringKey("720p — 30 FPS"), StringKey("Lower upload and processing requirements")),
    ScreenPreset("4k", StringKey("4K — 2160p30"), StringKey("Maximum detail; needs very strong upload")),
    ScreenPreset("smooth", StringKey("Smooth — 1080p60"), StringKey("Video and animation: stays fluid, softens when busy")),
    ScreenPreset("balanced", StringKey("Balanced — 1080p30"), StringKey("Good default for most sharing")),
    ScreenPreset("crisp", StringKey("Crisp — 1080p15"), StringKey("Sharpest text; drops frames when the screen is busy")),
    ScreenPreset("ultra", StringKey("Ultra — 1440p60"), StringKey("High detail; needs strong upload")),
)

/** `screen_quality_supported` on Android. */
fun screenQualitySupported(id: String): Boolean = id == "720" || id == "balanced" || id == "crisp"

val ANDROID_SCREEN_PRESETS = QUALITY_PRESETS.filter { screenQualitySupported(it.id) }

/** `quality_for_platform`. */
fun qualityForPlatform(saved: String): String = if (screenQualitySupported(saved)) saved else "balanced"

/** `VoiceQualitySettings`' options, kbit/s to label. */
val VOICE_BITRATES = listOf(
    24 to StringKey("Standard — 24 kbit/s"),
    48 to StringKey("High — 48 kbit/s"),
    64 to StringKey("Maximum — 64 kbit/s"),
)

/** `normalize_voice_bitrate`. */
fun normalizeVoiceBitrate(kbps: Int): Int = if (kbps == 24 || kbps == 64) kbps else 48

/** `NotificationSettings`' status, which is [Loading] until the platform answers and [Unavailable] when it threw. */
sealed interface NotificationStatus {
    data object Loading : NotificationStatus
    data object Updating : NotificationStatus
    data object Unavailable : NotificationStatus
    data class Known(val state: NotificationState) : NotificationStatus
}

fun NotificationStatus.enabled(): Boolean = this == NotificationStatus.Known(NotificationState.Enabled)

/** `status_label`. */
fun NotificationStatus.label(): StringKey = when (this) {
    NotificationStatus.Loading, NotificationStatus.Updating -> StringKey("Checking…")
    NotificationStatus.Known(NotificationState.Pending) -> StringKey("Waiting for Android notification permission…")
    NotificationStatus.Known(NotificationState.Enabled) -> StringKey("Enabled")
    else -> StringKey("Disabled")
}

/** The button under the status: what pressing it does next. */
fun notificationButton(status: NotificationStatus, busy: Boolean): StringKey = when {
    busy -> StringKey("Checking…")
    status.enabled() -> StringKey("Disable notifications")
    else -> StringKey("Enable notifications")
}

/** `description`: with push, alerts reach a closed app. */
fun notificationDescription(push: Boolean): StringKey = if (push) {
    StringKey("Notify about new private messages and mentions, even when Discordia is closed. Some phones delay alerts for apps in the background.")
} else {
    StringKey("Notify about new private messages while Discordia is running. Notifications may stop if Android closes the app.")
}
