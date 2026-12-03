package com.discordia.app.ui.appearance

import kotlin.math.abs
import kotlin.math.max
import kotlin.math.min
import kotlin.math.roundToInt

/** `accent_palette::Color`: hue in degrees, saturation and value 0–1. */
data class Hsv(val hue: Double, val saturation: Double, val value: Double) {
    /** `channels`. */
    fun channels(): IntArray {
        val chroma = value * saturation
        val x = chroma * (1.0 - abs(floorMod(hue / 60.0, 2.0) - 1.0))
        val (r, g, b) = when ((floorMod(hue, 360.0) / 60.0).toInt()) {
            0 -> Triple(chroma, x, 0.0)
            1 -> Triple(x, chroma, 0.0)
            2 -> Triple(0.0, chroma, x)
            3 -> Triple(0.0, x, chroma)
            4 -> Triple(x, 0.0, chroma)
            else -> Triple(chroma, 0.0, x)
        }
        return doubleArrayOf(r, g, b).map { ((it + value - chroma) * 255.0).roundToInt().coerceIn(0, 255) }.toIntArray()
    }

    fun hex(): String = channels().joinToString("", prefix = "#") { "%02x".format(it) }

    companion object {
        /** `Color::rgb`. */
        fun of(red: Int, green: Int, blue: Int): Hsv {
            val r = red / 255.0
            val g = green / 255.0
            val b = blue / 255.0
            val top = max(r, max(g, b))
            val bottom = min(r, min(g, b))
            val delta = top - bottom
            val hue = when {
                delta == 0.0 -> 0.0
                top == r -> 60.0 * floorMod((g - b) / delta, 6.0)
                top == g -> 60.0 * ((b - r) / delta + 2.0)
                else -> 60.0 * ((r - g) / delta + 4.0)
            }
            return Hsv(hue, if (top == 0.0) 0.0 else delta / top, top)
        }

        /** `Color::parse`: exactly `#` and six hex digits. */
        fun parse(raw: String): Hsv? {
            if (!raw.startsWith("#") || raw.length != 7) return null
            val digits = raw.substring(1)
            if (!digits.all { it in '0'..'9' || it in 'a'..'f' || it in 'A'..'F' }) return null
            val number = digits.toInt(16)
            return of(number shr 16 and 0xFF, number shr 8 and 0xFF, number and 0xFF)
        }

        /** The palette's starting colour when nothing is chosen. */
        val Default: Hsv = of(224, 160, 106)
    }
}

/** `rem_euclid`. */
private fun floorMod(value: Double, modulus: Double): Double = ((value % modulus) + modulus) % modulus

/**
 * `Palette`'s staged choice: [draft] null is "Theme default", and [hex] is the field as typed, which
 * may not parse. Nothing reaches the setting until Apply.
 */
data class AccentDraft(val color: Hsv, val hex: String, val draft: String?) {
    val valid: Boolean get() = draft == null || Hsv.parse(hex) != null

    fun canApply(initial: String?): Boolean = valid && draft != initial

    fun select(next: Hsv): AccentDraft = AccentDraft(next, next.hex(), next.hex())

    fun typed(value: String): AccentDraft {
        val parsed = Hsv.parse(value)
        return if (parsed != null) AccentDraft(parsed, value, parsed.hex()) else copy(hex = value, draft = value)
    }

    fun themeDefault(): AccentDraft = copy(draft = null)

    companion object {
        fun start(initial: String?): AccentDraft {
            val color = initial?.let(Hsv::parse) ?: Hsv.Default
            return AccentDraft(color, color.hex(), initial)
        }
    }
}
