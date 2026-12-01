package com.discordia.app.theme

import androidx.compose.material3.LocalContentColor
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.darkColorScheme
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.remember
import androidx.compose.runtime.staticCompositionLocalOf
import androidx.compose.ui.graphics.Color

val LocalEmber = staticCompositionLocalOf { EmberColors.Default }

/** The palette in effect: `Ember.colors.accent` reads like `var(--accent)`. */
object Ember {
    val colors: EmberColors
        @Composable get() = LocalEmber.current
}

/** [accent] is the person's chosen accent, or a guild's (trap 21); `null` keeps the theme's. */
@Composable
fun DiscordiaTheme(accent: Color? = null, content: @Composable () -> Unit) {
    val colors = remember(accent) { accent?.let(EmberColors.Default::withAccent) ?: EmberColors.Default }
    EmberTheme(colors, content)
}

/**
 * The nearer accent wins (trap 21): a guild's replaces the palette above it for [content] only,
 * and `null` inherits it untouched, as `workspace_accent_style` resets to `inherit`.
 */
@Composable
fun GuildAccent(accent: Color?, content: @Composable () -> Unit) {
    val above = LocalEmber.current
    val colors = remember(above, accent) { accent?.let(above::withAccent) ?: above }
    EmberTheme(colors, content)
}

@Composable
private fun EmberTheme(colors: EmberColors, content: @Composable () -> Unit) {
    val scheme = remember(colors) {
        darkColorScheme(
            primary = colors.accent,
            onPrimary = Color(0xFF1A1206),
            primaryContainer = colors.accentSoft,
            onPrimaryContainer = colors.accentStrong,
            secondary = colors.accentStrong,
            onSecondary = Color(0xFF1A1206),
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
            onError = Color(0xFF1A1206),
            scrim = Color.Black,
        )
    }
    CompositionLocalProvider(LocalEmber provides colors) {
        MaterialTheme(colorScheme = scheme, typography = EmberTypography) {
            CompositionLocalProvider(LocalContentColor provides colors.text, content = content)
        }
    }
}
