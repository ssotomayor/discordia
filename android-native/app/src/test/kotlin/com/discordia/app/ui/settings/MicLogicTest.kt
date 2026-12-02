package com.discordia.app.ui.settings

import com.discordia.app.model.MicConfig
import com.discordia.app.model.MicProfile
import com.discordia.app.model.MicStatus
import com.discordia.app.model.MicTest
import com.discordia.app.model.MicTestMode
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

class MicLogicTest {
    @Test
    fun theMeterIsSixtyDecibelsWide() {
        assertEquals(0, peakToMeterPct(0))
        assertEquals(0, peakToMeterPct(1))
        assertEquals(66, peakToMeterPct(100))
        assertEquals(100, peakToMeterPct(1000))
        assertEquals(1, meterPctToPeak(0))
        assertEquals(1000, meterPctToPeak(100))
        for (pct in 0..100) assertTrue(meterPctToPeak(pct) in 1..1000)
    }

    @Test
    fun sensitivityReadsInDecibels() {
        assertEquals("−∞", peakToDbLabel(0))
        assertEquals("-20 dB", peakToDbLabel(100))
        assertEquals("0 dB", peakToDbLabel(1000))
    }

    /** `analysis_rejection_keeps_adjustment_available_instead_of_device_remedy`. */
    @Test
    fun aFailedAdjustmentOffersNoRemedyButAMissingDeviceDoes() {
        assertNull(MicStatus.AdjustmentFailed.action())
        assertEquals("Check devices", MicStatus.Unavailable.action()?.source)
        assertEquals("Adjust volume", MicStatus.ZeroVolume.action()?.source)
        assertEquals(MicRemedy.Unmute, MicStatus.Deafened.remedy())
        assertEquals(MicRemedy.Volume, MicStatus.OutputHigh.remedy())
        assertEquals(MicRemedy.Input, MicStatus.InputHigh.remedy())
    }

    @Test
    fun toneFollowsTheStatus() {
        assertEquals(MicTone.Good, MicStatus.Good.tone())
        for (warning in listOf(MicStatus.InputHigh, MicStatus.OutputHigh, MicStatus.ZeroVolume, MicStatus.Unavailable, MicStatus.AdjustmentFailed)) {
            assertEquals(warning.name, MicTone.Warning, warning.tone())
        }
        assertEquals(MicTone.Neutral, MicStatus.Muted.tone())
        assertEquals("Level too high", MicStatus.InputHigh.title().source)
        assertEquals("Level too high", MicStatus.OutputHigh.title().source)
    }

    @Test
    fun theFifteenSecondsAreQuietNormalSoftQuiet() {
        assertEquals("Stay quiet while we measure the room.", calibrationInstruction(0).source)
        assertEquals("Read the text in your normal voice.", calibrationInstruction(1_500).source)
        assertEquals("Read the text in your normal voice.", calibrationInstruction(7_499).source)
        assertEquals("Read the same text softly, without whispering or moving away from the microphone.", calibrationInstruction(7_500).source)
        assertEquals("Stay quiet again.", calibrationInstruction(13_500).source)
        assertEquals("Stay quiet again.", calibrationInstruction(20_000).source)
        assertTrue(showsCalibrationText(13_499))
        assertFalse(showsCalibrationText(13_500))
        assertEquals(CALIBRATION_MS, calibrationElapsed(99_000))
    }

    @Test
    fun theMeterShowsWhatIsBeingHeard() {
        assertEquals(peakToMeterPct(500), meterLevel(MicTest(mode = MicTestMode.Record, recordingPeak = 500)))
        assertEquals(0, meterLevel(MicTest(mode = MicTestMode.Idle, callPeak = 500)))
        assertEquals(peakToMeterPct(300), meterLevel(MicTest(mode = MicTestMode.Monitor, monitorPeak = 300)))
        assertEquals(peakToMeterPct(400), meterLevel(MicTest(inCall = true, callPeak = 400, status = MicStatus.Good)))
        assertEquals(0, meterLevel(MicTest(inCall = true, callPeak = 400, status = MicStatus.Muted)))
        assertEquals(0, meterLevel(MicTest(mode = MicTestMode.Monitor, monitorPeak = 300, status = MicStatus.Unavailable)))
    }

    @Test
    fun pressesStepTheTestAsTheDioxusPanelDoes() {
        assertEquals(MicTestStep(MicTestMode.Monitor, true), testPressed(MicTestMode.Idle))
        assertEquals(MicTestStep(MicTestMode.Idle, true), testPressed(MicTestMode.Monitor))
        assertEquals(MicTestStep(MicTestMode.Record, true), adjustPressed())
        assertEquals(MicTestStep(MicTestMode.Before, false), listenPressed(MicTestMode.Ready, after = false))
        assertEquals(MicTestStep(MicTestMode.Ready, false), listenPressed(MicTestMode.Before, after = false))
        assertEquals(MicTestStep(MicTestMode.After, false), listenPressed(MicTestMode.Before, after = true))
        assertEquals(MicTestStep(MicTestMode.Idle, false), keepPressed())
        assertTrue(MicTestMode.Analyze.adjusting())
        assertFalse(MicTestMode.Monitor.adjusting())
    }

    @Test
    fun handMadeChangesLeaveThePreset() {
        val preset = MicConfig(profile = MicProfile.Balanced, gate = false)
        val detecting = preset.withVoiceDetection(true)
        assertTrue(detecting.gate)
        assertTrue(detecting.voiceDetection)
        assertEquals(MicProfile.Custom, detecting.profile)
        assertFalse(preset.withVoiceDetection(false).gate)
        val phones = preset.listeningWith(headphones = true)
        assertFalse(phones.echo)
        assertEquals(MicProfile.Custom, phones.profile)
        assertTrue(preset.listeningWith(headphones = false).echo)
    }
}
