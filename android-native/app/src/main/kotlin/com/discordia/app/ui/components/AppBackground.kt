package com.discordia.app.ui.components

import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.drawscope.DrawScope
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.unit.dp
import com.discordia.app.media.PictureSource
import com.discordia.app.model.Appearance
import com.discordia.app.theme.EmberColors
import com.discordia.app.theme.colorMix
import kotlin.math.cos
import kotlin.math.hypot
import kotlin.math.max
import kotlin.math.sin

/** `background_pattern_class`: the ids that draw a layer; anything else draws none. */
val PATTERNS = setOf("grid", "dots", "aurora", "mesh", "sunset")

/** `.app-bg-pattern` or `.app-bg-layer` under everything, in the root palette ([colors]). */
@Composable
fun AppBackground(appearance: Appearance, colors: EmberColors) {
    val picture = appearance.background
    if (picture != null) {
        Box(Modifier.fillMaxSize()) {
            Picture(PictureSource.Local(picture), null, Modifier.fillMaxSize(), contentScale = ContentScale.Crop)
            val scrim = appearance.backgroundDim.coerceIn(0, 95) / 100f
            Box(Modifier.fillMaxSize().background(Color.Black.copy(alpha = scrim)))
        }
        return
    }
    if (appearance.pattern !in PATTERNS) return
    Canvas(Modifier.fillMaxSize()) { drawPattern(appearance.pattern, colors) }
}

private fun DrawScope.drawPattern(pattern: String, colors: EmberColors) {
    drawRect(colors.bg)
    when (pattern) {
        "grid" -> {
            val step = 28.dp.toPx()
            val line = 1.dp.toPx()
            var y = 0f
            while (y < size.height) {
                drawRect(colors.edge, Offset(0f, y), size.copy(height = line))
                y += step
            }
            var x = 0f
            while (x < size.width) {
                drawRect(colors.edge, Offset(x, 0f), size.copy(width = line))
                x += step
            }
        }
        "dots" -> {
            val step = 22.dp.toPx()
            val radius = 1.4.dp.toPx()
            var y = step / 2
            while (y < size.height + step) {
                var x = step / 2
                while (x < size.width + step) {
                    drawCircle(colors.edge, radius, Offset(x, y))
                    x += step
                }
                y += step
            }
        }
        "aurora" -> {
            glow(0.25f, 0.30f, colorMix(colors.accent, 0.22f, Color.Transparent, 0f), 0.5f)
            glow(0.75f, 0.70f, colorMix(colors.violet, 0.18f, Color.Transparent, 0f), 0.5f)
        }
        "mesh" -> {
            glow(0.20f, 0.20f, colors.accentSoft, 0.45f)
            glow(0.85f, 0.80f, colorMix(colors.violet, 0.10f, Color.Transparent, 0f), 0.45f)
        }
        // The CSS also lists a radial glow, but under this opaque gradient, where it never shows.
        "sunset" -> {
            val angle = Math.toRadians(160.0)
            val dx = sin(angle).toFloat()
            val dy = -cos(angle).toFloat()
            val length = kotlin.math.abs(size.width * dx) + kotlin.math.abs(size.height * dy)
            val centre = Offset(size.width / 2, size.height / 2)
            val half = Offset(dx * length / 2, dy * length / 2)
            drawRect(
                Brush.linearGradient(
                    0f to colorMix(colors.accent, 0.12f, colors.bg, 0.88f),
                    0.6f to colors.bg,
                    start = centre - half,
                    end = centre + half,
                ),
            )
        }
    }
}

/** `radial-gradient(circle at x y, color, transparent stop)`: the ray runs to the farthest corner. */
private fun DrawScope.glow(fx: Float, fy: Float, color: Color, stop: Float) {
    val centre = Offset(size.width * fx, size.height * fy)
    val reach = max(
        max(hypot(centre.x, centre.y), hypot(size.width - centre.x, centre.y)),
        max(hypot(centre.x, size.height - centre.y), hypot(size.width - centre.x, size.height - centre.y)),
    )
    if (reach <= 0f) return
    drawRect(Brush.radialGradient(0f to color, stop to Color.Transparent, center = centre, radius = reach))
}
