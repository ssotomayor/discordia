package com.discordia.app.ui.home

import android.content.res.AssetManager
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.gestures.awaitEachGesture
import androidx.compose.foundation.gestures.awaitFirstDown
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableDoubleStateOf
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.setValue
import androidx.compose.runtime.withFrameNanos
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.CornerRadius
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Rect
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.drawscope.DrawScope
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.input.pointer.positionChange
import androidx.compose.ui.layout.onSizeChanged
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.text.TextMeasurer
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.drawText
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.rememberTextMeasurer
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.discordia.app.theme.Ember
import kotlin.math.floor
import kotlin.math.max
import kotlin.math.min
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext

private const val LAND_ASSET = "globe-land.bin"

/** `globe-land.bin` from `client/assets`, read once per process; empty when it cannot be. */
private object GlobeLand {
    @Volatile private var bytes: ByteArray? = null

    fun load(assets: AssetManager): ByteArray = bytes ?: runCatching {
        assets.open(LAND_ASSET).use { it.readBytes() }
    }.getOrDefault(ByteArray(0)).also { bytes = it }
}

/**
 * `Globe` for browsing: drag spins it, a tap on a pin picks that host, a picked host is turned to.
 * Hidden from TalkBack: the host list above it says the same, and is what a screen reader uses.
 */
@Composable
fun Globe(pins: List<GlobePin>, selected: String?, height: Dp, onPick: (String) -> Unit, modifier: Modifier = Modifier) {
    val colors = Ember.colors
    val screen = LocalDensity.current
    val assets = LocalContext.current.assets
    val measurer = rememberTextMeasurer()
    val motion = remember { GlobeMotion() }
    var frame by remember { mutableIntStateOf(0) }
    var wake by remember { mutableIntStateOf(0) }
    var radiusDp by remember { mutableDoubleStateOf(0.0) }
    val latestPins by rememberUpdatedState(pins)
    val pick by rememberUpdatedState(onPick)

    var dots by remember { mutableStateOf(emptyList<SpherePoint>()) }
    LaunchedEffect(radiusDp) {
        dots = if (radiusDp <= 0.0) emptyList() else withContext(Dispatchers.Default) { GlobeGeometry.dots(radiusDp, GlobeLand.load(assets)) }
    }

    LaunchedEffect(selected) {
        pins.firstOrNull { it.code == selected }?.let {
            motion.focus(it.focus)
            wake++
        }
    }
    // Frames only while something moves: on a phone an idle globe neither spins nor pulses.
    LaunchedEffect(wake) {
        while (true) {
            withFrameNanos { }
            val more = motion.step()
            frame++
            if (!more) break
        }
    }

    Canvas(
        modifier
            .fillMaxWidth()
            .height(height)
            .clearAndSetSemantics { }
            .onSizeChanged { radiusDp = max(20.0, min(it.width, it.height) / screen.density / 2.0 - 14.0) }
            .pointerInput(Unit) {
                awaitEachGesture {
                    val down = awaitFirstDown()
                    motion.press()
                    var last = down.position
                    while (true) {
                        val event = awaitPointerEvent()
                        val change = event.changes.firstOrNull { it.id == down.id } ?: break
                        if (!change.pressed) {
                            last = change.position
                            break
                        }
                        val delta = change.positionChange()
                        if (delta != Offset.Zero) {
                            change.consume()
                            val r = radiusDp * screen.density
                            motion.drag(delta.x.toDouble(), delta.y.toDouble(), r)
                            frame++
                        }
                        last = change.position
                    }
                    if (motion.release()) {
                        val r = radiusDp * screen.density
                        pinAt(latestPins, motion, size.width / 2.0, size.height / 2.0, r, last, 12.0 * screen.density)?.let { pick(it.code) }
                    }
                    wake++
                }
            },
    ) {
        // Reading the counter is what redraws a frame the motion moved.
        if (frame < 0 || radiusDp <= 0.0) return@Canvas
        val palette = GlobePalette(colors.text, colors.textDim, colors.textMuted, colors.accent, colors.panelSolid, colors.edgeStrong)
        drawGlobe(motion, dots, pins, selected, radiusDp * screen.density, screen.density, measurer, palette)
    }
}

private fun pinAt(pins: List<GlobePin>, motion: GlobeMotion, cx: Double, cy: Double, r: Double, at: Offset, reach: Double): GlobePin? {
    var best: GlobePin? = null
    var bestD = reach * reach
    for (pin in pins) {
        val p = GlobeGeometry.project(motion.yaw, motion.pitch, cx, cy, r, pin.point)
        if (p.z < 0) continue
        val dx = p.sx - at.x
        val dy = p.sy - at.y
        val d = dx * dx + dy * dy
        if (d < bestD) {
            bestD = d
            best = pin
        }
    }
    return best
}

/** `colors(g)`: the theme's tokens, read from Ember rather than computed style. */
private class GlobePalette(val text: Color, val dot: Color, val muted: Color, val accent: Color, val panel: Color, val edge: Color)

private fun DrawScope.drawGlobe(
    motion: GlobeMotion,
    dots: List<SpherePoint>,
    pins: List<GlobePin>,
    selected: String?,
    r: Double,
    px: Float,
    measurer: TextMeasurer,
    palette: GlobePalette,
) {
    val text = palette.text
    val dot = palette.dot
    val muted = palette.muted
    val accent = palette.accent
    val panel = palette.panel
    val edge = palette.edge
    val cx = size.width / 2.0
    val cy = size.height / 2.0
    val centre = Offset(cx.toFloat(), cy.toFloat())
    drawCircle(text, radius = (r + px).toFloat(), center = centre, alpha = 0.06f)
    drawCircle(edge, radius = (r + 4 * px).toFloat(), center = centre, alpha = 0.35f, style = Stroke(width = px))

    // Six depth buckets: one path each instead of one circle each.
    val buckets = Array(6) { Path() }
    val scale = max(0.8, r / px / 130.0)
    for (point in dots) {
        val p = GlobeGeometry.project(motion.yaw, motion.pitch, cx, cy, r, point)
        if (p.z <= 0) continue
        val bucket = min(5, floor(p.z * 6).toInt())
        val radius = ((0.9 + 0.9 * (bucket + 0.5) / 6) * scale * px).toFloat()
        buckets[bucket].addOval(Rect(Offset(p.sx.toFloat(), p.sy.toFloat()), radius))
    }
    buckets.forEachIndexed { b, path -> drawPath(path, dot, alpha = (0.18 + 0.62 * (b + 0.5) / 6).toFloat()) }

    var tip: Pair<String, Offset>? = null
    for (pin in pins) {
        val q = GlobeGeometry.project(motion.yaw, motion.pitch, cx, cy, r, pin.point)
        if (q.z < -0.08) continue
        val fade = if (q.z < 0) ((q.z + 0.08) / 0.08).toFloat() else 1f
        val isSelected = pin.code == selected
        val colour = if (pin.fresh) accent else muted
        val base = (if (isSelected) 5f else 3.5f) * px
        val at = Offset(q.sx.toFloat(), q.sy.toFloat())
        if (pin.fresh || isSelected) {
            drawCircle(colour, radius = base + 7 * px, center = at, alpha = fade * 0.225f, style = Stroke(width = 1.5f * px))
        }
        drawCircle(panel, radius = base + 2 * px, center = at, alpha = fade)
        drawCircle(colour, radius = base, center = at, alpha = fade)
        if (isSelected && q.z > 0) tip = pin.label to at
    }
    tip?.let { (label, at) -> drawTip(label, at, px, measurer, palette) }
}

private fun DrawScope.drawTip(label: String, at: Offset, px: Float, measurer: TextMeasurer, palette: GlobePalette) {
    val layout = measurer.measure(label, TextStyle(color = palette.text, fontSize = 11.sp, fontWeight = FontWeight.SemiBold), maxLines = 1)
    val w = layout.size.width + 14 * px
    val h = 20 * px
    val x = min(size.width - w - 2 * px, max(2 * px, at.x - w / 2))
    var y = at.y - 14 * px - h
    if (y < 2 * px) y = at.y + 14 * px
    val corner = CornerRadius(6 * px)
    drawRoundRect(palette.panel, topLeft = Offset(x, y), size = Size(w, h), cornerRadius = corner, alpha = 0.96f)
    drawRoundRect(palette.edge, topLeft = Offset(x, y), size = Size(w, h), cornerRadius = corner, style = Stroke(width = px))
    drawText(layout, topLeft = Offset(x + 7 * px, y + (h - layout.size.height) / 2))
}
