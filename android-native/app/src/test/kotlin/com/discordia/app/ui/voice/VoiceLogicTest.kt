package com.discordia.app.ui.voice

import com.discordia.app.i18n.I18n
import com.discordia.app.i18n.StringKey
import com.discordia.app.model.TrackStats
import com.discordia.app.model.VoicePhase
import com.discordia.app.model.VoiceSignal
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

class VoiceLogicTest {
    private fun text(lines: List<Line>): String =
        lines.joinToString("\n") { I18n.English.t(it.key, *it.args.toTypedArray()) }

    private fun inbound(loss: Double, recent: Double?, jitter: Double, buffer: Double, concealed: Double?) =
        TrackStats.Inbound("ana", loss, recent, discardedPackets = null, concealedPct = concealed, jitterMs = jitter, bufferMs = buffer, concealmentEvents = 0)

    private fun outbound(bitrate: Int?, packets: Int?, target: Int, loss: Double?) = TrackStats.Outbound("me", bitrate, packets, target, loss)

    @Test
    fun theBannerDotFollowsThePhase() {
        assertEquals(StringKey("voice idle") to VoiceTone.Dim, bannerPhase(VoicePhase.Idle))
        assertEquals(StringKey("Connecting…") to VoiceTone.Warn, bannerPhase(VoicePhase.Connecting))
        assertEquals(StringKey("voice connected") to VoiceTone.Success, bannerPhase(VoicePhase.Connected))
        assertEquals(StringKey("voice error") to VoiceTone.Danger, bannerPhase(VoicePhase.Error))
        assertFalse(showsBanner(VoicePhase.Idle))
        assertTrue(showsBanner(VoicePhase.Connecting))
        assertTrue(showsBanner(VoicePhase.Error))
    }

    @Test
    fun theMenuOpensOnOthersOnlyAndDisconnectNeedsItsPermission() {
        assertFalse(opensVoiceMenu(isSelf = true))
        assertTrue(opensVoiceMenu(isSelf = false))
        assertEquals(
            listOf(VoiceMenuItem.Volume, VoiceMenuItem.LocalMute, VoiceMenuItem.ViewProfile),
            voiceMenuItems(canDisconnect = false),
        )
        assertEquals(
            listOf(VoiceMenuItem.Volume, VoiceMenuItem.LocalMute, VoiceMenuItem.ViewProfile, VoiceMenuItem.Disconnect),
            voiceMenuItems(canDisconnect = true),
        )
    }

    @Test
    fun theHeaderRatesOnlyWhatTheServerReported() {
        assertEquals(StringKey("Reduced") to VoiceTone.Warn, healthLabel(VoiceSignal.Poor))
        assertEquals(StringKey("Disrupted") to VoiceTone.Danger, healthLabel(VoiceSignal.Lost))
        assertNull(healthLabel(VoiceSignal.Unknown))
        assertNull(healthLabel(null))
    }

    @Test
    fun theMenuStatsPreferRecentLossAndWarnFromOnePercent() {
        val stats = menuStats(inbound(1.5, 2.4, 24.0, 0.0, null), 32)
        assertEquals(listOf("Loss: 2.4%", "Jit: 24ms", "Your ping: 32ms"), stats.map { I18n.English.t(it.line.key, *it.line.args.toTypedArray()) })
        assertTrue(stats[0].warn)
        assertFalse(menuStats(inbound(1.5, null, 24.0, 0.0, null), null)[0].warn)
        val out = menuStats(outbound(null, null, 64, null), null)
        assertEquals(listOf("Out: 0 kbps", "0 pkt/s"), out.map { I18n.English.t(it.line.key, *it.line.args.toTypedArray()) })
        assertTrue(menuStats(null, 40).isEmpty())
    }

    @Test
    fun inboundStatsAreFormattedAsTheTooltipDid() {
        val text = text(occupantDiagnostics(VoiceSignal.Good, inbound(1.5, 0.8, 24.0, 12.0, 1.2), 32, isSelf = false))
        assertTrue(text.contains("Connection: Good"))
        assertTrue(text.contains("Server ping: 32 ms"))
        assertTrue(text.contains("Loss: 0.8% recent · 1.5% total"))
        assertTrue(text.contains("Jitter: 24 ms"))
        assertTrue(text.contains("Buffer delay: 12 ms"))
        assertTrue(text.contains("Concealed speech: 1.2%"))
    }

    @Test
    fun outboundStatsAreFormattedAsTheTooltipDid() {
        val text = text(occupantDiagnostics(VoiceSignal.Excellent, outbound(64, 50, 64, 0.0), 18, isSelf = true))
        assertTrue(text.contains("Connection: Excellent"))
        assertTrue(text.contains("Server ping: 18 ms"))
        assertTrue(text.contains("Loss: 0.0%"))
        assertTrue(text.contains("Send: 64 / 64 kbps"))
        assertTrue(text.contains("Packets: 50/s"))
    }

    @Test
    fun myOwnReducedConnectionSaysItIsMyAudio() {
        assertTrue(text(occupantDiagnostics(VoiceSignal.Poor, null, null, isSelf = true)).contains("Connection: Reduced (your audio)"))
    }

    @Test
    fun diagnosticsDoNotClaimHealthyQualityOrZeroLossWithoutFeedback() {
        val text = text(occupantDiagnostics(null, outbound(null, null, 64, null), null, isSelf = true))
        assertTrue(text.contains("Connection: Unavailable"))
        assertFalse(text.contains("Loss:"))
        assertFalse(text.contains("ping"))
    }

    @Test
    fun receivingAudioDoesNotRequireAServerQualityRating() {
        val stats = inbound(0.0, 0.0, 1.0, 32.0, 0.0)
        val text = text(occupantDiagnostics(VoiceSignal.Unknown, stats, 41, isSelf = false))
        assertTrue(text.contains("Connection: Receiving audio"))
        assertTrue(text.contains("Quality rating: Not reported by server"))
        assertTrue(text.contains("Loss: 0.0% recent"))
        assertFalse(text.contains("Connection: Unavailable"))
        val reported = text(occupantDiagnostics(VoiceSignal.Poor, stats, 41, isSelf = false))
        assertTrue(reported.contains("Connection: Reduced"))
        assertFalse(reported.contains("Receiving audio"))
        assertFalse(reported.contains("Not reported"))
    }

    @Test
    fun unavailableStatsShowNothingAndClaimNoConnection() {
        val unavailable = TrackStats.Unavailable("ana")
        assertTrue(menuStats(unavailable, 30).isEmpty())
        val text = text(occupantDiagnostics(null, unavailable, 30, isSelf = false))
        assertTrue(text.contains("Connection: Unavailable"))
        assertTrue(text.contains("Server ping: 30 ms"))
        assertFalse(text.contains("Loss:"))
    }

    @Test
    fun cumulativeCountersAndServerPingDoNotProveCurrentReception() {
        for (recent in listOf(null, Double.NaN, -1.0, 100.0, 101.0)) {
            assertTrue(text(occupantDiagnostics(null, inbound(0.0, recent, 1.0, 32.0, null), 41, isSelf = false)).contains("Connection: Unavailable"))
        }
    }

    @Test
    fun sendingAudioDoesNotClaimADeliveryOrQualityRating() {
        for (packets in listOf(null, 0, 50)) {
            val text = text(occupantDiagnostics(null, outbound(64, packets, 64, null), 41, isSelf = true))
            assertTrue(text.contains(if (packets == 50) "Connection: Sending audio" else "Connection: Unavailable"))
            assertTrue(text.contains("Quality rating: Not reported by server"))
            assertFalse(text.contains("Connection: Good"))
            assertFalse(text.contains("Connection: Excellent"))
            assertFalse(text.contains("Loss:"))
        }
    }
}
