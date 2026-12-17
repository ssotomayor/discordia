package com.gromi.app.ui.components

import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.RowScope
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.selection.selectable
import androidx.compose.foundation.selection.selectableGroup
import androidx.compose.foundation.selection.toggleable
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.Icon
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.drawWithContent
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.layout.Layout
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.em
import androidx.compose.ui.unit.sp
import com.gromi.app.i18n.t
import com.gromi.app.theme.Gromi
import com.gromi.app.theme.MonoFamily
import com.gromi.app.theme.colorMix

/** The label over a group: mono, uppercase, wide tracking. */
@Composable
fun SectionLabel(text: String, modifier: Modifier = Modifier, color: Color = Gromi.colors.textDim) {
    Text(
        text.uppercase(),
        modifier = modifier.semantics { heading() },
        color = color,
        fontFamily = MonoFamily,
        fontSize = 10.5.sp,
        lineHeight = 14.sp,
        fontWeight = FontWeight.Medium,
        letterSpacing = 0.1.em,
    )
}

/** Marks a control whose change does not wait for Save. */
@Composable
fun AppliesAtOnceTag(modifier: Modifier = Modifier, text: String = t("Applies at once")) {
    val colors = Gromi.colors
    Text(
        text.uppercase(),
        modifier = modifier
            .clip(RoundedCornerShape(4.dp))
            .background(colorMix(colors.warn, 0.1f, Color.Transparent, 0f))
            .padding(horizontal = 6.dp, vertical = 2.dp),
        color = colors.warn,
        fontFamily = MonoFamily,
        fontSize = 9.5.sp,
        lineHeight = 13.sp,
        fontWeight = FontWeight.SemiBold,
        letterSpacing = 0.06.em,
    )
}

val GroupShape = RoundedCornerShape(16.dp)

/**
 * One panel for a run of rows, with a divider between each pair, inset by [dividerInset] so it
 * starts past the rows' icons. Rows that are not composed leave no divider behind.
 */
@Composable
fun GroupedList(
    modifier: Modifier = Modifier,
    dividerInset: Dp = 14.dp,
    border: Color = Gromi.colors.border,
    fill: Color = Gromi.colors.panel,
    content: @Composable () -> Unit,
) {
    val line = Gromi.colors.edge
    val breaks = remember { mutableListOf<Int>() }
    Layout(
        content = content,
        modifier = modifier
            .fillMaxWidth()
            .clip(GroupShape)
            .background(fill)
            .border(1.dp, border, GroupShape)
            .drawWithContent {
                drawContent()
                val inset = dividerInset.toPx()
                for (y in breaks) {
                    drawLine(line, Offset(inset, y.toFloat()), Offset(size.width, y.toFloat()), strokeWidth = 1.dp.toPx())
                }
            },
    ) { measurables, constraints ->
        val each = constraints.copy(minHeight = 0)
        val placeables = measurables.map { it.measure(each) }
        val height = placeables.sumOf { it.height }.coerceIn(constraints.minHeight, constraints.maxHeight)
        val width = if (constraints.hasBoundedWidth) constraints.maxWidth else placeables.maxOfOrNull { it.width } ?: 0
        layout(width, height) {
            breaks.clear()
            var y = 0
            for (placeable in placeables) {
                if (y > 0 && placeable.height > 0) breaks.add(y)
                placeable.placeRelative(0, y)
                y += placeable.height
            }
        }
    }
}

/** A row of a [GroupedList]: an icon or [leading], a title over an optional subtitle, then [trailing]. */
@Composable
fun GroupedRow(
    title: String,
    modifier: Modifier = Modifier,
    icon: ImageVector? = null,
    subtitle: String? = null,
    color: Color = Gromi.colors.text,
    iconTint: Color = Gromi.colors.textMuted,
    minHeight: Dp = 56.dp,
    onClick: (() -> Unit)? = null,
    onClickLabel: String? = null,
    leading: (@Composable () -> Unit)? = null,
    trailing: (@Composable RowScope.() -> Unit)? = null,
) {
    val colors = Gromi.colors
    Row(
        modifier
            .fillMaxWidth()
            .heightIn(min = minHeight)
            .then(if (onClick != null) Modifier.clickable(role = Role.Button, onClickLabel = onClickLabel, onClick = onClick) else Modifier)
            .padding(horizontal = 14.dp, vertical = 8.dp),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(12.dp),
    ) {
        if (leading != null) {
            leading()
        } else if (icon != null) {
            Icon(icon, contentDescription = null, tint = iconTint, modifier = Modifier.size(21.dp))
        }
        Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(2.dp)) {
            Text(title, color = color, fontSize = 14.5.sp, lineHeight = 19.sp)
            if (subtitle != null) Text(subtitle, color = colors.textDim, fontSize = 12.sp, lineHeight = 16.sp)
        }
        if (trailing != null) trailing()
    }
}

/** The "opens another page" mark at the end of a [GroupedRow]. */
@Composable
fun RowChevron() {
    Icon(DxIcons.ChevronRight, contentDescription = null, tint = Gromi.colors.textDim, modifier = Modifier.size(20.dp))
}

/** A [GroupedRow] that is one switch: the whole row toggles, and TalkBack reads it as a switch. */
@Composable
fun SwitchRow(
    title: String,
    checked: Boolean,
    onCheckedChange: (Boolean) -> Unit,
    modifier: Modifier = Modifier,
    icon: ImageVector? = null,
    subtitle: String? = null,
    enabled: Boolean = true,
    danger: Boolean = false,
    minHeight: Dp = 56.dp,
) {
    val colors = Gromi.colors
    GroupedRow(
        title = title,
        modifier = modifier.toggleable(value = checked, enabled = enabled, role = Role.Switch, onValueChange = onCheckedChange),
        icon = icon,
        subtitle = subtitle,
        color = when {
            !enabled -> colors.textDim
            danger -> colors.danger
            else -> colors.text
        },
        iconTint = if (danger) colors.danger else colors.textMuted,
        minHeight = minHeight,
    ) {
        DxSwitch(checked, onCheckedChange = null, enabled = enabled, danger = danger)
    }
}

/** One choice of a [RadioList]. */
class RadioOption<T>(val value: T, val title: String, val subtitle: String? = null)

/** Every option on its own row, for five or fewer; a longer set keeps its dropdown. */
@Composable
fun <T> RadioList(
    options: List<RadioOption<T>>,
    selected: T,
    onSelect: (T) -> Unit,
    modifier: Modifier = Modifier,
    enabled: Boolean = true,
) {
    val colors = Gromi.colors
    GroupedList(modifier.selectableGroup()) {
        for (option in options) {
            val on = option.value == selected
            Row(
                Modifier
                    .fillMaxWidth()
                    .heightIn(min = 56.dp)
                    .selectable(selected = on, enabled = enabled, role = Role.RadioButton) { onSelect(option.value) }
                    .padding(horizontal = 14.dp, vertical = 8.dp),
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.spacedBy(12.dp),
            ) {
                Box(
                    Modifier
                        .size(20.dp)
                        .border(if (on) 6.dp else 2.dp, if (on) colors.accent else colors.borderStrong, CircleShape),
                )
                Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(2.dp)) {
                    Text(option.title, color = if (on) colors.text else colors.textMuted, fontSize = 14.5.sp, lineHeight = 19.sp)
                    option.subtitle?.let { Text(it, color = colors.textDim, fontSize = 12.sp, lineHeight = 16.sp) }
                }
            }
        }
    }
}
