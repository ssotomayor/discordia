package com.gromi.app.theme

import androidx.compose.material3.LocalContentColor
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.darkColorScheme
import androidx.compose.material3.lightColorScheme
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.Immutable
import androidx.compose.runtime.remember
import androidx.compose.runtime.staticCompositionLocalOf
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.unit.Density

val LocalGromi = staticCompositionLocalOf { GromiColors.Default }

/** The palette in effect: `Gromi.colors.accent` reads like `var(--accent)`. */
object Gromi {
    val colors: GromiColors
        @Composable get() = LocalGromi.current

    /** Whether the theme's ground is light, so a logo takes its plum colouring. */
    val light: Boolean
        @Composable get() = LocalLight.current
}

/** `ClientSettings`' emoji sizes, as percentages (`appearance.rs` `SizeKind`). */
@Immutable
data class UiSizes(val emojiPercent: Int = 100, val reactionPercent: Int = 100) {
    val emojiScale: Float get() = emojiPercent.coerceIn(50, 250) / 100f
    val reactionScale: Float get() = reactionPercent.coerceIn(50, 250) / 100f
}

val LocalUiSizes = staticCompositionLocalOf { UiSizes() }

/**
 * The app root's `theme_vars` and `accent_vars`: [accent] is the person's (`#rrggbb`), else the
 * theme's. Text scales with [textPercent] as `ui_size::text_css` does, and nothing else does.
 */
@Composable
fun GromiTheme(
    themeId: String = THEMES[0].id,
    accent: String? = null,
    textPercent: Int = 100,
    sizes: UiSizes = UiSizes(),
    content: @Composable () -> Unit,
) {
    val theme = themeOf(themeId)
    val colors = remember(theme, accent) {
        accent?.let(::parseHexColor)?.let(theme.colors::withAccent) ?: theme.colors
    }
    val density = LocalDensity.current
    val scale = textPercent.coerceIn(80, 140) / 100f
    val scaled = remember(density, scale) { Density(density.density, density.fontScale * scale) }
    CompositionLocalProvider(LocalDensity provides scaled, LocalUiSizes provides sizes) {
        PaletteTheme(colors, theme.light, content)
    }
}

/**
 * The nearer accent wins (trap 21): a guild's replaces the palette above it for [content] only,
 * and `null` inherits it untouched, as `workspace_accent_style` resets to `inherit`.
 */
@Composable
fun GuildAccent(accent: Color?, content: @Composable () -> Unit) {
    val above = LocalGromi.current
    val colors = remember(above, accent) { accent?.let(above::withAccent) ?: above }
    PaletteTheme(colors, LocalLight.current, content)
}

private val LocalLight = staticCompositionLocalOf { false }

/**
 * `shell_style`: a pattern or picture behind the app takes the ground off `--bg`, and a picture
 * also makes panels translucent; the root keeps the opaque ground for the layer to sit on.
 */
@Composable
fun ShellColors(pattern: Boolean, picture: Boolean, content: @Composable () -> Unit) {
    val above = LocalGromi.current
    val colors = remember(above, pattern, picture) {
        when {
            picture -> above.copy(bg = Color.Transparent, panel = colorMix(above.panelSolid, 0.66f, Color.Transparent, 0f))
            pattern -> above.copy(bg = Color.Transparent)
            else -> above
        }
    }
    PaletteTheme(colors, LocalLight.current, content)
}

@Composable
private fun PaletteTheme(colors: GromiColors, light: Boolean, content: @Composable () -> Unit) {
    val scheme = remember(colors, light) {
        (if (light) lightColorScheme() else darkColorScheme()).copy(
            primary = colors.accent,
            onPrimary = colors.onAccent,
            primaryContainer = colors.accentSoft,
            onPrimaryContainer = colors.accentStrong,
            secondary = colors.accentStrong,
            onSecondary = colors.onAccent,
            background = colors.bg,
            onBackground = colors.text,
            surface = colors.panelSolid,
            onSurface = colors.text,
            surfaceVariant = colors.panel2,
            onSurfaceVariant = colors.textMuted,
            surfaceContainer = colors.panel2,
            outline = colors.borderStrong,
            outlineVariant = colors.border,
            error = colors.danger,
            onError = colors.onAccent,
            scrim = Color.Black,
        )
    }
    CompositionLocalProvider(LocalGromi provides colors, LocalLight provides light) {
        MaterialTheme(colorScheme = scheme, typography = GromiTypography) {
            CompositionLocalProvider(LocalContentColor provides colors.text, content = content)
        }
    }
}
