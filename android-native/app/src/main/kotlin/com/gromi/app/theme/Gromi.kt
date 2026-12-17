package com.gromi.app.theme

import androidx.compose.runtime.Immutable
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.luminance

/** The CSS custom properties of `BASE_CSS` in `client/src/app.rs`, one property per variable. */
@Immutable
data class GromiColors(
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
    val mobileLine: Color get() = colorMix(border, 0.75f, text, 0.06f)

    val mobileMuted: Color get() = colorMix(textMuted, 0.8f, text, 0.2f)

    /** Text on a danger fill: dark where the theme's danger is light enough to carry it, else white. */
    val onDanger: Color get() = if (danger.luminance() > 0.2f) Color(0xFF121110) else Color.White

    /** `accent_vars` in `app.rs`: a chosen accent replaces all three accent variables. */
    fun withAccent(accent: Color): GromiColors = copy(
        accent = accent,
        accentStrong = accent,
        accentSoft = colorMix(accent, 0.14f, Color.Transparent, 0f),
        // A picked accent may be dark, where the theme's ink would vanish.
        onAccent = when {
            accent.luminance() <= 0.2f -> Color.White
            onAccent.luminance() > 0.5f -> Default.bg
            else -> onAccent
        },
    )

    companion object {
        /** Burrow: plum-black panels, cream text, bright wine accent. */
        val Default = GromiColors(
            bg = Color(0xFF1C1220),
            bgSolid = Color(0xFF1C1220),
            bg2 = Color(0xFF2A1D2F),
            panelSolid = Color(0xFF241828),
            panel = Color(0xFF241828),
            panel2 = Color(0xFF2C1E31),
            edge = Color(0xFF33243A),
            edgeStrong = Color(0xFF46334D),
            border = Color(0xFF3A2A40),
            borderStrong = Color(0xFF55405C),
            text = Color(0xFFFFF2DD),
            textMuted = Color(0xFFBBA8B8),
            textDim = Color(0xFFA48FA2),
            accent = Color(0xFFC4174E),
            accentSoft = Color(0xFFC4174E).copy(alpha = 0.16f),
            accentStrong = Color(0xFFF2809A),
            onAccent = Color(0xFFFFF2DD),
            up = Color(0xFF6FAE5E),
            success = Color(0xFF6FAE5E),
            violet = Color(0xFFC79BE8),
            amber = Color(0xFFF2C14E),
            warn = Color(0xFFF2C14E),
            danger = Color(0xFFFF8A7D),
        )

        /** Meadow: the logo's cream paper, plum text, the original wine as the accent. */
        val Meadow = GromiColors(
            bg = Color(0xFFFFF2DD),
            bgSolid = Color(0xFFFFF2DD),
            bg2 = Color(0xFFFFFFFF),
            panelSolid = Color(0xFFFFFFFF),
            panel = Color(0xFFFFFFFF),
            panel2 = Color(0xFFFFF8EC),
            edge = Color(0xFFF0DFC6),
            edgeStrong = Color(0xFFDDC9AE),
            border = Color(0xFFEAD9C0),
            borderStrong = Color(0xFFCBB497),
            text = Color(0xFF370D37),
            textMuted = Color(0xFF734F70),
            textDim = Color(0xFF7B5D77),
            accent = Color(0xFFA70638),
            accentSoft = Color(0xFFA70638).copy(alpha = 0.12f),
            accentStrong = Color(0xFF8A042E),
            onAccent = Color(0xFFFFF2DD),
            up = Color(0xFF357431),
            success = Color(0xFF357431),
            violet = Color(0xFF7B3FB8),
            amber = Color(0xFF8F5B00),
            warn = Color(0xFF8F5B00),
            danger = Color(0xFFB3261E),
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
