package com.discordia.app.ui.media

import org.junit.Assert.assertEquals
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

class StreamNoticeLogicTest {
    private val reasons = listOf(
        "receiver-network", "receiver-device", "receiver-output",
        "sender-network", "sender-device", "sender-capture", "sender-encoder", "sender-output", "sender-bitrate", "sender-voice",
        "local-network", "local-device", "local-capture", "local-encoder", "local-output", "local-bitrate", "local-voice",
        "waiting-video", "unstable",
    )

    @Test
    fun aLowBitrateIsToldOnlyWithDiagnosticsOpen() {
        assertEquals("", visibleHealthReason("sender-bitrate", diagnostics = false))
        assertEquals("", visibleHealthReason("local-bitrate", diagnostics = false))
        assertEquals("sender-bitrate", visibleHealthReason("sender-bitrate", diagnostics = true))
        assertEquals("receiver-network", visibleHealthReason("receiver-network", diagnostics = false))
    }

    @Test
    fun everyReasonHasAMessageAndACode() {
        for (reason in reasons) {
            assertNotNull(reason, healthMessage(reason))
            assertTrue(reason, healthCode(reason).isNotEmpty())
        }
        assertNull(healthMessage(""))
        assertEquals("", healthCode("something-new"))
    }

    @Test
    fun bothEndsOfALimitationShareItsCode() {
        assertEquals("TX-CAPTURE", healthCode("sender-capture"))
        assertEquals("TX-CAPTURE", healthCode("local-capture"))
        assertEquals("TX-VOICE", healthCode("local-voice"))
        assertEquals("RX-PLAYBACK", healthCode("receiver-device"))
        assertEquals("RX-STARTUP", healthCode("waiting-video"))
        assertEquals("STREAM-UNSTABLE", healthCode("unstable"))
    }

    @Test
    fun theQualityLineNamesWhichEndIsLimited() {
        assertEquals(
            "Quality limited by the broadcaster’s connection. Quality will recover automatically when possible.",
            qualityMessage("sender")?.source,
        )
        assertEquals(
            "Simulcast is sending you a lower resolution for your connection. Full quality will recover automatically when possible.",
            qualityMessage("receiver")?.source,
        )
        assertNull(qualityMessage(""))
    }
}
