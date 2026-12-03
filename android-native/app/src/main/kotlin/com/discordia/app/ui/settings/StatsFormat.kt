package com.discordia.app.ui.settings

import com.discordia.app.i18n.I18n
import com.discordia.app.model.ScreenStats
import com.discordia.app.model.TrackStats
import java.util.Locale

/** One figure of `ConnectionStats`: its text, and whether it is drawn as a warning. */
data class StatChip(val text: String, val warn: Boolean = false)

/** Rust's `{:.1}`, for every stat drawn with one decimal (the voice menu's too). */
fun oneDecimal(value: Double): String = String.format(Locale.ROOT, "%.1f", value)

/** Rust's `{:.0}`. */
fun wholeNumber(value: Double): String = String.format(Locale.ROOT, "%.0f", value)

/** `rate_or_dash`. */
fun rateOrDash(value: Int?, unit: String): String = if (value != null) "$value $unit" else "— $unit"

/** One voice's row after its name. */
fun trackChips(stats: TrackStats, i18n: I18n): List<StatChip> = when (stats) {
    is TrackStats.Unavailable -> listOf(StatChip(i18n.label("Audio statistics temporarily unavailable")))
    is TrackStats.Inbound -> listOf(
        StatChip(i18n.t("{0}% loss", stats.recentLossPct?.let(::oneDecimal) ?: "—"), warn = (stats.recentLossPct ?: 0.0) >= 1.0),
        StatChip(i18n.t("{0} discarded", stats.discardedPackets?.toString() ?: "—")),
        StatChip(i18n.t("{0}% concealed", stats.concealedPct?.let(::oneDecimal) ?: "—"), warn = (stats.concealedPct ?: 0.0) >= 1.0),
        StatChip(i18n.t("{0}ms jit", wholeNumber(stats.jitterMs))),
        StatChip(i18n.t("{0}ms buf", wholeNumber(stats.bufferMs))),
        StatChip(i18n.t("{0} conc", stats.concealmentEvents.toString())),
    )
    is TrackStats.Outbound -> listOfNotNull(
        stats.lossPct?.let { StatChip(i18n.t("{0}% loss", oneDecimal(it)), warn = it >= 1.0) },
        StatChip(rateOrDash(stats.bitrateKbps, "kbit/s out")),
        StatChip(rateOrDash(stats.packetsPerSec, "pkt/s")),
    )
}

/** `screen_stats::decoder_mode`, as a catalog key. */
fun decoderMode(implementation: String?): String {
    val name = implementation.orEmpty().trim().lowercase(Locale.ROOT)
    return when {
        listOf("d3d11videodecoder", "d3d12videodecoder", "vaapivideodecoder", "v4l2videodecoder").any { it in name } -> "GPU (hardware)"
        listOf("ffmpegvideodecoder", "openh264", "libvpx", "dav1d", "libaom").any { it in name } -> "CPU (software)"
        else -> "Not reported"
    }
}

/** What a screen share row says while it has no stats, by direction. */
fun screenWaiting(outbound: Boolean, nativeShare: Boolean): String = when {
    outbound && nativeShare -> "Waiting for native capture stats."
    !outbound -> "Waiting for a remote screen share."
    else -> "Waiting for a local WebView screen share."
}

private fun size(width: Int?, height: Int?) = if (width != null && height != null) "${width}x$height" else "—"

/** `ScreenShareStatsRow`'s figures, in its order. */
fun screenChips(stats: ScreenStats, i18n: I18n): List<String> {
    val notReported = i18n.label("not reported")
    val out = stats.outbound
    val chips = mutableListOf<String>()
    if (out) chips += i18n.t("capture {0} @ {1} fps", size(stats.captureWidth, stats.captureHeight), stats.captureFps?.let(::wholeNumber) ?: "—")
    stats.captureProcessingMs?.let { chips += i18n.t("capture processing {0} ms/frame", oneDecimal(it)) }
    stats.captureConversionMs?.let { chips += i18n.t("image conversion {0} ms/frame", oneDecimal(it)) }
    stats.captureCopyMs?.let { chips += i18n.t("image copy {0} ms/frame", oneDecimal(it)) }
    stats.encodeMs?.let { chips += i18n.t("encode {0} ms/frame", oneDecimal(it)) }
    stats.captureCallbacksFps?.let { chips += i18n.t("source callbacks {0} fps", oneDecimal(it)) }
    stats.capturePacedOut?.let { chips += i18n.t("capture pacing skipped {0} total", it.toString()) }
    stats.adapterDroppedFrames?.let { chips += i18n.t("WebRTC adapter dropped {0} total", it.toString()) }
    val encoded = size(stats.encodedWidth, stats.encodedHeight)
    val encodedFps = stats.encodedFps?.let(::wholeNumber) ?: "—"
    chips += if (out) i18n.t("encoded {0} @ {1} fps", encoded, encodedFps) else i18n.t("received {0} @ {1} fps", encoded, encodedFps)
    chips += stats.codec ?: "—"
    chips += rateOrDash(stats.bitrateKbps, if (out) i18n.label("kbit/s out") else i18n.label("kbit/s in"))
    stats.targetBitrateKbps?.let { chips += i18n.t("target {0} kbit/s", it.toString()) }
    val implementation = stats.codecImplementation ?: notReported
    chips += if (out) i18n.t("encoder {0}", implementation) else i18n.t("decoder {0}", implementation)
    if (!out) chips += i18n.t("Decoding: {0}", i18n.label(decoderMode(stats.codecImplementation)))
    val efficient = when (stats.powerEfficient) {
        true -> i18n.label("yes")
        false -> i18n.label("no")
        null -> notReported
    }
    chips += i18n.t("power-efficient {0}", efficient)
    if (out) chips += i18n.t("limit {0}", stats.qualityLimitationReason?.let(i18n::label) ?: notReported)
    val frames = stats.frames?.toString() ?: "—"
    chips += if (out) i18n.t("{0} frames encoded", frames) else i18n.t("{0} frames decoded", frames)
    val packets = stats.packets?.toString() ?: "—"
    val lost = stats.packetsLost?.toString() ?: "—"
    chips += if (out) i18n.t("{0} packets sent / {1} lost", packets, lost) else i18n.t("{0} packets received / {1} lost", packets, lost)
    stats.jitterMs?.let { chips += i18n.t("{0} ms jitter", oneDecimal(it)) }
    return chips
}

/** The receiver's measurements line, joined as `reception.join(" · ")`; empty draws nothing. */
fun receptionLine(stats: ScreenStats, i18n: I18n): String {
    val r = stats.reception ?: return ""
    return listOf(
        "decode {0} ms/frame" to r.decodeMs,
        "video dropped {0}%" to r.droppedPct,
        "display dropped {0}%" to r.renderDroppedPct,
        "recent video loss {0}%" to r.lossPct,
        "freezes {0}" to r.freezes,
        "frozen {0} ms" to r.frozenMs,
        "video buffer {0} ms" to r.bufferMs,
        "frame assembly {0} ms" to r.assemblyMs,
    ).mapNotNull { (label, value) -> value?.let { i18n.t(label, oneDecimal(it)) } }.joinToString(" · ")
}
