package com.discordia.app.ui.settings

import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.Checkbox
import androidx.compose.material3.CheckboxDefaults
import androidx.compose.material3.DropdownMenu
import androidx.compose.material3.DropdownMenuItem
import androidx.compose.material3.Slider
import androidx.compose.material3.SliderDefaults
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.alpha
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.selected
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.semantics.stateDescription
import androidx.compose.ui.semantics.toggleableState
import androidx.compose.ui.state.ToggleableState
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.discordia.app.theme.DisplayFamily
import com.discordia.app.theme.DisplayTracking
import com.discordia.app.theme.Ember
import com.discordia.app.ui.components.Disclosure
import com.discordia.app.ui.components.TouchTarget

/** `.dxf-settings-content h3`: 22 px on a phone. */
@Composable
fun SettingsHeading(text: String, modifier: Modifier = Modifier) {
    Text(
        text,
        color = Ember.colors.text,
        fontFamily = DisplayFamily,
        letterSpacing = DisplayTracking,
        fontWeight = FontWeight.Bold,
        fontSize = 22.sp,
        modifier = modifier.semantics { heading() },
    )
}

@Composable
fun SettingsBlurb(text: String) {
    Text(text, color = Ember.colors.textDim, fontSize = 12.5.sp, modifier = Modifier.padding(top = 2.dp, bottom = 16.dp))
}

/** A small explanatory line; [indent] lines it up under a checkbox's label (`ml-5`). */
@Composable
fun SettingsNote(text: String, modifier: Modifier = Modifier, indent: Boolean = false, color: Color = Ember.colors.textDim, size: Float = 11f) {
    Text(
        text,
        color = color,
        fontSize = size.sp,
        lineHeight = (size * 1.45f).sp,
        modifier = modifier.padding(start = if (indent) 20.dp else 0.dp, top = 4.dp),
    )
}

/** `label:has(input[type=checkbox])`: the whole row toggles, 44 dp tall. */
@Composable
fun CheckRow(label: String, checked: Boolean, onChange: (Boolean) -> Unit, modifier: Modifier = Modifier, enabled: Boolean = true, size: Float = 13f) {
    val colors = Ember.colors
    Row(
        modifier
            .fillMaxWidth()
            .heightIn(min = TouchTarget)
            .alpha(if (enabled) 1f else 0.5f)
            .clickable(enabled = enabled, role = Role.Checkbox) { onChange(!checked) }
            .semantics(mergeDescendants = true) { toggleableState = ToggleableState(checked) },
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Checkbox(
            checked = checked,
            onCheckedChange = null,
            enabled = enabled,
            colors = CheckboxDefaults.colors(checkedColor = colors.accent, uncheckedColor = colors.border),
        )
        Text(label, color = colors.text, fontSize = size.sp, modifier = Modifier.padding(start = 4.dp))
    }
}

/**
 * A range input: [label] and its value read together by TalkBack. [onFinished] is `onchange`,
 * which is where the Dioxus panels save.
 */
@Composable
fun SettingsSlider(
    label: String,
    value: Int,
    range: IntRange,
    valueText: String,
    onChange: (Int) -> Unit,
    modifier: Modifier = Modifier,
    step: Int = 1,
    enabled: Boolean = true,
    onFinished: () -> Unit = {},
) {
    val colors = Ember.colors
    val steps = ((range.last - range.first) / step - 1).coerceAtLeast(0)
    Slider(
        value = value.coerceIn(range).toFloat(),
        onValueChange = { raw ->
            val snapped = range.first + ((raw - range.first) / step).let { Math.round(it) } * step
            if (snapped != value) onChange(snapped.coerceIn(range))
        },
        onValueChangeFinished = onFinished,
        valueRange = range.first.toFloat()..range.last.toFloat(),
        steps = if (step > 1) steps else 0,
        enabled = enabled,
        colors = SliderDefaults.colors(thumbColor = colors.accent, activeTrackColor = colors.accent, inactiveTrackColor = colors.border),
        modifier = modifier
            .heightIn(min = TouchTarget)
            .semantics {
                contentDescription = label
                stateDescription = valueText
            },
    )
}

/** `.dxf-settings-control`: a label and its value above a full-width slider. */
@Composable
fun SliderControl(
    label: String,
    value: Int,
    range: IntRange,
    valueText: String,
    onChange: (Int) -> Unit,
    enabled: Boolean = true,
    step: Int = 1,
    onFinished: () -> Unit = {},
) {
    val colors = Ember.colors
    Column(Modifier.fillMaxWidth().padding(vertical = 6.dp)) {
        Row(verticalAlignment = Alignment.CenterVertically) {
            Text(label, color = colors.textMuted, fontSize = 14.sp, modifier = Modifier.weight(1f))
            Text(valueText, color = colors.textDim, fontSize = 12.sp)
        }
        SettingsSlider(label, value, range, valueText, onChange, Modifier.fillMaxWidth(), step, enabled, onFinished)
    }
}

/** A `<select>`: the current choice as a 48 dp field, and the list it opens. */
@Composable
fun <T> SelectField(
    description: String,
    current: String,
    options: List<Pair<T, String>>,
    onPick: (T) -> Unit,
    modifier: Modifier = Modifier,
    enabled: Boolean = true,
) {
    val colors = Ember.colors
    var open by remember { mutableStateOf(false) }
    val shape = RoundedCornerShape(4.dp)
    Box(modifier.fillMaxWidth()) {
        Row(
            Modifier
                .fillMaxWidth()
                .heightIn(min = TouchTarget)
                .alpha(if (enabled) 1f else 0.6f)
                .clip(shape)
                .background(colors.panelSolid)
                .border(1.dp, colors.border, shape)
                .clickable(enabled = enabled, role = Role.DropdownList) { open = true }
                .semantics { contentDescription = "$description: $current" }
                .padding(horizontal = 10.dp),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            Text(current, color = colors.text, fontSize = 16.sp, maxLines = 1, overflow = TextOverflow.Ellipsis, modifier = Modifier.weight(1f))
            Text("▾", color = colors.textDim, fontSize = 12.sp)
        }
        DropdownMenu(expanded = open, onDismissRequest = { open = false }, modifier = Modifier.background(colors.panelSolid)) {
            for ((value, label) in options) {
                DropdownMenuItem(
                    text = { Text(label, color = if (label == current) colors.accent else colors.text, fontSize = 15.sp) },
                    onClick = {
                        open = false
                        onPick(value)
                    },
                )
            }
        }
    }
}

/** A field's caption above it (`dxf-device-label`). */
@Composable
fun FieldCaption(text: String, modifier: Modifier = Modifier) {
    Text(text, color = Ember.colors.textMuted, fontSize = 13.sp, modifier = modifier.padding(bottom = 4.dp))
}

/** A bordered secondary button, 44 dp tall. */
@Composable
fun OutlineButton(text: String, onClick: () -> Unit, modifier: Modifier = Modifier, enabled: Boolean = true, color: Color = Ember.colors.text, pressed: Boolean? = null) {
    val colors = Ember.colors
    val shape = RoundedCornerShape(6.dp)
    Box(
        modifier
            .heightIn(min = TouchTarget)
            .alpha(if (enabled) 1f else 0.5f)
            .clip(shape)
            .background(if (pressed == true) colors.accentSoft else Color.Transparent)
            .border(1.dp, if (pressed == true) colors.accent else colors.border, shape)
            .clickable(enabled = enabled, role = Role.Button, onClick = onClick)
            .then(if (pressed != null) Modifier.semantics { selected = pressed } else Modifier)
            .padding(horizontal = 12.dp, vertical = 8.dp),
        contentAlignment = Alignment.Center,
    ) {
        Text(text, color = color, fontSize = 13.sp, textAlign = TextAlign.Center)
    }
}

/** A filled accent button (`dxf-mic-adjust-button`, `dxf-update-primary`). */
@Composable
fun FilledButton(text: String, onClick: () -> Unit, modifier: Modifier = Modifier, enabled: Boolean = true) {
    val colors = Ember.colors
    val shape = RoundedCornerShape(8.dp)
    Box(
        modifier
            .heightIn(min = TouchTarget)
            .alpha(if (enabled) 1f else 0.5f)
            .clip(shape)
            .background(colors.accent)
            .clickable(enabled = enabled, role = Role.Button, onClick = onClick)
            .padding(horizontal = 18.dp, vertical = 10.dp),
        contentAlignment = Alignment.Center,
    ) {
        Text(text, color = Color(0xFF17130C), fontSize = 14.sp, fontWeight = FontWeight.SemiBold, textAlign = TextAlign.Center)
    }
}

/** `.dxf-mic-advanced`, `.dxf-audio-sounds`: a bordered `<details>`. */
@Composable
fun FoldCard(summary: String, initiallyOpen: Boolean = false, content: @Composable () -> Unit) {
    val colors = Ember.colors
    val shape = RoundedCornerShape(9.dp)
    Box(
        Modifier
            .padding(top = 16.dp)
            .fillMaxWidth()
            .border(1.dp, colors.border, shape)
            .padding(horizontal = 16.dp, vertical = 4.dp),
    ) {
        Disclosure(
            initiallyOpen = initiallyOpen,
            summary = { Text(summary, color = colors.text, fontSize = 14.sp, fontWeight = FontWeight.Medium) },
        ) {
            Column(Modifier.padding(bottom = 10.dp)) { content() }
        }
    }
}

/** `.dxf-settings-audio-tabs`: a segmented row, used for Audio's and App's sections. */
@Composable
fun <T> SubTabs(options: List<Pair<T, String>>, selected: T, label: String, onSelect: (T) -> Unit) {
    val colors = Ember.colors
    val shape = RoundedCornerShape(12.dp)
    Row(
        Modifier
            .padding(bottom = 20.dp)
            .fillMaxWidth()
            .clip(shape)
            .background(colors.panel2)
            .border(1.dp, colors.border, shape)
            .semantics { contentDescription = label }
            .padding(4.dp),
        horizontalArrangement = Arrangement.spacedBy(4.dp),
    ) {
        for ((value, text) in options) {
            val active = value == selected
            Text(
                text,
                color = if (active) colors.accent else colors.text,
                fontSize = 13.sp,
                textAlign = TextAlign.Center,
                modifier = Modifier
                    .weight(1f)
                    .heightIn(min = 44.dp)
                    .clip(RoundedCornerShape(8.dp))
                    .background(if (active) colors.panelSolid else Color.Transparent)
                    .clickable(role = Role.Tab) { onSelect(value) }
                    .semantics { this.selected = active }
                    .padding(horizontal = 4.dp, vertical = 12.dp),
            )
        }
    }
}

/** Short buttons side by side, wrapping when the labels are long (`flex-wrap`). */
@OptIn(ExperimentalLayoutApi::class)
@Composable
fun ButtonRow(content: @Composable () -> Unit) {
    FlowRow(
        Modifier.fillMaxWidth().padding(top = 8.dp),
        horizontalArrangement = Arrangement.spacedBy(8.dp),
        verticalArrangement = Arrangement.spacedBy(8.dp),
    ) { content() }
}
