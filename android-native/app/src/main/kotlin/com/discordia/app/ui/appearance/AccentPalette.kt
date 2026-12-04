package com.discordia.app.ui.appearance

import com.discordia.app.ui.components.CoversChrome
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.gestures.detectDragGestures
import androidx.compose.foundation.gestures.detectTapGestures
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.safeDrawing
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.layout.windowInsetsPadding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Slider
import androidx.compose.material3.SliderDefaults
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.alpha
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.shadow
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.selected
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.semantics.stateDescription
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.discordia.app.i18n.t
import com.discordia.app.nav.BackEntry
import com.discordia.app.nav.BackPriority
import com.discordia.app.theme.Ember
import com.discordia.app.theme.parseHexColor
import com.discordia.app.ui.components.DxTextField
import com.discordia.app.ui.components.TouchTarget

/**
 * `accent_palette::Palette`, staged until Apply: a saturation/value field, a hue slider, RGB and
 * hex fields, and Theme default. [onApply] gets `#rrggbb` or null; [title] names whose colour it is.
 */
@Composable
fun AccentPalette(initial: String?, onCancel: () -> Unit, onApply: (String?) -> Unit, title: String? = null) {
    CoversChrome()
    val colors = Ember.colors
    var hue by rememberSaveable { mutableStateOf(AccentDraft.start(initial).color.hue) }
    var saturation by rememberSaveable { mutableStateOf(AccentDraft.start(initial).color.saturation) }
    var value by rememberSaveable { mutableStateOf(AccentDraft.start(initial).color.value) }
    var hex by rememberSaveable { mutableStateOf(AccentDraft.start(initial).hex) }
    var staged by rememberSaveable { mutableStateOf(initial) }
    val draft = AccentDraft(Hsv(hue, saturation, value), hex, staged)
    val stage = { next: AccentDraft ->
        hue = next.color.hue
        saturation = next.color.saturation
        value = next.color.value
        hex = next.hex
        staged = next.draft
    }
    BackEntry(BackPriority.OVERLAY, onBack = onCancel)
    Box(
        Modifier
            .fillMaxSize()
            .background(Color.Black.copy(alpha = 0.53f))
            .clickable(interactionSource = remember { MutableInteractionSource() }, indication = null, onClickLabel = t("Cancel"), onClick = onCancel)
            .windowInsetsPadding(WindowInsets.safeDrawing)
            .padding(16.dp),
        contentAlignment = Alignment.Center,
    ) {
        val shape = RoundedCornerShape(12.dp)
        Column(
            Modifier
                .widthIn(max = 288.dp)
                .fillMaxWidth()
                .shadow(24.dp, shape)
                .clip(shape)
                .background(colors.panelSolid)
                .border(1.dp, colors.border, shape)
                .clickable(interactionSource = remember { MutableInteractionSource() }, indication = null) {}
                .verticalScroll(rememberScrollState())
                .padding(16.dp),
        ) {
            Text(title ?: t("Accent"), color = colors.text, fontSize = 14.sp, fontWeight = FontWeight.SemiBold, modifier = Modifier.padding(bottom = 12.dp).semantics { heading() })
            ColorField(draft.color) { stage(draft.select(it)) }
            Text(t("Hue"), color = colors.textMuted, fontSize = 12.sp, modifier = Modifier.padding(top = 12.dp))
            HueSlider(draft.color.hue) { stage(draft.select(draft.color.copy(hue = it))) }
            RgbFields(draft) { stage(it) }
            val hexLabel = t("Hex color")
            Row(Modifier.padding(top = 12.dp), verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                Text("HEX", color = colors.text, fontSize = 11.sp)
                DxTextField(
                    hex,
                    { if (it.length <= 7) stage(draft.typed(it)) },
                    modifier = Modifier.weight(1f).semantics { contentDescription = hexLabel },
                    placeholder = null,
                    fontSize = 13f,
                    keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Ascii),
                )
                val swatch = staged?.let(::parseHexColor) ?: colors.accent
                Box(Modifier.size(32.dp).clip(RoundedCornerShape(5.dp)).background(swatch).border(1.dp, colors.border, RoundedCornerShape(5.dp)))
            }
            val reset = t("Theme default")
            Box(
                Modifier
                    .padding(top = 8.dp)
                    .heightIn(min = TouchTarget)
                    .clickable(role = Role.Button) { stage(draft.themeDefault()) }
                    .semantics { selected = staged == null },
                contentAlignment = Alignment.CenterStart,
            ) {
                Text(if (staged == null) "$reset ✓" else reset, color = colors.textMuted, fontSize = 12.sp)
            }
            Box(Modifier.padding(top = 16.dp).fillMaxWidth().height(1.dp).background(colors.border))
            Row(Modifier.fillMaxWidth().padding(top = 12.dp), horizontalArrangement = Arrangement.spacedBy(8.dp, Alignment.End)) {
                FooterButton(t("Cancel"), colors.text, colors.border, enabled = true, onClick = onCancel)
                FooterButton(t("Apply"), colors.accent, colors.accent, enabled = draft.canApply(initial)) { onApply(staged) }
            }
        }
    }
}

/** `.dxf-accent-field`: saturation across, value up, over the hue at full strength. */
@Composable
private fun ColorField(color: Hsv, onPick: (Hsv) -> Unit) {
    val latest by rememberUpdatedState(color)
    val pick by rememberUpdatedState(onPick)
    val label = t("Color")
    Canvas(
        Modifier
            .fillMaxWidth()
            .height(160.dp)
            .clip(RoundedCornerShape(6.dp))
            .semantics {
                contentDescription = label
                stateDescription = latest.hex()
            }
            .pointerInput(Unit) {
                fun at(point: Offset) = latest.copy(
                    saturation = (point.x / size.width.coerceAtLeast(1)).toDouble().coerceIn(0.0, 1.0),
                    value = (1.0 - point.y / size.height.coerceAtLeast(1)).coerceIn(0.0, 1.0),
                )
                detectTapGestures { pick(at(it)) }
            }
            .pointerInput(Unit) {
                fun at(point: Offset) = latest.copy(
                    saturation = (point.x / size.width.coerceAtLeast(1)).toDouble().coerceIn(0.0, 1.0),
                    value = (1.0 - point.y / size.height.coerceAtLeast(1)).coerceIn(0.0, 1.0),
                )
                detectDragGestures(onDragStart = { pick(at(it)) }) { change, _ ->
                    change.consume()
                    pick(at(change.position))
                }
            },
    ) {
        val pure = Hsv(color.hue, 1.0, 1.0).channels()
        drawRect(Color(pure[0], pure[1], pure[2]))
        drawRect(Brush.horizontalGradient(listOf(Color.White, Color.White.copy(alpha = 0f))))
        drawRect(Brush.verticalGradient(listOf(Color.Black.copy(alpha = 0f), Color.Black)))
        val cursor = Offset((color.saturation * size.width).toFloat(), ((1 - color.value) * size.height).toFloat())
        drawCircle(Color.Black, 7.dp.toPx(), cursor, style = Stroke(1.dp.toPx()))
        drawCircle(Color.White, 6.dp.toPx(), cursor, style = Stroke(2.dp.toPx()))
    }
}

private val HUES = listOf(Color.Red, Color.Yellow, Color.Green, Color.Cyan, Color.Blue, Color.Magenta, Color.Red)

@Composable
private fun HueSlider(hue: Double, onChange: (Double) -> Unit) {
    val label = t("Hue")
    Box(Modifier.padding(vertical = 8.dp).fillMaxWidth().heightIn(min = TouchTarget), contentAlignment = Alignment.Center) {
        Box(Modifier.fillMaxWidth().height(12.dp).clip(RoundedCornerShape(8.dp)).background(Brush.horizontalGradient(HUES)))
        Slider(
            value = hue.toFloat().coerceIn(0f, 359f),
            onValueChange = { onChange(it.toDouble().coerceIn(0.0, 359.0)) },
            valueRange = 0f..359f,
            colors = SliderDefaults.colors(
                thumbColor = Color.White,
                activeTrackColor = Color.Transparent,
                inactiveTrackColor = Color.Transparent,
            ),
            modifier = Modifier.fillMaxWidth().semantics {
                contentDescription = label
                stateDescription = hue.toInt().toString()
            },
        )
    }
}

@Composable
private fun RgbFields(draft: AccentDraft, onChange: (AccentDraft) -> Unit) {
    val channels = draft.color.channels()
    Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
        for ((index, name) in listOf("R", "G", "B").withIndex()) {
            Column(Modifier.weight(1f)) {
                Text(name, color = Ember.colors.textMuted, fontSize = 11.sp, modifier = Modifier.padding(bottom = 4.dp))
                DxTextField(
                    channels[index].toString(),
                    { typed ->
                        typed.toIntOrNull()?.takeIf { it in 0..255 }?.let { number ->
                            val rgb = channels.copyOf()
                            rgb[index] = number
                            onChange(draft.select(Hsv.of(rgb[0], rgb[1], rgb[2])))
                        }
                    },
                    modifier = Modifier.semantics { contentDescription = name },
                    fontSize = 13f,
                    keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Number),
                )
            }
        }
    }
}

@Composable
private fun FooterButton(text: String, color: Color, border: Color, enabled: Boolean, onClick: () -> Unit) {
    val shape = RoundedCornerShape(6.dp)
    Box(
        Modifier
            .heightIn(min = TouchTarget)
            .alpha(if (enabled) 1f else 0.45f)
            .clickable(enabled = enabled, role = Role.Button, onClick = onClick),
        contentAlignment = Alignment.Center,
    ) {
        Text(text, color = color, fontSize = 12.sp, modifier = Modifier.border(1.dp, border, shape).padding(horizontal = 12.dp, vertical = 8.dp))
    }
}
