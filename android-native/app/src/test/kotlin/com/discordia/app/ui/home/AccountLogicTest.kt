package com.discordia.app.ui.home

import com.discordia.app.model.BackupSummary
import com.discordia.app.model.RelayCount
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

class AccountLogicTest {
    @Test
    fun thePhraseTakesTwoPressesToShow() {
        val asked = RevealState().ask()
        assertEquals(Reveal.Confirming, asked.reveal)
        assertEquals(Reveal.Hidden, asked.cancel().reveal)
        assertEquals(Reveal.Shown, asked.show().reveal)
    }

    @Test
    fun theTimerOfTheShowingStillOnScreenHidesIt() {
        val shown = RevealState().ask().show()
        assertEquals(Reveal.Hidden, shown.expire(shown.generation).reveal)
    }

    /** Hide, then show again: the first minute's timer must not cut the second showing short. */
    @Test
    fun anEarlierShowingsTimerDoesNothing() {
        val first = RevealState().ask().show()
        val second = first.hide().ask().show()
        assertEquals(Reveal.Shown, second.expire(first.generation).reveal)
        assertEquals(Reveal.Hidden, second.expire(second.generation).reveal)
    }

    @Test
    fun aMinuteIsWhatTheDesktopWaits() = assertEquals(60_000L, REVEAL_FOR_MILLIS)

    @Test
    fun theRelayDotSaysHowManyAnswer() {
        assertEquals(RelayHealth.None, relayHealth(RelayCount(0, 4)))
        assertEquals(RelayHealth.Some, relayHealth(RelayCount(3, 4)))
        assertEquals(RelayHealth.All, relayHealth(RelayCount(4, 4)))
    }

    @Test
    fun aRelayIsNamedByItsHost() {
        assertEquals("relay.damus.io", relayHost("wss://relay.damus.io"))
        assertEquals("127.0.0.1:7777", relayHost("ws://127.0.0.1:7777"))
    }

    @Test
    fun aBackupPasswordIsCountedInCharacters() {
        assertFalse(passwordAcceptable("seven77"))
        assertTrue(passwordAcceptable("eight888"))
        assertTrue(passwordAcceptable("🔑🔑🔑🔑🔑🔑🔑🔑"))
        assertFalse(passwordAcceptable("🔑🔑🔑🔑"))
    }

    @Test
    fun theFormIsReadyUnprotectedOrWithAMatchingPassword() {
        assertTrue(BackupForm().ready)
        val short = BackupForm(protect = true, password = "short")
        assertTrue(short.tooShort)
        assertFalse(short.ready)
        val typo = BackupForm(protect = true, password = "correct horse", confirm = "correct horsf")
        assertTrue(typo.mismatch)
        assertFalse(typo.ready)
        assertFalse(BackupForm(protect = true, password = "correct horse").mismatch)
        assertTrue(BackupForm(protect = true, password = "correct horse", confirm = "correct horse").ready)
    }

    @Test
    fun oneBackupOpensAtOnceAndAChoiceOrAPasswordAsks() {
        val open = BackupSummary("a", "ana", protected = false)
        val locked = BackupSummary("b", "Bruno", protected = true)
        assertEquals(RestoreNext.Empty, restoreNext(emptyList()))
        assertEquals(RestoreNext.Open(open), restoreNext(listOf(open)))
        assertEquals(RestoreNext.Unlock(locked), restoreNext(listOf(locked)))
        assertEquals(RestoreNext.Choose(listOf(open, locked)), restoreNext(listOf(locked, open)))
    }
}
