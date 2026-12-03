package com.discordia.app.ui.call

import com.discordia.app.i18n.StringKey
import com.discordia.app.model.CallPhase
import com.discordia.app.model.MyVoice
import com.discordia.app.model.VoicePhase
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

class CallLogicTest {
    @Test
    fun eachPhaseHasTheDesktopsLabel() {
        assertEquals(
            listOf("Incoming voice call", "Leaving voice channel…", "Calling…", "Connecting…", "Voice call connected", "Reconnecting…"),
            CallPhase.entries.map { phaseLabel(it).source },
        )
    }

    @Test
    fun anIncomingCallWarnsWhenAnsweringEndsAGuildCall() {
        assertEquals(StringKey("Accepting leaves your voice channel and stops its camera and screen share."), phaseHint(CallPhase.Incoming, guildBusy = true))
        assertEquals(StringKey("Your microphone stays off until you accept."), phaseHint(CallPhase.Incoming, guildBusy = false))
        assertEquals(StringKey("Only you and this contact can hear this call."), phaseHint(CallPhase.Connected, guildBusy = true))
    }

    @Test
    fun theStripeIsGreenWhenConnectedAndAmberWhileReconnecting() {
        assertEquals(CallTone.Success, statusTone(CallPhase.Connected))
        assertEquals(CallTone.Warn, statusTone(CallPhase.Reconnecting))
        assertEquals(CallTone.Accent, statusTone(CallPhase.Ringing))
    }

    @Test
    fun theButtonsFollowThePhase() {
        assertEquals(CallControls.AnswerOrDecline, controlsFor(CallPhase.Incoming))
        assertEquals(CallControls.EndOnly, controlsFor(CallPhase.Switching))
        for (phase in listOf(CallPhase.Ringing, CallPhase.Connecting, CallPhase.Connected, CallPhase.Reconnecting)) {
            assertEquals(CallControls.Full, controlsFor(phase))
            assertTrue(showsVolumes(phase))
        }
        assertFalse(showsVolumes(CallPhase.Incoming))
        assertFalse(showsVolumes(CallPhase.Switching))
        assertEquals(StringKey("Cancel"), hangUpLabel(CallPhase.Ringing))
        assertEquals(StringKey("End call"), hangUpLabel(CallPhase.Connected))
    }

    @Test
    fun aGuildCallBlocksANewOne() {
        assertFalse(callBlocked(inCall = false, MyVoice()))
        assertTrue(callBlocked(inCall = true, MyVoice()))
        assertTrue(callBlocked(inCall = false, MyVoice(phase = VoicePhase.Connecting)))
        assertTrue(callBlocked(inCall = false, MyVoice(channelId = "g/voice")))
        assertFalse(guildBusy(MyVoice(phase = VoicePhase.Error)))
    }

    @Test
    fun theTimerCountsFromTheConnection() {
        assertEquals("0:00", elapsed(1_000, 1_999))
        assertEquals("1:05", elapsed(0, 65_000))
        assertEquals("1:00:01", elapsed(0, 3_601_000))
        assertEquals("0:00", elapsed(5_000, 1_000))
    }

    @Test
    fun theSlidersMoveInFivesUpToTwoHundred() {
        assertEquals(100, snapVolume(101.9f))
        assertEquals(105, snapVolume(103f))
        assertEquals(200, snapVolume(250f))
        assertEquals(0, snapVolume(-3f))
    }
}
