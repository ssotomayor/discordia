package com.discordia.app.ui.chat

import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.gestures.awaitEachGesture
import androidx.compose.foundation.gestures.awaitFirstDown
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.IntrinsicSize
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.shadow
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Rect
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.layout.Layout
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.Constraints
import androidx.compose.ui.unit.IntOffset
import androidx.compose.ui.unit.IntSize
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.discordia.app.i18n.t
import com.discordia.app.model.MessageRow
import com.discordia.app.theme.Ember
import com.discordia.app.ui.components.TouchTarget
import kotlin.math.roundToInt

/** The buttons of a row's hover bar that `text-menu.js` turns into menu items. */
enum class MenuAction { Reply, React, CopyMessage, Edit, Bookmark, Pin, Delete }

sealed interface MenuEntry {
    data class Item(val action: MenuAction) : MenuEntry
    data object Separator : MenuEntry
}

/**
 * `text-menu.js` in the hover bar's order. Its Copy copies a selection, which a native row,
 * drawn without selectable text, never has.
 */
fun menuEntries(row: MessageRow): List<MenuEntry> {
    val out = mutableListOf<MenuEntry>(MenuEntry.Item(MenuAction.Reply), MenuEntry.Item(MenuAction.React))
    val middle = buildList {
        if (row.content.isNotEmpty()) add(MenuAction.CopyMessage)
        if (row.canEdit) add(MenuAction.Edit)
        if (row.canBookmark) add(MenuAction.Bookmark)
        if (row.canPin) add(MenuAction.Pin)
    }
    if (middle.isNotEmpty() || row.canDelete) out.add(MenuEntry.Separator)
    middle.mapTo(out) { MenuEntry.Item(it) }
    if (row.canDelete) {
        if (middle.isNotEmpty()) out.add(MenuEntry.Separator)
        out.add(MenuEntry.Item(MenuAction.Delete))
    }
    return out
}

/** `text-menu.js` placement: at the press, moved back inside the bounds by its own size. */
fun menuOrigin(at: Offset, menu: IntSize, bounds: IntSize, margin: Int): IntOffset {
    val maxX = (bounds.width - menu.width - margin).coerceAtLeast(margin)
    val maxY = (bounds.height - menu.height - margin).coerceAtLeast(margin)
    return IntOffset(at.x.roundToInt().coerceIn(margin, maxX), at.y.roundToInt().coerceIn(margin, maxY))
}

/** `voice-tooltip.js` `place`: right-aligned with [anchor], above it when it fits, else below, kept [margin] inside. */
fun popoverOrigin(anchor: Rect, size: IntSize, bounds: IntSize, margin: Int, gap: Int): IntOffset {
    val start = anchor.right.roundToInt() - size.width
    val left = maxOf(margin, minOf(start, bounds.width - size.width - margin))
    val above = anchor.top.roundToInt() - size.height - gap
    val wanted = if (above >= margin) above else anchor.bottom.roundToInt() + gap
    val top = maxOf(margin, minOf(wanted, bounds.height - size.height - margin))
    return IntOffset(left, top)
}

/** What covers the chat while a row is acted on; the row stays marked until it closes. */
sealed interface RowOverlay {
    val row: MessageRow

    /** [at] and [rowBounds] are in the overlay's coordinates. */
    data class Menu(override val row: MessageRow, val at: Offset, val rowBounds: Rect) : RowOverlay
    data class ConfirmDelete(override val row: MessageRow, val rowBounds: Rect) : RowOverlay

    /** The reaction picker, where the hover bar's ☺ would be: the row's top-right corner. */
    data class React(override val row: MessageRow, val rowBounds: Rect?) : RowOverlay
}

/** A tap anywhere outside closes it, as a `pointerdown` outside does. */
@Composable
fun OverlayScrim(onDismiss: () -> Unit) {
    Box(
        Modifier
            .fillMaxSize()
            .pointerInput(Unit) {
                awaitEachGesture {
                    awaitFirstDown(requireUnconsumed = false)
                    onDismiss()
                }
            },
    )
}

@Composable
fun MessageMenu(
    menu: RowOverlay.Menu,
    quick: List<String>,
    customEmoji: Set<String>,
    onReact: (String) -> Unit,
    onAction: (MenuAction) -> Unit,
) {
    val colors = Ember.colors
    val shape = RoundedCornerShape(8.dp)
    val react = t("Add reaction")
    Anchored(menu.at) {
        Column(
            Modifier
                .width(IntrinsicSize.Max)
                .widthIn(min = 200.dp)
                .shadow(14.dp, shape)
                .clip(shape)
                .background(colors.panelSolid)
                .border(1.dp, colors.border, shape)
                .verticalScroll(rememberScrollState())
                .padding(6.dp),
        ) {
            if (quick.isNotEmpty()) {
                Row(
                    Modifier
                        .fillMaxWidth()
                        .padding(bottom = 5.dp)
                        .semantics { contentDescription = react },
                    horizontalArrangement = Arrangement.spacedBy(5.dp),
                ) {
                    for (emoji in quick) {
                        Box(
                            Modifier
                                .weight(1f)
                                .heightIn(min = 52.dp)
                                .clip(RoundedCornerShape(4.dp))
                                .background(Color.White.copy(alpha = 0.04f))
                                .clickable(role = Role.Button, onClickLabel = "$react $emoji") { onReact(emoji) },
                            contentAlignment = Alignment.Center,
                        ) {
                            EmojiGlyph(emoji, customEmoji, size = 30f)
                        }
                    }
                }
            }
            for (entry in menuEntries(menu.row)) {
                when (entry) {
                    MenuEntry.Separator -> Box(
                        Modifier
                            .padding(horizontal = 4.dp, vertical = 5.dp)
                            .fillMaxWidth()
                            .height(1.dp)
                            .background(colors.border),
                    )
                    is MenuEntry.Item -> MenuItem(
                        label = label(entry.action, menu.row),
                        danger = entry.action == MenuAction.Delete,
                    ) { onAction(entry.action) }
                }
            }
        }
    }
}

@Composable
private fun label(action: MenuAction, row: MessageRow): String = when (action) {
    MenuAction.Reply -> t("Reply")
    MenuAction.React -> t("Add reaction")
    MenuAction.CopyMessage -> t("Copy message")
    MenuAction.Edit -> t("Edit message")
    MenuAction.Bookmark -> if (row.bookmarked) t("Remove bookmark") else t("Save message")
    MenuAction.Pin -> if (row.pinned) t("Unpin message") else t("Pin message")
    MenuAction.Delete -> t("Delete message")
}

@Composable
private fun MenuItem(label: String, danger: Boolean, onClick: () -> Unit) {
    val colors = Ember.colors
    Box(
        Modifier
            .fillMaxWidth()
            .heightIn(min = TouchTarget)
            .clip(RoundedCornerShape(4.dp))
            .clickable(role = Role.Button, onClick = onClick)
            .padding(horizontal = 12.dp, vertical = 10.dp),
        contentAlignment = Alignment.CenterStart,
    ) {
        Text(label, color = if (danger) colors.danger else colors.text, fontSize = 15.sp)
    }
}

/** The bar's "Delete?" above the row's top-right corner, where `confirm_delete` opens it. */
@Composable
fun DeleteConfirm(confirm: RowOverlay.ConfirmDelete, onYes: () -> Unit, onNo: () -> Unit) {
    val colors = Ember.colors
    val density = LocalDensity.current
    val shape = RoundedCornerShape(6.dp)
    val corner = with(density) { Offset(confirm.rowBounds.right - 12.dp.toPx(), confirm.rowBounds.top - 12.dp.toPx()) }
    Anchored(corner, fromBottomEnd = true) {
        Row(
            Modifier
                .shadow(10.dp, shape)
                .clip(shape)
                .background(colors.panelSolid)
                .border(1.dp, colors.border, shape)
                .padding(4.dp),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(4.dp),
        ) {
            Text(t("Delete?"), color = colors.textMuted, fontSize = 10.sp, modifier = Modifier.padding(horizontal = 4.dp))
            SmallAction(t("Yes"), colors.danger, bordered = true, onClick = onYes)
            SmallAction(t("No"), colors.textDim, bordered = false, onClick = onNo)
        }
    }
}

/**
 * Places [content] at [at] inside the overlay, kept 8 dp from its edges; [fromBottomEnd] puts
 * its bottom-right corner there instead of its top-left.
 */
@Composable
fun Anchored(at: Offset, fromBottomEnd: Boolean = false, content: @Composable () -> Unit) {
    val margin = with(LocalDensity.current) { 8.dp.roundToPx() }
    Layout(content, Modifier.fillMaxSize()) { measurables, constraints ->
        val bounds = IntSize(constraints.maxWidth, constraints.maxHeight)
        val inner = Constraints(maxWidth = (bounds.width - 2 * margin).coerceAtLeast(0), maxHeight = (bounds.height - 2 * margin).coerceAtLeast(0))
        val placeable = measurables.firstOrNull()?.measure(inner)
        layout(bounds.width, bounds.height) {
            placeable?.let {
                val size = IntSize(it.width, it.height)
                val start = if (fromBottomEnd) Offset(at.x - it.width, at.y - it.height) else at
                it.place(menuOrigin(start, size, bounds, margin))
            }
        }
    }
}
