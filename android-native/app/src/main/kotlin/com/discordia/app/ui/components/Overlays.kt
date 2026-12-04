package com.discordia.app.ui.components

import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.gestures.awaitEachGesture
import androidx.compose.foundation.gestures.awaitFirstDown
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.IntrinsicSize
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.RowScope
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.safeDrawing
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.layout.windowInsetsPadding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.shadow
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.layout.LayoutCoordinates
import androidx.compose.ui.layout.onGloballyPositioned
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.em
import androidx.compose.ui.unit.sp
import com.discordia.app.i18n.t
import com.discordia.app.theme.Ember
import com.discordia.app.ui.chat.Anchored

/** Where a press landed, in root coordinates, so a long-press menu opens at the finger as `contextmenu` did. */
class PressPoint {
    internal var coordinates: LayoutCoordinates? = null
    internal var down: Offset? = null

    /** TalkBack's long-click has no finger: the element's centre stands in. */
    fun inRoot(): Offset? {
        val at = coordinates?.takeIf { it.isAttached } ?: return null
        return at.localToRoot(down ?: Offset(at.size.width / 2f, at.size.height / 2f))
    }
}

/** Records [point] without taking the press from the clickable after it. */
fun Modifier.trackPress(point: PressPoint): Modifier =
    onGloballyPositioned { point.coordinates = it }
        .pointerInput(point) {
            awaitEachGesture { point.down = awaitFirstDown(requireUnconsumed = false).position }
        }

/** `fixed inset-0`: a tap anywhere outside the card closes it. */
@Composable
fun Backdrop(dim: Boolean, onDismiss: () -> Unit) {
    Box(
        Modifier
            .fillMaxSize()
            .background(if (dim) Color.Black.copy(alpha = 0.5f) else Color.Transparent)
            .clickable(
                interactionSource = remember { MutableInteractionSource() },
                indication = null,
                onClickLabel = t("Close"),
                onClick = onDismiss,
            ),
    )
}

/** `dxf-ctx-menu` at [at] (in the overlay's coordinates), over a clear backdrop. */
@Composable
fun PopupMenu(at: Offset, onDismiss: () -> Unit, minWidth: Dp = 192.dp, content: @Composable ColumnScope.() -> Unit) {
    val colors = Ember.colors
    val shape = RoundedCornerShape(6.dp)
    Backdrop(dim = false, onDismiss = onDismiss)
    Anchored(at) {
        Column(
            Modifier
                .width(IntrinsicSize.Max)
                .widthIn(min = minWidth, max = 320.dp)
                .shadow(10.dp, shape)
                .clip(shape)
                .background(colors.panelSolid)
                .border(1.dp, colors.border, shape)
                .verticalScroll(rememberScrollState())
                .padding(4.dp),
            content = content,
        )
    }
}

@Composable
fun PopupItem(label: String, color: Color = Ember.colors.text, onClick: () -> Unit) {
    Box(
        Modifier
            .fillMaxWidth()
            .heightIn(min = TouchTarget)
            .clip(RoundedCornerShape(4.dp))
            .clickable(role = Role.Button, onClick = onClick)
            .padding(horizontal = 12.dp, vertical = 6.dp),
        contentAlignment = Alignment.CenterStart,
    ) {
        Text(label, color = color, fontSize = 14.sp)
    }
}

@Composable
fun PopupNote(text: String, modifier: Modifier = Modifier, color: Color = Ember.colors.textMuted) {
    Text(text, color = color, fontSize = 12.sp, lineHeight = 17.sp, modifier = modifier.padding(horizontal = 12.dp, vertical = 6.dp))
}

@Composable
fun RowScope.PopupButton(label: String, color: Color, bordered: Boolean, enabled: Boolean = true, onClick: () -> Unit) {
    val shape = RoundedCornerShape(4.dp)
    Box(
        Modifier
            .weight(1f)
            .heightIn(min = TouchTarget)
            .clip(shape)
            .then(if (bordered) Modifier.border(1.dp, color.copy(alpha = if (enabled) 0.4f else 0.16f), shape) else Modifier)
            .clickable(enabled = enabled, role = Role.Button, onClick = onClick)
            .padding(horizontal = 8.dp),
        contentAlignment = Alignment.Center,
    ) {
        Text(
            label.uppercase(),
            color = if (enabled) color else color.copy(alpha = 0.4f),
            fontSize = 12.sp,
            letterSpacing = 0.05.em,
            maxLines = 1,
            overflow = TextOverflow.Ellipsis,
        )
    }
}

@Composable
fun PopupButtons(content: @Composable RowScope.() -> Unit) {
    Row(
        Modifier.fillMaxWidth().padding(horizontal = 4.dp, vertical = 2.dp),
        horizontalArrangement = Arrangement.spacedBy(4.dp),
        content = content,
    )
}

@Composable
fun PopupSeparator() {
    Box(Modifier.padding(vertical = 4.dp).fillMaxWidth().height(1.dp).background(Ember.colors.border))
}

/**
 * `dxf-modal-in` over `dxf-backdrop-in`: a centred card at most [maxWidth] wide, inside the
 * safe area, whose outside closes it.
 */
@Composable
fun ModalCard(onDismiss: () -> Unit, maxWidth: Dp, content: @Composable ColumnScope.() -> Unit) {
    val colors = Ember.colors
    CoversChrome()
    val shape = RoundedCornerShape(8.dp)
    Box(Modifier.fillMaxSize()) {
        Backdrop(dim = true, onDismiss = onDismiss)
        BoxWithConstraints(
            Modifier
                .fillMaxSize()
                .windowInsetsPadding(WindowInsets.safeDrawing)
                .padding(16.dp),
            contentAlignment = Alignment.Center,
        ) {
            Column(
                Modifier
                    .widthIn(max = maxWidth)
                    .fillMaxWidth()
                    .heightIn(max = maxHeight)
                    .shadow(16.dp, shape)
                    .clip(shape)
                    .background(colors.panelSolid)
                    .border(1.dp, colors.border, shape)
                    .clickable(
                        interactionSource = remember { MutableInteractionSource() },
                        indication = null,
                        onClick = {},
                    ),
                content = content,
            )
        }
    }
}

@Composable
fun ModalHeading(title: String, color: Color = Ember.colors.accent, trailing: @Composable RowScope.() -> Unit = {}) {
    val colors = Ember.colors
    Column {
        Row(
            Modifier.fillMaxWidth().heightIn(min = TouchTarget).padding(start = 16.dp, end = 4.dp),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            Text(
                title,
                color = color,
                fontSize = 14.sp,
                fontWeight = FontWeight.Medium,
                maxLines = 1,
                overflow = TextOverflow.Ellipsis,
                modifier = Modifier.weight(1f),
            )
            trailing()
        }
        Box(Modifier.fillMaxWidth().height(1.dp).background(colors.border))
    }
}

@Composable
fun ModalFooter(content: @Composable RowScope.() -> Unit) {
    val colors = Ember.colors
    Column {
        Box(Modifier.fillMaxWidth().height(1.dp).background(colors.border))
        Row(
            Modifier.fillMaxWidth().padding(horizontal = 12.dp, vertical = 6.dp),
            horizontalArrangement = Arrangement.spacedBy(8.dp, Alignment.End),
            verticalAlignment = Alignment.CenterVertically,
            content = content,
        )
    }
}

@Composable
fun ModalButton(label: String, color: Color, outlined: Boolean, uppercase: Boolean = outlined, onClick: () -> Unit) {
    val colors = Ember.colors
    val shape = RoundedCornerShape(4.dp)
    Box(
        Modifier
            .heightIn(min = TouchTarget)
            .clip(shape)
            .clickable(role = Role.Button, onClick = onClick),
        contentAlignment = Alignment.Center,
    ) {
        Text(
            if (uppercase) label.uppercase() else label,
            color = color,
            fontSize = 12.sp,
            letterSpacing = if (uppercase) 0.05.em else 0.em,
            modifier = Modifier
                .then(if (outlined) Modifier.border(1.dp, colors.border, shape) else Modifier)
                .padding(horizontal = 12.dp, vertical = 6.dp),
        )
    }
}
