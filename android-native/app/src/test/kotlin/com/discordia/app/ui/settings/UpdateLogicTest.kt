package com.discordia.app.ui.settings

import com.discordia.app.model.UpdateCheck
import com.discordia.app.model.UpdatePhase
import com.discordia.app.model.UpdateState
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

class UpdateLogicTest {
    private val offered = UpdateState(
        installedVersion = "v0.1.0-pre.862",
        availableVersion = "v0.1.0-pre.901",
        releaseUrl = "https://github.com/ssotomayor/discordia/releases",
        downloadable = true,
    )

    /** `a_retained_offer_keeps_the_heading_and_icon_consistent_during_rechecks`. */
    @Test
    fun aRetainedOfferKeepsItsHeadingAndIconWhateverTheCheckSays() {
        for (check in UpdateCheck.entries) {
            val state = offered.copy(check = check)
            assertEquals(check.name, "A new version is available", updateTitle(state).source)
            assertEquals(check.name, UpdateIcon.Available, updateIcon(state))
        }
    }

    /** `checks_distinguish_local_current_and_failure_and_wait_for_downloads`. */
    @Test
    fun checksWaitForDownloadsAndInstalls() {
        for (phase in listOf(UpdatePhase.Downloading, UpdatePhase.Leaving, UpdatePhase.Installing, UpdatePhase.Finished)) {
            assertFalse(phase.name, canCheck(offered.copy(phase = phase)))
        }
        assertTrue(canCheck(offered.copy(phase = UpdatePhase.Ready)))
        assertFalse(canCheck(offered.copy(check = UpdateCheck.Searching)))
        assertTrue(canCheck(offered.copy(phase = UpdatePhase.Failed)))
        assertTrue(canCheck(UpdateState()))
    }

    @Test
    fun withoutAnOfferTheCheckSpeaks() {
        assertEquals("Local build", updateTitle(UpdateState(check = UpdateCheck.Local)).source)
        assertEquals(
            "This is a local build. Automatic updates are available in published releases.",
            updateDetail(UpdateState(check = UpdateCheck.Local)).source,
        )
        assertEquals(UpdateIcon.Local, updateIcon(UpdateState(check = UpdateCheck.Local)))
        assertEquals("You're up to date", updateTitle(UpdateState(check = UpdateCheck.Current)).source)
        assertEquals(UpdateIcon.Success, updateIcon(UpdateState(check = UpdateCheck.Current)))
        assertEquals("Could not check for updates", updateTitle(UpdateState(check = UpdateCheck.Failed)).source)
        assertEquals(UpdateIcon.Error, updateIcon(UpdateState(check = UpdateCheck.Failed)))
        assertEquals("Keep Discordia up to date", updateTitle(UpdateState()).source)
    }

    @Test
    fun androidWordsItsPhases() {
        assertEquals("Update installed. Open Discordia to continue.", updateTitle(offered.copy(phase = UpdatePhase.Finished)).source)
        assertEquals(
            "Android will ask you to confirm installation. Your account and settings are kept.",
            updateDetail(offered.copy(phase = UpdatePhase.Ready)).source,
        )
        assertEquals("Download now and install when it suits you.", updateDetail(offered).source)
        assertEquals(UpdateIcon.Error, updateIcon(offered.copy(phase = UpdatePhase.Ready, installError = "cancelled")))
        assertEquals(UpdateIcon.Busy, updateIcon(offered.copy(phase = UpdatePhase.Leaving)))
    }

    /** `downloads_do_not_install_and_restart_waits_for_calls_and_disconnect`, as far as the buttons go. */
    @Test
    fun theButtonsFollowThePhase() {
        val download = updateActions(offered)
        assertEquals(UpdatePrimary.Download, download.primary)
        assertTrue(download.primaryEnabled)
        assertFalse(updateActions(offered.copy(check = UpdateCheck.Searching)).primaryEnabled)
        assertFalse(updateActions(offered.copy(downloadable = false)).primary != null)
        val downloading = updateActions(offered.copy(phase = UpdatePhase.Downloading))
        assertNull(downloading.primary)
        assertTrue(downloading.cancel)
        val inCall = updateActions(offered.copy(phase = UpdatePhase.Ready, inCall = true))
        assertEquals(UpdatePrimary.Install, inCall.primary)
        assertFalse(inCall.primaryEnabled)
        assertTrue(inCall.callNote)
        assertTrue(updateActions(offered.copy(phase = UpdatePhase.Ready)).primaryEnabled)
        assertNull(updateActions(UpdateState()).primary)
    }

    @Test
    fun theBannerShowsAnOfferUntilDismissed() {
        assertNull(bannerTitle(UpdateState()))
        assertNull(bannerTitle(offered.copy(dismissed = true)))
        assertEquals("A new update is available", bannerTitle(offered)?.source)
        assertEquals("Updating Discordia…", bannerTitle(offered.copy(phase = UpdatePhase.Installing))?.source)
    }

    @Test
    fun progressIsAPercentageWhenTheSizeIsKnown() {
        assertEquals(50, downloadPercent(offered.copy(downloaded = 50, total = 100)))
        assertEquals(100, downloadPercent(offered.copy(downloaded = 150, total = 100)))
        assertNull(downloadPercent(offered.copy(downloaded = 50, total = null)))
        assertNull(downloadPercent(offered.copy(downloaded = 50, total = 0)))
        assertEquals("46.0 MB", mib(48_234_496))
    }
}
