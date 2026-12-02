package com.discordia.app.ui.settings

import com.discordia.app.i18n.I18n
import com.discordia.app.model.ScreenReception
import com.discordia.app.model.ScreenStats
import com.discordia.app.model.TrackStats
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

class StatsFormatTest {
    private val english = I18n.English

    @Test
    fun aMissingRateIsADash() {
        assertEquals("48 kbit/s out", rateOrDash(48, "kbit/s out"))
        assertEquals("— pkt/s", rateOrDash(null, "pkt/s"))
    }

    @Test
    fun recentLossOverOnePercentWarns() {
        val chips = trackChips(TrackStats.Inbound("ana", 0.4, 1.26, 3, null, 12.4, 72.6, 5), english)
        assertEquals(StatChip("1.3% loss", warn = true), chips[0])
        assertEquals("3 discarded", chips[1].text)
        assertEquals(StatChip("—% concealed", warn = false), chips[2])
        assertEquals("12ms jit", chips[3].text)
        assertEquals("73ms buf", chips[4].text)
        assertEquals("5 conc", chips[5].text)
    }

    @Test
    fun outboundLossShowsOnlyWhenReported() {
        val quiet = trackChips(TrackStats.Outbound("me", 64, 50, 64, null), english)
        assertEquals(listOf("64 kbit/s out", "50 pkt/s"), quiet.map { it.text })
        val lossy = trackChips(TrackStats.Outbound("me", null, null, 64, 2.0), english)
        assertTrue(lossy[0].warn)
        assertEquals("— kbit/s out", lossy[1].text)
        assertEquals("Audio statistics temporarily unavailable", trackChips(TrackStats.Unavailable("bo"), english).single().text)
    }

    /** `decoder_mode_keeps_ambiguous_and_missing_implementations_unknown`. */
    @Test
    fun theDecoderIsNamedOnlyWhenItSaysWhichKind() {
        assertEquals("GPU (hardware)", decoderMode("D3D11VideoDecoder"))
        assertEquals("CPU (software)", decoderMode(" libvpx "))
        assertEquals("Not reported", decoderMode("ExternalDecoder"))
        assertEquals("Not reported", decoderMode(null))
    }

    @Test
    fun aScreenRowListsCaptureOnlyWhenSending() {
        val sent = screenChips(ScreenStats(outbound = true, captureWidth = 1280, captureHeight = 720, captureFps = 30.0, codec = "H264"), english)
        assertEquals("capture 1280x720 @ 30 fps", sent[0])
        assertTrue("limit not reported" in sent)
        val received = screenChips(ScreenStats(outbound = false, encodedWidth = 1920, encodedHeight = 1080), english)
        assertFalse(received.any { it.startsWith("capture") })
        assertTrue("received 1920x1080 @ — fps" in received)
        assertTrue("Decoding: Not reported" in received)
    }

    @Test
    fun receptionJoinsWhatWasMeasured() {
        val stats = ScreenStats(outbound = false, reception = ScreenReception(decodeMs = 3.14, freezes = 0.0))
        assertEquals("decode 3.1 ms/frame · freezes 0.0", receptionLine(stats, english))
        assertEquals("", receptionLine(ScreenStats(outbound = false), english))
    }
}
