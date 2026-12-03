package com.discordia.app.ui.tools

import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.Icon
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.alpha
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.shadow
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.paneTitle
import androidx.compose.ui.semantics.selected
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.IntOffset
import androidx.compose.ui.unit.IntRect
import androidx.compose.ui.unit.IntSize
import androidx.compose.ui.unit.LayoutDirection
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.em
import androidx.compose.ui.unit.sp
import androidx.compose.ui.window.Popup
import androidx.compose.ui.window.PopupPositionProvider
import androidx.compose.ui.window.PopupProperties
import com.discordia.app.i18n.LocalI18n
import com.discordia.app.i18n.t
import com.discordia.app.theme.Ember
import com.discordia.app.ui.components.DxIcons
import com.discordia.app.ui.components.TouchTarget
import java.time.LocalDate

/** `anchored-popover.js`: under the trigger, flipped above when it does not fit, kept [margin] inside. */
fun anchoredOrigin(anchor: IntRect, size: IntSize, window: IntSize, margin: Int, gap: Int): IntOffset {
    val left = maxOf(margin, minOf(anchor.left, window.width - size.width - margin))
    val below = anchor.bottom + gap
    val top = if (below + size.height <= window.height - margin) below else maxOf(margin, anchor.top - size.height - gap)
    return IntOffset(left, top)
}

/** The trigger both pickers share: an icon and the value, in a field's frame. */
@Composable
private fun Trigger(icon: ImageVector, text: String, label: String, open: Boolean, onClick: () -> Unit) {
    val colors = Ember.colors
    val shape = RoundedCornerShape(10.dp)
    Row(
        Modifier
            .fillMaxWidth()
            .heightIn(min = TouchTarget)
            .clip(shape)
            .background(colors.panel2)
            .border(1.dp, if (open) colors.accent else colors.edgeStrong, shape)
            .clickable(role = Role.Button, onClickLabel = label, onClick = onClick)
            .semantics(mergeDescendants = true) { contentDescription = "$label: $text" }
            .padding(horizontal = 12.dp),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(8.dp),
    ) {
        Icon(icon, contentDescription = null, tint = colors.textMuted, modifier = Modifier.size(14.dp))
        Text(text, color = colors.text, fontSize = 12.5.sp, maxLines = 1, overflow = TextOverflow.Ellipsis)
    }
}

/** `Floating`: the popup over everything; a tap outside or Back closes it. */
@Composable
private fun Floating(label: String, onDismiss: () -> Unit, content: @Composable () -> Unit) {
    val colors = Ember.colors
    val density = LocalDensity.current
    val margin = with(density) { 8.dp.roundToPx() }
    val gap = with(density) { 6.dp.roundToPx() }
    val placement = remember(margin, gap) {
        object : PopupPositionProvider {
            override fun calculatePosition(anchorBounds: IntRect, windowSize: IntSize, layoutDirection: LayoutDirection, popupContentSize: IntSize): IntOffset =
                anchoredOrigin(anchorBounds, popupContentSize, windowSize, margin, gap)
        }
    }
    val shape = RoundedCornerShape(12.dp)
    Popup(popupPositionProvider = placement, onDismissRequest = onDismiss, properties = PopupProperties(focusable = true)) {
        Box(
            Modifier
                .shadow(10.dp, shape)
                .clip(shape)
                .background(colors.panelSolid)
                .border(1.dp, colors.border, shape)
                .semantics { paneTitle = label }
                .padding(10.dp),
        ) { content() }
    }
}

/** `DatePicker`: a month grid from Monday; days before [min] cannot be picked. */
@Composable
fun DateField(value: LocalDate, label: String, onChange: (LocalDate) -> Unit, min: LocalDate? = null) {
    val i18n = LocalI18n.current
    var open by rememberSaveable { mutableStateOf(false) }
    var month by rememberSaveable { mutableStateOf(firstOf(value).toEpochDay()) }
    Box {
        Trigger(DxIcons.Calendar, shownDate(value, i18n), label, open) {
            month = firstOf(value).toEpochDay()
            open = !open
        }
        if (open) {
            Floating(label, onDismiss = { open = false }) {
                Calendar(LocalDate.ofEpochDay(month), value, min, onMonth = { month = it.toEpochDay() }) {
                    onChange(it)
                    open = false
                }
            }
        }
    }
}

/** A date that may be left empty: the search's From and Through. */
@Composable
fun OptionalDateField(value: LocalDate?, label: String, onChange: (LocalDate?) -> Unit) {
    val i18n = LocalI18n.current
    var open by rememberSaveable { mutableStateOf(false) }
    var month by rememberSaveable { mutableStateOf(firstOf(value ?: LocalDate.now()).toEpochDay()) }
    Row(verticalAlignment = Alignment.CenterVertically) {
        Box(Modifier.weight(1f)) {
            Trigger(DxIcons.Calendar, value?.let { shownDate(it, i18n) } ?: "—", label, open) {
                month = firstOf(value ?: LocalDate.now()).toEpochDay()
                open = !open
            }
            if (open) {
                Floating(label, onDismiss = { open = false }) {
                    Calendar(LocalDate.ofEpochDay(month), value, null, onMonth = { month = it.toEpochDay() }) {
                        onChange(it)
                        open = false
                    }
                }
            }
        }
        if (value != null) {
            val clear = t("Remove")
            Box(
                Modifier
                    .size(TouchTarget)
                    .clickable(role = Role.Button, onClickLabel = clear) { onChange(null) }
                    .semantics { contentDescription = clear },
                contentAlignment = Alignment.Center,
            ) {
                Icon(DxIcons.Close, contentDescription = null, tint = Ember.colors.textDim, modifier = Modifier.size(14.dp))
            }
        }
    }
}

@Composable
private fun Calendar(shown: LocalDate, value: LocalDate?, min: LocalDate?, onMonth: (LocalDate) -> Unit, onPick: (LocalDate) -> Unit) {
    val colors = Ember.colors
    val i18n = LocalI18n.current
    val today = LocalDate.now()
    Column(Modifier.width(280.dp)) {
        Row(Modifier.fillMaxWidth().padding(bottom = 6.dp), verticalAlignment = Alignment.CenterVertically) {
            NavButton("‹", t("Previous month")) { onMonth(shiftMonth(shown, -1)) }
            Text(shownMonth(shown, i18n), color = colors.text, fontSize = 12.sp, fontWeight = FontWeight.Medium, modifier = Modifier.weight(1f), maxLines = 1)
            NavButton("›", t("Next month")) { onMonth(shiftMonth(shown, 1)) }
        }
        Row(Modifier.fillMaxWidth()) {
            for (day in WEEKDAYS) {
                Text(
                    t(day).uppercase(),
                    color = colors.textDim,
                    fontSize = 10.sp,
                    letterSpacing = 0.05.em,
                    modifier = Modifier.weight(1f).height(24.dp).padding(top = 6.dp),
                    textAlign = TextAlign.Center,
                )
            }
        }
        for (week in monthGrid(shown).chunked(7)) {
            Row(Modifier.fillMaxWidth()) {
                for (date in week) {
                    DayCell(date, Modifier.weight(1f), selected = date == value, today = date == today, outside = date.month != shown.month, disabled = min != null && date < min) {
                        onPick(date)
                    }
                }
            }
        }
    }
}

@Composable
private fun NavButton(glyph: String, label: String, onClick: () -> Unit) {
    Box(
        Modifier
            .size(40.dp)
            .clip(RoundedCornerShape(6.dp))
            .clickable(role = Role.Button, onClickLabel = label, onClick = onClick)
            .semantics { contentDescription = label },
        contentAlignment = Alignment.Center,
    ) {
        Text(glyph, color = Ember.colors.textMuted, fontSize = 18.sp)
    }
}

@Composable
private fun DayCell(date: LocalDate, modifier: Modifier, selected: Boolean, today: Boolean, outside: Boolean, disabled: Boolean, onClick: () -> Unit) {
    val colors = Ember.colors
    val shape = RoundedCornerShape(6.dp)
    val fade = when {
        selected -> 1f
        disabled -> if (outside) 0.2f else 0.3f
        outside -> 0.5f
        else -> 1f
    }
    Box(
        modifier
            .padding(1.dp)
            .height(36.dp)
            .alpha(fade)
            .clip(shape)
            .background(if (selected) colors.accent else Color.Transparent)
            .then(if (today && !selected) Modifier.border(1.dp, colors.accent, shape) else Modifier)
            .clickable(enabled = !disabled, role = Role.Button, onClick = onClick)
            .semantics { this.selected = selected },
        contentAlignment = Alignment.Center,
    ) {
        Text(
            date.dayOfMonth.toString(),
            color = when {
                selected -> Color(0xFF1A1206)
                outside -> colors.textDim
                else -> colors.text
            },
            fontSize = 12.sp,
            fontWeight = if (selected) FontWeight.SemiBold else FontWeight.Normal,
        )
    }
}

/** `TimePicker`: hours and minutes in two scrolling columns; picking the minute closes it. */
@Composable
fun TimeField(value: TimeOfDay, label: String, onChange: (TimeOfDay) -> Unit) {
    var open by rememberSaveable { mutableStateOf(false) }
    Box {
        Trigger(DxIcons.Clock, shownTime(value), label, open) { open = !open }
        if (open) {
            Floating(label, onDismiss = { open = false }) {
                Row(horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                    TimeColumn(t("Hour"), (0 until 24).toList(), value.hour) { onChange(value.copy(hour = it)) }
                    Box(Modifier.width(1.dp).height(232.dp).padding(vertical = 4.dp).background(Ember.colors.border))
                    TimeColumn(t("Minute"), MINUTES, value.minute) {
                        onChange(value.copy(minute = it))
                        open = false
                    }
                }
            }
        }
    }
}

@Composable
private fun TimeColumn(title: String, values: List<Int>, chosen: Int, onPick: (Int) -> Unit) {
    val colors = Ember.colors
    val start = values.indexOf(chosen).coerceAtLeast(0)
    // The chosen value starts in view, near the middle of the column.
    val list = rememberLazyListState(initialFirstVisibleItemIndex = (start - 2).coerceAtLeast(0))
    Column(Modifier.width(56.dp)) {
        Text(
            title.uppercase(),
            color = colors.textDim,
            fontSize = 10.sp,
            letterSpacing = 0.05.em,
            modifier = Modifier.fillMaxWidth().height(24.dp).padding(top = 6.dp),
            textAlign = TextAlign.Center,
        )
        LazyColumn(Modifier.height(208.dp).semantics { contentDescription = title }, state = list) {
            items(values, key = { it }) { value ->
                val on = value == chosen
                Box(
                    Modifier
                        .fillMaxWidth()
                        .padding(vertical = 1.dp)
                        .height(36.dp)
                        .clip(RoundedCornerShape(6.dp))
                        .background(if (on) colors.accent else Color.Transparent)
                        .clickable(role = Role.Button) { onPick(value) }
                        .semantics { selected = on },
                    contentAlignment = Alignment.Center,
                ) {
                    Text(
                        twoDigits(value),
                        color = if (on) Color(0xFF1A1206) else colors.text,
                        fontSize = 12.sp,
                        fontWeight = if (on) FontWeight.SemiBold else FontWeight.Normal,
                    )
                }
            }
        }
    }
}
