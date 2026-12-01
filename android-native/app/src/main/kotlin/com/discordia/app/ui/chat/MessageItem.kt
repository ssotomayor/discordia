package com.discordia.app.ui.chat

import androidx.compose.animation.core.Animatable
import androidx.compose.animation.core.tween
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.gestures.detectTapGestures
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.interaction.collectIsFocusedAsState
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.aspectRatio
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.BasicTextField
import androidx.compose.foundation.text.KeyboardActions
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.foundation.text.appendInlineContent
import androidx.compose.material3.Icon
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Rect
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.hapticfeedback.HapticFeedbackType
import androidx.compose.ui.input.key.Key
import androidx.compose.ui.input.key.KeyEventType
import androidx.compose.ui.input.key.isShiftPressed
import androidx.compose.ui.input.key.key
import androidx.compose.ui.input.key.onPreviewKeyEvent
import androidx.compose.ui.input.key.type
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.layout.LayoutCoordinates
import androidx.compose.ui.layout.boundsInRoot
import androidx.compose.ui.layout.onGloballyPositioned
import androidx.compose.ui.platform.LocalHapticFeedback
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.selected
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.semantics.stateDescription
import androidx.compose.ui.text.AnnotatedString
import androidx.compose.ui.text.SpanStyle
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.buildAnnotatedString
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.text.style.TextDecoration
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.text.withStyle
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.em
import androidx.compose.ui.unit.sp
import com.discordia.app.i18n.LocalI18n
import com.discordia.app.i18n.t
import com.discordia.app.model.Delivery
import com.discordia.app.model.FileRef
import com.discordia.app.model.ImageRef
import com.discordia.app.model.MessageRow
import com.discordia.app.model.ReactionChip
import com.discordia.app.model.ReplyPreview
import com.discordia.app.theme.Ember
import com.discordia.app.theme.MonoFamily
import com.discordia.app.ui.components.AvatarPlaceholder
import com.discordia.app.ui.components.DxIcons
import java.time.ZoneId
import kotlin.math.abs
import kotlinx.coroutines.delay

/** What a row asks of the page; one instance for the whole list. */
class RowActions(
    val onLongPress: (MessageRow, Offset, Rect) -> Unit,
    val onSwipeReply: (MessageRow) -> Unit,
    val onReaction: (MessageRow, String) -> Unit,
    val onJump: (String) -> Unit,
    val onLink: (String) -> Unit,
    val onRetry: (MessageRow) -> Unit,
    /** The avatar opens the author's profile card, as `chat.rs` does; a mention opens nothing. */
    val onAuthor: (String) -> Unit,
    val onEditChange: (String) -> Unit,
    val onEditSave: (MessageRow) -> Unit,
    val onEditCancel: () -> Unit,
)

/** One history row with the dividers above it: `MessagePage`'s loop body and `MessageRow`. */
@Composable
fun MessageItem(
    place: RowPlace,
    unreadHere: Boolean,
    day: String?,
    customEmoji: Set<String>,
    editText: String?,
    highlighted: Boolean,
    flash: Animatable<Float, *>?,
    zone: ZoneId,
    actions: RowActions,
) {
    val row = place.row
    val expires = row.expiresAtMillis
    var expired by remember(expires) { mutableStateOf(expires != null && System.currentTimeMillis() >= expires) }
    LaunchedEffect(expires) {
        if (expires != null && !expired) {
            delay(expires - System.currentTimeMillis())
            expired = true
        }
    }
    Column(Modifier.fillMaxWidth()) {
        if (unreadHere) UnreadDivider()
        if (day != null) DayDivider(day)
        if (expired) return@Column
        row.reply?.let { ReplyQuote(it) { actions.onJump(it.messageId) } }
        MessageBody(row, place.grouped, customEmoji, editText, highlighted, flash, zone, actions)
    }
}

@Composable
private fun UnreadDivider() {
    val colors = Ember.colors
    Row(
        Modifier.fillMaxWidth().padding(start = 16.dp, end = 16.dp, top = 10.dp, bottom = 6.dp),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(8.dp),
    ) {
        Box(Modifier.weight(1f).heightIn(min = 1.dp, max = 1.dp).background(colors.danger))
        Text(t("New messages").uppercase(), color = colors.danger, fontSize = 10.sp, fontWeight = FontWeight.SemiBold, letterSpacing = 0.05.em)
    }
}

@Composable
private fun DayDivider(label: String) {
    val colors = Ember.colors
    Row(
        Modifier.fillMaxWidth().padding(start = 16.dp, end = 16.dp, top = 14.dp, bottom = 10.dp),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(12.dp),
    ) {
        Box(Modifier.weight(1f).heightIn(min = 1.dp, max = 1.dp).background(colors.border))
        Text(label.uppercase(), color = colors.textDim, fontSize = 10.sp, letterSpacing = 0.05.em)
        Box(Modifier.weight(1f).heightIn(min = 1.dp, max = 1.dp).background(colors.border))
    }
}

/** `.dxf-reply-quote` over its spine, which runs from the quote down to the reply's avatar. */
@Composable
private fun ReplyQuote(quote: ReplyPreview, onJump: () -> Unit) {
    val colors = Ember.colors
    Row(Modifier.fillMaxWidth().padding(start = 16.dp, end = 16.dp, top = 4.dp)) {
        Box(
            Modifier
                .width(36.dp)
                .heightIn(min = 20.dp)
                .drawBehind {
                    val stroke = 2.dp.toPx()
                    val radius = 6.dp.toPx()
                    val x = 17.dp.toPx() + stroke / 2
                    val y = size.height / 2
                    val path = Path().apply {
                        moveTo(x, size.height + 2.dp.toPx())
                        lineTo(x, y + radius)
                        cubicTo(x, y, x, y, x + radius, y)
                        lineTo(size.width + 10.dp.toPx(), y)
                    }
                    drawPath(path, colors.borderStrong, style = Stroke(width = stroke))
                },
        )
        Row(
            Modifier
                .padding(start = 12.dp)
                .weight(1f, fill = false)
                .clip(RoundedCornerShape(4.dp))
                .clickable(role = Role.Button, onClickLabel = t("Jump to message"), onClick = onJump),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(4.dp),
        ) {
            AvatarPlaceholder(quote.authorName, size = 16.dp, fontSize = 8f)
            Text(
                "@" + quote.authorName,
                color = Color(quote.nameColor),
                fontSize = 12.sp,
                fontWeight = FontWeight.SemiBold,
                maxLines = 1,
            )
            Text(
                quote.excerpt,
                color = colors.textMuted,
                fontSize = 12.sp,
                maxLines = 1,
                overflow = TextOverflow.Ellipsis,
            )
        }
    }
}

@Composable
private fun MessageBody(
    row: MessageRow,
    grouped: Boolean,
    customEmoji: Set<String>,
    editText: String?,
    highlighted: Boolean,
    flash: Animatable<Float, *>?,
    zone: ZoneId,
    actions: RowActions,
) {
    val colors = Ember.colors
    val haptics = LocalHapticFeedback.current
    val swipe = remember { SwipeState() }
    var coordinates by remember { mutableStateOf<LayoutCoordinates?>(null) }
    var pressed by remember { mutableStateOf(false) }
    val latest by rememberUpdatedState(row)
    val editing = editText != null
    // Only a message arriving now slides in: history opening is already there.
    val arriving = remember { Animatable(if (abs(System.currentTimeMillis() - row.createdAtMillis) < 10_000) 0f else 1f) }
    LaunchedEffect(Unit) { if (arriving.value < 1f) arriving.animateTo(1f, tween(160)) }
    val swipeInput = rememberSwipeToReply(swipe, enabled = !editing) { actions.onSwipeReply(latest) }

    Box(Modifier.fillMaxWidth()) {
        Row(
            Modifier
                .fillMaxWidth()
                .onGloballyPositioned { coordinates = it }
                .then(swipeInput)
                .pointerInput(editing) {
                    if (editing) return@pointerInput
                    detectTapGestures(
                        onPress = {
                            pressed = true
                            tryAwaitRelease()
                            pressed = false
                        },
                        onLongPress = { at ->
                            coordinates?.let { coords ->
                                haptics.performHapticFeedback(HapticFeedbackType.LongPress)
                                actions.onLongPress(latest, coords.localToRoot(at), coords.boundsInRoot())
                            }
                        },
                    )
                }
                .graphicsLayer {
                    translationX = swipe.offset.value
                    alpha = arriving.value
                    translationY = (1f - arriving.value) * 5.dp.toPx()
                }
                .drawBehind {
                    val glow = flash?.value ?: 0f
                    if (glow > 0f) drawRect(colors.accentSoft.copy(alpha = colors.accentSoft.alpha * glow))
                    val tint = when {
                        highlighted || pressed -> 0.14f
                        row.mentionsMe -> 0.06f
                        else -> 0f
                    }
                    if (tint > 0f) {
                        drawRect(colors.accent.copy(alpha = tint))
                        drawRect(colors.accent, size = Size(2.dp.toPx(), size.height))
                    }
                }
                .padding(horizontal = 16.dp, vertical = 2.dp),
            horizontalArrangement = Arrangement.spacedBy(12.dp),
        ) {
            if (grouped) {
                Box(Modifier.width(36.dp))
            } else {
                AvatarPlaceholder(
                    row.authorName,
                    size = 36.dp,
                    fontSize = 14f,
                    modifier = Modifier
                        .padding(top = 2.dp)
                        .clip(RoundedCornerShape(6.dp))
                        .clickable(role = Role.Button, onClickLabel = t("Click to view profile")) { actions.onAuthor(row.authorPubkey) },
                )
            }
            Column(Modifier.weight(1f)) {
                if (!grouped) Header(row, zone)
                if (editText != null) {
                    EditBox(row, editText, actions)
                } else {
                    Body(row, customEmoji, zone, actions)
                }
            }
        }
        ReplyGlyph(swipe, Modifier.align(Alignment.CenterEnd))
    }
}

/** `mobile.css` `.dxf-swiping::after`: the reply glyph uncovered as the row moves left. */
@Composable
private fun ReplyGlyph(swipe: SwipeState, modifier: Modifier) {
    val colors = Ember.colors
    Box(
        modifier
            .graphicsLayer {
                val progress = swipe.progress.value
                alpha = progress
                val scale = 0.6f + 0.4f * progress
                scaleX = scale
                scaleY = scale
                translationX = swipe.offset.value / 2 + 18.dp.toPx()
            }
            .size(36.dp)
            .clip(CircleShape)
            .background(if (swipe.armed) colors.accentSoft else colors.panelSolid)
            .border(1.dp, if (swipe.armed) colors.accent else colors.border, CircleShape),
        contentAlignment = Alignment.Center,
    ) {
        Text("↩", color = if (swipe.armed) colors.accent else colors.textMuted, fontSize = 18.sp, lineHeight = 18.sp)
    }
}

@Composable
private fun Header(row: MessageRow, zone: ZoneId) {
    val colors = Ember.colors
    Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(8.dp)) {
        Text(
            buildAnnotatedString {
                append(row.authorName)
                withStyle(SpanStyle(color = colors.textDim, fontFamily = MonoFamily, fontSize = 10.sp, fontWeight = FontWeight.Normal)) {
                    append(" #" + discriminator(row.authorPubkey))
                }
            },
            color = Color(row.nameColor),
            fontSize = 14.sp,
            fontWeight = FontWeight.SemiBold,
            maxLines = 1,
            overflow = TextOverflow.Ellipsis,
            modifier = Modifier.weight(1f, fill = false),
        )
        if (row.bot) {
            Text(
                t("Bot").uppercase(),
                color = colors.accent,
                fontSize = 8.sp,
                fontWeight = FontWeight.Bold,
                letterSpacing = 0.05.em,
                modifier = Modifier
                    .clip(RoundedCornerShape(3.dp))
                    .background(colors.accentSoft)
                    .padding(horizontal = 4.dp, vertical = 1.dp),
            )
        }
        row.rank?.let { rank ->
            Text(rank.emoji, fontSize = 12.sp, modifier = Modifier.semantics { contentDescription = rank.name })
        }
        Text(clockTime(row.createdAtMillis, zone), color = colors.textDim, fontSize = 10.sp)
    }
}

/** `identity::discriminator`: a key's last four characters. */
fun discriminator(pubkey: String): String = if (pubkey.length <= 4) pubkey else pubkey.takeLast(4)

@Composable
private fun Body(row: MessageRow, customEmoji: Set<String>, zone: ZoneId, actions: RowActions) {
    val colors = Ember.colors
    // A phone dims a DM still on its way instead of drawing the clock, and draws nothing once accepted.
    val dim = row.delivery == Delivery.Pending
    val failed = row.delivery == Delivery.Failed
    if (row.content.isNotEmpty() && row.card == null) {
        val editedLabel = row.editedAtMillis?.let { t("Edited {0}", editedTime(it, zone)) }
        val suffix = editedSuffix(row, t("(edited)"), colors.textDim)
        Row(verticalAlignment = Alignment.Bottom, horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            MessageContent(
                row,
                customEmoji,
                suffix,
                actions.onLink,
                Modifier
                    .weight(1f)
                    .graphicsLayer { alpha = if (dim) 0.6f else 1f }
                    .then(if (editedLabel != null) Modifier.semantics { stateDescription = editedLabel } else Modifier),
            )
            if (failed) FailedMark { actions.onRetry(row) }
        }
    } else if (failed) {
        Box(Modifier.fillMaxWidth().padding(top = 2.dp), contentAlignment = Alignment.CenterEnd) { FailedMark { actions.onRetry(row) } }
    }
    row.card?.let { CardSeam(row.content) }
    if (row.pinned) Text(t("📌 Pinned"), color = colors.textDim, fontSize = 12.sp)
    row.attachment?.let { FileCard(it, zone) }
    row.image?.let { ImageSeam(it) }
    if (row.reactions.isNotEmpty()) Reactions(row, customEmoji, actions)
}

/** " (edited)", and the clock while the edit waits for its echo, in the line's own run. */
private fun editedSuffix(row: MessageRow, edited: String, dim: Color): AnnotatedString? {
    if (row.editedAtMillis == null && !row.editPending) return null
    return buildAnnotatedString {
        withStyle(SpanStyle(color = dim, fontSize = 10.sp)) {
            if (row.editedAtMillis != null) append(" $edited")
        }
        if (row.editPending) {
            append(" ")
            appendInlineContent(SAVING_ID, "…")
        }
    }
}

@Composable
private fun FailedMark(onRetry: () -> Unit) {
    val colors = Ember.colors
    Row(verticalAlignment = Alignment.CenterVertically) {
        Text(t("Not accepted · "), color = colors.danger, fontSize = 10.sp)
        Text(
            t("Retry"),
            color = colors.danger,
            fontSize = 10.sp,
            textDecoration = TextDecoration.Underline,
            modifier = Modifier.clickable(role = Role.Button, onClick = onRetry),
        )
    }
}

/** A poll's or an event notice's card comes with its own step; until then its title shows framed. */
@Composable
private fun CardSeam(title: String) {
    val colors = Ember.colors
    val shape = RoundedCornerShape(12.dp)
    Text(
        title,
        color = colors.text,
        fontSize = 13.sp,
        fontWeight = FontWeight.SemiBold,
        modifier = Modifier
            .padding(top = 8.dp)
            .widthIn(max = 448.dp)
            .fillMaxWidth()
            .clip(shape)
            .background(colors.panel2)
            .border(1.dp, colors.border, shape)
            .padding(12.dp),
    )
}

/** `.dxf-file-card` without its download button, which comes with the media pipeline. */
@Composable
private fun FileCard(file: FileRef, zone: ZoneId) {
    val colors = Ember.colors
    val shape = RoundedCornerShape(12.dp)
    val expired = file.expiresAtMillis?.let { it <= System.currentTimeMillis() } == true
    Row(
        Modifier
            .padding(top = 8.dp)
            .widthIn(max = 448.dp)
            .fillMaxWidth()
            .clip(shape)
            .background(colors.panel2)
            .border(1.dp, colors.border, shape)
            .padding(12.dp)
            .semantics(mergeDescendants = true) {},
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(12.dp),
    ) {
        Column(
            Modifier
                .size(width = 44.dp, height = 52.dp)
                .clip(RoundedCornerShape(8.dp))
                .background(if (expired) colors.panel else colors.accentSoft),
            horizontalAlignment = Alignment.CenterHorizontally,
            verticalArrangement = Arrangement.spacedBy(4.dp, Alignment.CenterVertically),
        ) {
            val tint = if (expired) colors.textDim else colors.accent
            Icon(DxIcons.File, contentDescription = null, tint = tint, modifier = Modifier.size(22.dp))
            Text(fileType(file.name), color = tint, fontSize = 9.sp, fontWeight = FontWeight.Bold, letterSpacing = 0.04.em)
        }
        Column(Modifier.weight(1f)) {
            Text(
                file.name,
                color = colors.text,
                fontSize = 13.sp,
                fontWeight = FontWeight.SemiBold,
                maxLines = 2,
                overflow = TextOverflow.Ellipsis,
                modifier = Modifier.semantics { contentDescription = file.name },
            )
            Row(Modifier.padding(top = 4.dp), horizontalArrangement = Arrangement.spacedBy(10.dp)) {
                Text(fileSize(file.bytes), color = colors.textDim, fontSize = 11.sp)
                when {
                    expired -> Text(t("File expired"), color = colors.danger, fontSize = 11.sp)
                    file.expiresAtMillis != null -> Text(t("Expires {0}", fileExpiry(file.expiresAtMillis, zone)), color = colors.textDim, fontSize = 11.sp)
                }
            }
        }
    }
}

/**
 * `ChatImage` before its picture resolves, which is all it can be until the image pipeline
 * reads [ImageRef.media]: the frame the picture will fill, so nothing moves when it does.
 */
@Composable
private fun ImageSeam(image: ImageRef) {
    val colors = Ember.colors
    val frame = imageFrame(image.width, image.height)
    val shape = RoundedCornerShape(8.dp)
    val sized = if (frame != null) {
        Modifier.widthIn(max = frame.first.dp).fillMaxWidth().aspectRatio(frame.second)
    } else {
        Modifier.widthIn(max = 280.dp).fillMaxWidth().heightIn(min = 240.dp, max = 240.dp)
    }
    Box(
        Modifier
            .padding(top = 4.dp)
            .then(sized)
            .then(
                if (image.sticker) {
                    Modifier
                } else {
                    Modifier.clip(shape).background(colors.panel2).border(1.dp, colors.borderStrong, shape)
                },
            ),
        contentAlignment = Alignment.Center,
    ) {
        if (!image.sticker) Text(t("Loading image…"), color = colors.textDim, fontSize = 10.sp)
    }
    image.name?.let {
        Text(it, color = colors.textDim, fontSize = 10.sp, modifier = Modifier.padding(top = 4.dp).widthIn(max = 320.dp))
    }
}

@OptIn(ExperimentalLayoutApi::class)
@Composable
private fun Reactions(row: MessageRow, customEmoji: Set<String>, actions: RowActions) {
    FlowRow(
        Modifier.padding(top = 4.dp),
        horizontalArrangement = Arrangement.spacedBy(4.dp),
        verticalArrangement = Arrangement.spacedBy(4.dp),
    ) {
        for (reaction in row.reactions) {
            ReactionPill(reaction, customEmoji) { actions.onReaction(row, reaction.emoji) }
        }
    }
}

@Composable
private fun ReactionPill(reaction: ReactionChip, customEmoji: Set<String>, onClick: () -> Unit) {
    val colors = Ember.colors
    val i18n = LocalI18n.current
    val shape = RoundedCornerShape(8.dp)
    val who = reactorsLabel(reaction.mine, reaction.others, reaction.count, i18n)
    val label = "${reaction.emoji} ${reaction.count}: $who"
    Row(
        Modifier
            .heightIn(min = 24.dp)
            .clip(shape)
            .background(if (reaction.mine) colors.accentSoft else colors.panel2)
            .border(1.dp, if (reaction.mine) colors.accent else colors.border, shape)
            .clickable(role = Role.Button, onClick = onClick)
            .semantics(mergeDescendants = true) {
                contentDescription = label
                selected = reaction.mine
            }
            .padding(horizontal = 6.dp, vertical = 2.dp),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(4.dp),
    ) {
        EmojiGlyph(reaction.emoji, customEmoji, size = 21.6f)
        Text(
            reaction.count.toString(),
            color = if (reaction.mine) colors.accent else colors.textMuted,
            fontSize = 10.sp,
        )
    }
}

/** One emoji outside a message's text: a custom `:code:` as its seam box, anything else as a glyph. */
@Composable
fun EmojiGlyph(emoji: String, customEmoji: Set<String>, size: Float) {
    val code = emoji.removeSurrounding(":").takeIf { emoji.length > 2 && emoji.startsWith(":") && emoji.endsWith(":") }
    if (code != null && code in customEmoji) {
        CustomEmojiSeam(code, Modifier.size(size.dp))
    } else {
        Text(emoji, fontSize = size.sp, lineHeight = size.sp)
    }
}

/** The inline editor `editing` opens in place of the text. */
@Composable
private fun EditBox(row: MessageRow, text: String, actions: RowActions) {
    val colors = Ember.colors
    val focus = remember { FocusRequester() }
    val interaction = remember { MutableInteractionSource() }
    val focused by interaction.collectIsFocusedAsState()
    val shape = RoundedCornerShape(8.dp)
    LaunchedEffect(Unit) { focus.requestFocus() }
    Column(Modifier.padding(top = 2.dp), verticalArrangement = Arrangement.spacedBy(4.dp)) {
        BasicTextField(
            value = text,
            onValueChange = { actions.onEditChange(it.take(MAX_EDIT_CHARS)) },
            modifier = Modifier
                .fillMaxWidth()
                .focusRequester(focus)
                .onPreviewKeyEvent { event ->
                    if (event.type != KeyEventType.KeyDown) return@onPreviewKeyEvent false
                    when {
                        event.key == Key.Enter && !event.isShiftPressed -> { actions.onEditSave(row); true }
                        event.key == Key.Escape -> { actions.onEditCancel(); true }
                        else -> false
                    }
                }
                .clip(shape)
                .background(colors.panel2)
                .border(1.dp, if (focused) colors.accent else colors.borderStrong, shape)
                .padding(horizontal = 10.dp, vertical = 6.dp),
            textStyle = TextStyle(color = colors.text, fontSize = 14.sp, lineHeight = 1.625.em),
            cursorBrush = SolidColor(colors.accent),
            maxLines = 8,
            keyboardOptions = KeyboardOptions(imeAction = ImeAction.Done),
            keyboardActions = KeyboardActions(onDone = { actions.onEditSave(row) }),
            interactionSource = interaction,
        )
        Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            Text(t("Enter save · Shift+Enter new line · Esc cancel"), color = colors.textDim, fontSize = 10.sp, modifier = Modifier.weight(1f))
            SmallAction(t("Cancel"), colors.textDim, bordered = false, onClick = actions.onEditCancel)
            SmallAction(t("Save"), colors.accent, bordered = true) { actions.onEditSave(row) }
        }
    }
}

/** The editor's textarea `maxlength`. */
private const val MAX_EDIT_CHARS = 2000

@Composable
fun SmallAction(label: String, color: Color, bordered: Boolean, onClick: () -> Unit) {
    val colors = Ember.colors
    val shape = RoundedCornerShape(4.dp)
    Box(
        Modifier
            .heightIn(min = 24.dp)
            .clip(shape)
            .then(if (bordered) Modifier.border(1.dp, colors.border, shape) else Modifier)
            .clickable(role = Role.Button, onClick = onClick)
            .padding(horizontal = 8.dp),
        contentAlignment = Alignment.Center,
    ) {
        Text(label.uppercase(), color = color, fontSize = 10.sp, letterSpacing = 0.05.em)
    }
}
