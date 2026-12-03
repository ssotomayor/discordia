package com.discordia.app.ui.settings

import com.discordia.app.core.NotificationState
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

class SettingsLogicTest {
    private fun all(): Set<SettingsSection> =
        SettingsTab.entries.flatMap { tab -> AudioSection.entries.flatMap { androidSections(tab, it) } }.toSet()

    @Test
    fun generalHoldsLanguagePresenceNotificationsAndLevelOnly() {
        assertEquals(
            listOf(SettingsSection.Language, SettingsSection.MobilePresence, SettingsSection.Notifications, SettingsSection.Level),
            androidSections(SettingsTab.General, AudioSection.Microphone),
        )
    }

    /** Every `cfg!` that is false on Android: game activity, the tray, capture acceleration, the raw-mic bypass. */
    @Test
    fun desktopOnlySectionsNeverShow() {
        val shown = all()
        for (desktop in listOf(
            SettingsSection.GameActivity,
            SettingsSection.TrayNotifications,
            SettingsSection.ScreenCaptureAcceleration,
            SettingsSection.BypassSystemProcessing,
        )) {
            assertFalse(desktop.name, desktop in shown)
        }
    }

    @Test
    fun theOutputDeviceMovesToSound() {
        assertFalse(SettingsSection.OutputDevice in androidSections(SettingsTab.Audio, AudioSection.Microphone))
        assertEquals(
            listOf(SettingsSection.OutputDevice, SettingsSection.AppSounds),
            androidSections(SettingsTab.Audio, AudioSection.Sound),
        )
        assertTrue(SettingsSection.MicTest in androidSections(SettingsTab.Audio, AudioSection.Microphone))
    }

    @Test
    fun appSharesUpdatesAndDiagnostics() {
        assertEquals(SettingsTab.Updates, SettingsTab.Diagnostics.group())
        assertEquals(SettingsTab.Updates, SettingsTab.Updates.group())
        assertEquals(SettingsTab.Video, SettingsTab.Video.group())
        assertEquals(listOf(SettingsSection.ConnectionStats, SettingsSection.CallRecording), androidSections(SettingsTab.Diagnostics, AudioSection.Microphone))
    }

    @Test
    fun androidOffersThreeScreenPresetsAndFallsBackToBalanced() {
        assertEquals(listOf("720", "balanced", "crisp"), ANDROID_SCREEN_PRESETS.map { it.id })
        assertEquals("720", qualityForPlatform("720"))
        assertEquals("balanced", qualityForPlatform("smooth"))
        assertEquals("balanced", qualityForPlatform("4k"))
        assertEquals("balanced", qualityForPlatform("nonsense"))
    }

    @Test
    fun voiceBitrateIsOneOfThree() {
        assertEquals(24, normalizeVoiceBitrate(24))
        assertEquals(64, normalizeVoiceBitrate(64))
        assertEquals(48, normalizeVoiceBitrate(32))
        assertEquals(listOf(24, 48, 64), VOICE_BITRATES.map { it.first })
    }

    @Test
    fun notificationStatusSaysWhatTheDioxusPanelSays() {
        assertEquals("Checking…", NotificationStatus.Loading.label().source)
        assertEquals("Waiting for Android notification permission…", NotificationStatus.Known(NotificationState.Pending).label().source)
        assertEquals("Enabled", NotificationStatus.Known(NotificationState.Enabled).label().source)
        assertEquals("Disabled", NotificationStatus.Known(NotificationState.Blocked).label().source)
        assertEquals("Disabled", NotificationStatus.Unavailable.label().source)
        assertEquals("Disable notifications", notificationButton(NotificationStatus.Known(NotificationState.Enabled), busy = false).source)
        assertEquals("Enable notifications", notificationButton(NotificationStatus.Known(NotificationState.Blocked), busy = false).source)
        assertEquals("Checking…", notificationButton(NotificationStatus.Known(NotificationState.Enabled), busy = true).source)
    }
}
