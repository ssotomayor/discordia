package com.discordia.app.theme

import androidx.compose.runtime.Immutable
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.luminance

/** The CSS custom properties of `BASE_CSS` in `client/src/app.rs`, one property per variable. */
@Immutable
data class EmberColors(
    val bg: Color,
    /** [bg] before a pattern or picture took the ground: what covers a screen must stay opaque. */
    val bgSolid: Color,
    val bg2: Color,
    val panelSolid: Color,
    val panel: Color,
    val panel2: Color,
    val edge: Color,
    val edgeStrong: Color,
    val border: Color,
    val borderStrong: Color,
    val text: Color,
    val textMuted: Color,
    val textDim: Color,
    val accent: Color,
    val accentSoft: Color,
    val accentStrong: Color,
    /** Text and icons drawn on an accent fill. */
    val onAccent: Color,
    val up: Color,
    val success: Color,
    val violet: Color,
    val amber: Color,
    val warn: Color,
    val danger: Color,
) {
    /** `mobile.css`: `--mobile-line`. */
    val mobileLine: Color get() = colorMix(border, 0.75f, text, 0.06f)

    /** `mobile.css`: `--mobile-muted`. */
    val mobileMuted: Color get() = colorMix(textMuted, 0.8f, text, 0.2f)

    /** Text on a danger fill: dark where the theme's danger is light enough to carry it, else white. */
    val onDanger: Color get() = if (danger.luminance() > 0.2f) Color(0xFF121110) else Color.White

    /** `accent_vars` in `app.rs`: a chosen accent replaces all three accent variables. */
    fun withAccent(accent: Color): EmberColors = copy(
        accent = accent,
        accentStrong = accent,
        accentSoft = colorMix(accent, 0.14f, Color.Transparent, 0f),
        // A picked accent may be dark, where the theme's ink would vanish.
        onAccent = when {
            accent.luminance() <= 0.2f -> Color.White
            onAccent.luminance() > 0.5f -> Default.onAccent
            else -> onAccent
        },
    )

    companion object {
        val Default = EmberColors(
            bg = Color(0xFF121110),
            bgSolid = Color(0xFF121110),
            bg2 = Color(0xFF1E1B17),
            panelSolid = Color(0xFF17150F),
            panel = Color(0xFF17150F),
            panel2 = Color(0xFF1B1813),
            edge = Color(0xFF262219),
            edgeStrong = Color(0xFF322C24),
            border = Color(0xFF2A2621),
            borderStrong = Color(0xFF3A342B),
            text = Color(0xFFF2ECE3),
            textMuted = Color(0xFF9A9287),
            textDim = Color(0xFF857D72),
            accent = Color(0xFFE8933A),
            accentSoft = Color(0xFFE8933A).copy(alpha = 0.16f),
            accentStrong = Color(0xFFF5AB5C),
            onAccent = Color(0xFF121110),
            up = Color(0xFF6DBF6A),
            success = Color(0xFF6DBF6A),
            violet = Color(0xFFB98CFF),
            amber = Color(0xFFFFC46B),
            warn = Color(0xFFFFC46B),
            danger = Color(0xFFE8776A),
        )
    }
}

/**
 * CSS `color-mix(in srgb, a p%, b q%)`: premultiplied, and a total under 100% leaves the
 * rest transparent, which is how `color-mix(… x 14%, transparent)` fades a colour.
 */
fun colorMix(a: Color, p: Float, b: Color, q: Float): Color {
    val total = p + q
    if (total <= 0f) return Color.Transparent
    val wa = p / total
    val wb = q / total
    val alpha = a.alpha * wa + b.alpha * wb
    if (alpha <= 0f) return Color.Transparent
    fun channel(x: Float, y: Float) = (x * a.alpha * wa + y * b.alpha * wb) / alpha
    return Color(
        red = channel(a.red, b.red),
        green = channel(a.green, b.green),
        blue = channel(a.blue, b.blue),
        alpha = alpha * total.coerceAtMost(1f),
    )
}

/** `stream-viewer.css`: what is laid over video keeps its own light-on-dark palette on every theme. */
object OverVideo {
    val text = Color(0xFFF5F6F8)
    val dim = Color(0xFFC2C8D2)
    val shade = Color(0xE005080D)
}
