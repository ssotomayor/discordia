package com.discordia.app.ui.connection

import com.discordia.app.ui.components.CoversChrome
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.safeDrawing
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.windowInsetsPadding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.geometry.CornerRadius
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.PathEffect
import androidx.compose.ui.graphics.drawscope.DrawScope
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.TextUnit
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.em
import androidx.compose.ui.unit.sp
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import com.discordia.app.core.Core
import com.discordia.app.i18n.LocalI18n
import com.discordia.app.i18n.t
import com.discordia.app.model.Leg
import com.discordia.app.model.Seal
import com.discordia.app.model.Topology
import com.discordia.app.nav.BackEntry
import com.discordia.app.nav.BackPriority
import com.discordia.app.theme.Ember
import com.discordia.app.theme.EmberColors
import com.discordia.app.theme.colorMix
import com.discordia.app.ui.components.DxIcons
import com.discordia.app.ui.components.IconAction

private const val VIEW_W = 460f
private const val BOX_H = 50f
private const val GAP = 14f
private const val LEFT_W = 104f
private const val RIGHT_X = 214f
private const val RIGHT_W = 238f
private const val PAD = 12f

private fun Seal.color(colors: EmberColors): Color = when (this) {
    Seal.EndToEnd -> colors.success
    Seal.InTransit -> colors.warn
    Seal.Local -> colors.textMuted
}

/** `stroke-dasharray`, in viewBox units: a leg an endpoint can read is dashed as well as coloured. */
private fun Seal.dash(): FloatArray? = when (this) {
    Seal.EndToEnd -> null
    Seal.InTransit -> floatArrayOf(6f, 4f)
    Seal.Local -> floatArrayOf(2f, 3f)
}

/** `TopologyDialog`, reached from More as "Your connection": a sheet over everything (`SETTINGS`). */
@Composable
fun ConnectionDialog(core: Core, onClose: () -> Unit) {
    CoversChrome()
    val topology by core.topology.collectAsStateWithLifecycle()
    val colors = Ember.colors
    BackEntry(BackPriority.SETTINGS, onBack = onClose)
    Box(
        Modifier
            .fillMaxSize()
            .background(Color.Black.copy(alpha = 0.5f))
            .windowInsetsPadding(WindowInsets.safeDrawing),
    ) {
        Column(Modifier.fillMaxSize().background(colors.panelSolid)) {
            Row(
                Modifier.fillMaxWidth().heightIn(min = 48.dp).padding(start = 16.dp, end = 4.dp),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                Text(
                    t("Where your data goes"),
                    color = colors.accent,
                    fontSize = 16.sp,
                    fontWeight = FontWeight.Medium,
                    modifier = Modifier.weight(1f).semantics { heading() },
                )
                IconAction(DxIcons.Close, t("Close"), onClose, tint = colors.textDim)
            }
            Box(Modifier.fillMaxWidth().height(1.dp).background(colors.border))
            topology?.let { Body(it) }
        }
    }
}

@Composable
private fun Body(topology: Topology) {
    val colors = Ember.colors
    val i18n = LocalI18n.current
    val legs = topology.legs
    Column(
        Modifier.fillMaxSize().verticalScroll(rememberScrollState()).padding(12.dp),
        verticalArrangement = Arrangement.spacedBy(12.dp),
    ) {
        Panel { Diagram(legs, i18n.message(topology.you)) }
        Legend()
        Panel {
            Text(t("The database").uppercase(), color = colors.textMuted, fontSize = 10.sp, fontWeight = FontWeight.SemiBold, letterSpacing = 0.05.em)
            Text(i18n.message(topology.database), color = colors.text, fontSize = 12.sp, lineHeight = 19.sp, modifier = Modifier.padding(top = 4.dp))
        }
        for (leg in legs) {
            val tint = leg.seal.color(colors)
            val shape = RoundedCornerShape(8.dp)
            Column(Modifier.fillMaxWidth().border(1.dp, colors.edge, shape).padding(10.dp)) {
                Row(Modifier.padding(bottom = 4.dp), verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                    Text(i18n.label(leg.node), color = colors.text, fontSize = 12.sp, fontWeight = FontWeight.Medium, maxLines = 1, overflow = TextOverflow.Ellipsis, modifier = Modifier.weight(1f))
                    Text(
                        t(leg.seal.chip()).uppercase(),
                        color = tint,
                        fontSize = 9.sp,
                        letterSpacing = 0.05.em,
                        modifier = Modifier
                            .clip(RoundedCornerShape(4.dp))
                            .background(colorMix(tint, 0.12f, Color.Transparent, 0f))
                            .padding(horizontal = 6.dp, vertical = 1.dp),
                    )
                }
                Text(i18n.message(leg.note), color = colors.textMuted, fontSize = 11.sp, lineHeight = 18.sp)
            }
        }
        Text(
            t("\"End to end\" means whoever forwards it cannot read it. \"In transit\" means the wire is encrypted but an endpoint on the path can."),
            color = colors.textDim,
            fontSize = 10.sp,
            lineHeight = 16.sp,
            modifier = Modifier.padding(top = 4.dp),
        )
    }
}

@Composable
private fun Panel(content: @Composable () -> Unit) {
    val colors = Ember.colors
    val shape = RoundedCornerShape(8.dp)
    Column(Modifier.fillMaxWidth().clip(shape).background(colors.bg2).border(1.dp, colors.edge, shape).padding(10.dp)) { content() }
}

/** The three seals, each with the line it is drawn with. */
@Composable
private fun Legend() {
    val colors = Ember.colors
    Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(12.dp, Alignment.CenterHorizontally), verticalAlignment = Alignment.CenterVertically) {
        for (seal in Seal.entries) {
            val tint = seal.color(colors)
            Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(4.dp)) {
                Canvas(Modifier.size(22.dp, 6.dp)) {
                    val unit = size.width / 22f
                    drawLine(
                        tint,
                        Offset(0f, size.height / 2),
                        Offset(size.width, size.height / 2),
                        strokeWidth = 1.8f * unit,
                        pathEffect = seal.dash()?.let { PathEffect.dashPathEffect(it.map { v -> v * unit }.toFloatArray()) },
                    )
                }
                Text(t(seal.chip()).uppercase(), color = tint, fontSize = 9.sp, letterSpacing = 0.05.em)
            }
        }
    }
}

/**
 * `diagram_svg` drawn natively: boxes, arrows and the database cylinder on a canvas, the labels as
 * text over it, all scaled from the 460-unit viewBox to the width at hand.
 */
@Composable
private fun Diagram(legs: List<Leg>, you: String) {
    val colors = Ember.colors
    val i18n = LocalI18n.current
    val travelling = legs.filter { it.travels }
    val stays = legs.any { !it.travels }
    val count = travelling.size
    val height = count * BOX_H + (count - 1) * GAP + PAD * 2
    val mid = height / 2
    val x0 = 8f + LEFT_W
    BoxWithConstraints(Modifier.fillMaxWidth()) {
        val unit = maxWidth.value / VIEW_W
        val density = LocalDensity.current
        fun units(value: Float): TextUnit = with(density) { (value * unit).dp.toSp() }
        Box(Modifier.fillMaxWidth().height((height * unit).dp)) {
            val vias = travelling.map { leg -> leg.via?.let { ellipsize(i18n.label(it), 18) } }
            Canvas(Modifier.matchParentSize()) { drawDiagram(travelling, vias, colors, mid, x0) }
            Label(8f, mid - BOX_H / 2, LEFT_W, BOX_H, unit) {
                Text(i18n.label("You"), color = colors.accent, fontSize = units(12f), fontWeight = FontWeight.Bold, textAlign = TextAlign.Center)
                Text(you, color = colors.textMuted, fontSize = units(9f), textAlign = TextAlign.Center)
            }
            if (stays) {
                Label(8f, mid + BOX_H / 2 + 3f, LEFT_W, 14f, unit) {
                    Text(i18n.label("your key never leaves"), color = colors.textDim, fontSize = units(8.5f), textAlign = TextAlign.Center, maxLines = 1)
                }
            }
            travelling.forEachIndexed { index, leg ->
                val top = PAD + index * (BOX_H + GAP)
                Label(RIGHT_X, top, RIGHT_W, BOX_H, unit) {
                    Text(i18n.label(leg.what), color = colors.text, fontSize = units(11f), fontWeight = FontWeight.SemiBold, textAlign = TextAlign.Center, maxLines = 1)
                    Text(
                        "${i18n.label(leg.node)} · ${ellipsize(leg.where, 28)}",
                        color = colors.textMuted,
                        fontSize = units(9f),
                        textAlign = TextAlign.Center,
                        maxLines = 1,
                        overflow = TextOverflow.Ellipsis,
                    )
                }
                vias[index]?.let { label ->
                    val width = viaWidth(label, x0)
                    val vx = (x0 + RIGHT_X) / 2
                    val vy = (mid + top + BOX_H / 2) / 2
                    Label(vx - width / 2, vy - 7.5f, width, 15f, unit) {
                        Text(label, color = colors.textMuted, fontSize = units(8f), textAlign = TextAlign.Center, maxLines = 1)
                    }
                }
            }
        }
    }
}

private fun viaWidth(label: String, x0: Float): Float = minOf(8f + label.codePointCount(0, label.length) * 4.6f, RIGHT_X - x0 - 14f)

/** A label centred in a box at viewBox coordinates. */
@Composable
private fun Label(x: Float, y: Float, width: Float, height: Float, unit: Float, content: @Composable () -> Unit) {
    Column(
        Modifier.offset((x * unit).dp, (y * unit).dp).size((width * unit).dp, (height * unit).dp),
        verticalArrangement = Arrangement.Center,
        horizontalAlignment = Alignment.CenterHorizontally,
    ) { content() }
}

private fun DrawScope.drawDiagram(travelling: List<Leg>, vias: List<String?>, colors: EmberColors, mid: Float, x0: Float) {
    val u = size.width / VIEW_W
    fun at(x: Float, y: Float) = Offset(x * u, y * u)
    fun box(x: Float, y: Float, w: Float, h: Float, radius: Float, fill: Color, stroke: Color) {
        drawRoundRect(fill, at(x, y), Size(w * u, h * u), CornerRadius(radius * u))
        drawRoundRect(stroke, at(x, y), Size(w * u, h * u), CornerRadius(radius * u), style = Stroke(1f * u))
    }
    box(8f, mid - BOX_H / 2, LEFT_W, BOX_H, 9f, colors.accentSoft, colors.accent)
    travelling.forEachIndexed { index, leg ->
        val top = PAD + index * (BOX_H + GAP)
        val cy = top + BOX_H / 2
        val tint = leg.seal.color(colors)
        val end = RIGHT_X - 4f
        val curve = Path().apply {
            moveTo(x0 * u, mid * u)
            cubicTo((x0 + 46f) * u, mid * u, (RIGHT_X - 46f) * u, cy * u, end * u, cy * u)
        }
        drawPath(
            curve,
            tint,
            style = Stroke(1.8f * u, pathEffect = leg.seal.dash()?.let { PathEffect.dashPathEffect(it.map { v -> v * u }.toFloatArray()) }),
        )
        // SVG markers scale with the stroke: 6 widths for an 8-unit drawing, tipped at refX 7 of 8.
        val scale = 6f * 1.8f / 8f
        val tip = end + scale
        val head = Path().apply {
            moveTo(tip * u, cy * u)
            lineTo((tip - 8f * scale) * u, (cy - 4f * scale) * u)
            lineTo((tip - 8f * scale) * u, (cy + 4f * scale) * u)
            close()
        }
        drawPath(head, tint)
        box(RIGHT_X, top, RIGHT_W, BOX_H, 9f, colors.panel2, tint.copy(alpha = 0.5f))
        vias[index]?.let { label ->
            val width = viaWidth(label, x0)
            val vx = (x0 + RIGHT_X) / 2
            val vy = (mid + cy) / 2
            box(vx - width / 2, vy - 7.5f, width, 15f, 7.5f, colors.panelSolid, tint.copy(alpha = 0.55f))
        }
        if (leg.holdsDb) {
            val dx = RIGHT_X + RIGHT_W - 24f
            val dy = top + 11f
            val line = Stroke(1.2f * u)
            drawOval(colors.textDim, at(dx, dy - 2.6f), Size(14f * u, 5.2f * u), style = line)
            drawLine(colors.textDim, at(dx, dy), at(dx, dy + 11f), strokeWidth = 1.2f * u)
            drawLine(colors.textDim, at(dx + 14f, dy), at(dx + 14f, dy + 11f), strokeWidth = 1.2f * u)
            drawArc(colors.textDim, 0f, 180f, false, at(dx, dy + 11f - 2.6f), Size(14f * u, 5.2f * u), style = line)
        }
    }
}
