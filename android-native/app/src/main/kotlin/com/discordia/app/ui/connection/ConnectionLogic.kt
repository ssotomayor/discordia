package com.discordia.app.ui.connection

import com.discordia.app.i18n.StringKey
import com.discordia.app.model.Seal

fun Seal.chip(): StringKey = when (this) {
    Seal.EndToEnd -> StringKey("end to end")
    Seal.InTransit -> StringKey("in transit")
    Seal.Local -> StringKey("stays local")
}

/** `ellipsize`: the middle goes, so the port stays. */
fun ellipsize(raw: String, max: Int): String {
    val points = raw.codePoints().toArray()
    if (points.size <= max) return raw
    val keep = (max - 1).coerceAtLeast(0) / 2
    val head = String(points, 0, keep)
    val tail = String(points, points.size - keep, keep)
    return "$head…$tail"
}
