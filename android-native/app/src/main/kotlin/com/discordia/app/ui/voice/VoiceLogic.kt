package com.discordia.app.ui.voice

import com.discordia.app.i18n.StringKey
import com.discordia.app.model.TrackStats
import com.discordia.app.model.VoicePhase
import com.discordia.app.model.VoiceSignal
import java.util.Locale

/** The theme colour a voice label is drawn in. */
enum class VoiceTone { Dim, Warn, Success, Danger }

/** `UserPanel`'s banner: the dot's colour and what it says, per phase. */
fun bannerPhase(phase: VoicePhase): Pair<StringKey, VoiceTone> = when (phase) {
    VoicePhase.Idle -> StringKey("voice idle") to VoiceTone.Dim
    VoicePhase.Connecting -> StringKey("Connecting…") to VoiceTone.Warn
    VoicePhase.Connected -> StringKey("voice connected") to VoiceTone.Success
    VoicePhase.Error -> StringKey("voice error") to VoiceTone.Danger
}

/** The banner shows from the first join until the call is left. */
fun showsBanner(phase: VoicePhase): Boolean = phase != VoicePhase.Idle

/** A translated line: a catalog key and its arguments. */
data class Line(val key: StringKey, val args: List<String> = emptyList())

/** `VoiceOccupant`'s `oncontextmenu`: never on myself. */
fun opensVoiceMenu(isSelf: Boolean): Boolean = !isSelf

enum class VoiceMenuItem { Volume, LocalMute, ViewProfile, Disconnect }

/** `VoiceMenuPopover`'s rows in order; the server re-checks the disconnect (trap 5). */
fun voiceMenuItems(canDisconnect: Boolean): List<VoiceMenuItem> = buildList {
    add(VoiceMenuItem.Volume)
    add(VoiceMenuItem.LocalMute)
    add(VoiceMenuItem.ViewProfile)
    if (canDisconnect) add(VoiceMenuItem.Disconnect)
}

/** The menu header's rating beside the name; nothing when the server reports none. */
fun healthLabel(signal: VoiceSignal?): Pair<StringKey, VoiceTone>? = when (signal) {
    VoiceSignal.Excellent -> StringKey("Excellent") to VoiceTone.Success
    VoiceSignal.Good -> StringKey("Good") to VoiceTone.Success
    VoiceSignal.Poor -> StringKey("Reduced") to VoiceTone.Warn
    VoiceSignal.Lost -> StringKey("Disrupted") to VoiceTone.Danger
    VoiceSignal.Unknown, null -> null
}

/** One figure in the menu's stats row; [warn] draws it in the warning colour. */
data class Stat(val line: Line, val warn: Boolean = false)

/** The menu's stats row under the header, as `VoiceMenuPopover` lays it out. */
fun menuStats(stats: TrackStats?, pingMs: Int?): List<Stat> {
    val ping = pingMs?.let { Stat(Line(StringKey("Your ping: {0}ms"), listOf(it.toString()))) }
    return when (stats) {
        is TrackStats.Inbound -> listOfNotNull(
            Stat(
                Line(StringKey("Loss: {0}%"), listOf(oneDecimal(stats.recentLossPct ?: stats.lossPct))),
                warn = (stats.recentLossPct ?: 0f) >= 1f,
            ),
            Stat(Line(StringKey("Jit: {0}ms"), listOf(noDecimals(stats.jitterMs)))),
            ping,
        )
        is TrackStats.Outbound -> listOfNotNull(
            stats.lossPct?.let { Stat(Line(StringKey("Loss: {0}%"), listOf(oneDecimal(it)))) }
                ?: Stat(Line(StringKey("Out: {0} kbps"), listOf((stats.bitrateKbps ?: 0).toString()))),
            Stat(Line(StringKey("{0} pkt/s"), listOf((stats.packetsPerSec ?: 0).toString()))),
            ping,
        )
        null -> emptyList()
    }
}

/** `occupant_diagnostics_tooltip`: what tapping the signal bars shows, line by line. */
fun occupantDiagnostics(signal: VoiceSignal?, stats: TrackStats?, pingMs: Int?, isSelf: Boolean): List<Line> {
    val rated = signal != null && signal != VoiceSignal.Unknown
    val lines = mutableListOf<Line>()
    lines += when (signal) {
        VoiceSignal.Excellent -> Line(StringKey("Connection: Excellent"))
        VoiceSignal.Good -> Line(StringKey("Connection: Good"))
        VoiceSignal.Poor -> Line(if (isSelf) StringKey("Connection: Reduced (your audio)") else StringKey("Connection: Reduced"))
        VoiceSignal.Lost -> Line(StringKey("Connection: Disrupted"))
        VoiceSignal.Unknown, null -> when {
            stats is TrackStats.Inbound && stats.recentLossPct?.let { it.isFinite() && it >= 0f && it < 100f } == true ->
                Line(StringKey("Connection: Receiving audio"))
            stats is TrackStats.Outbound && isSelf && (stats.packetsPerSec ?: 0) > 0 -> Line(StringKey("Connection: Sending audio"))
            else -> Line(StringKey("Connection: Unavailable"))
        }
    }
    if (!rated) lines += Line(StringKey("Quality rating: Not reported by server"))
    pingMs?.let { lines += Line(StringKey("Server ping: {0} ms"), listOf(it.toString())) }
    when (stats) {
        is TrackStats.Inbound -> {
            val recent = stats.recentLossPct
            lines += if (recent != null) {
                Line(StringKey("Loss: {0}% recent · {1}% total"), listOf(oneDecimal(recent), oneDecimal(stats.lossPct)))
            } else {
                Line(StringKey("Loss: {0}%"), listOf(oneDecimal(stats.lossPct)))
            }
            lines += Line(StringKey("Jitter: {0} ms"), listOf(noDecimals(stats.jitterMs)))
            if (stats.bufferMs > 0f) lines += Line(StringKey("Buffer delay: {0} ms"), listOf(noDecimals(stats.bufferMs)))
            stats.concealedPct?.takeIf { it >= 0.5f }?.let { lines += Line(StringKey("Concealed speech: {0}%"), listOf(oneDecimal(it))) }
        }
        is TrackStats.Outbound -> {
            stats.lossPct?.let { lines += Line(StringKey("Loss: {0}%"), listOf(oneDecimal(it))) }
            stats.bitrateKbps?.let { lines += Line(StringKey("Send: {0} / {1} kbps"), listOf(it.toString(), stats.targetKbps.toString())) }
            stats.packetsPerSec?.let { lines += Line(StringKey("Packets: {0}/s"), listOf(it.toString())) }
        }
        null -> Unit
    }
    return lines
}

fun oneDecimal(value: Float): String = String.format(Locale.ROOT, "%.1f", value)

fun noDecimals(value: Float): String = String.format(Locale.ROOT, "%.0f", value)
