package com.gromi.app.ui.chat

import android.content.ClipboardManager
import android.content.Context
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.interaction.collectIsFocusedAsState
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.sizeIn
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.BasicTextField
import androidx.compose.foundation.text.KeyboardActions
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Icon
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.shadow
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.geometry.Rect
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.input.key.Key
import androidx.compose.ui.input.key.KeyEventType
import androidx.compose.ui.input.key.isShiftPressed
import androidx.compose.ui.input.key.key
import androidx.compose.ui.input.key.onPreviewKeyEvent
import androidx.compose.ui.input.key.type
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalSoftwareKeyboardController
import androidx.compose.ui.platform.LocalTextToolbar
import androidx.compose.ui.platform.TextToolbar
import androidx.compose.ui.platform.TextToolbarStatus
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.selected
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.AnnotatedString
import androidx.compose.ui.text.SpanStyle
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.buildAnnotatedString
import androidx.compose.ui.text.font.FontStyle
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.text.input.OffsetMapping
import androidx.compose.ui.text.input.TextFieldValue
import androidx.compose.ui.text.input.TransformedText
import androidx.compose.ui.text.input.VisualTransformation
import androidx.compose.ui.text.style.TextDecoration
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.em
import androidx.compose.ui.unit.sp
import com.gromi.app.i18n.t
import com.gromi.app.model.AttachmentDraft
import com.gromi.app.model.ChatWindow
import com.gromi.app.theme.BodyFamily
import com.gromi.app.theme.Gromi
import com.gromi.app.ui.components.Avatar
import com.gromi.app.ui.components.DxIcons
import com.gromi.app.ui.components.TouchTarget

/** `.dxf-composer`'s `max-height: 10rem`: past it the field scrolls instead of growing. */
private val FIELD_MAX = 160.dp

/** What the composer's attach flow and pickers ask of the page. */
class AttachActions(
    val onPanel: (ComposerPanel) -> Unit,
    val onRemove: (String) -> Unit,
    val onViewOnce: () -> Unit,
    val onEnlarge: (AttachmentDraft) -> Unit,
    val onPasteImage: () -> Unit,
)

/** `Composer` on a phone: reply bar, format bar on a selection, then attach, field, emoji, GIF, sticker and send. */
@Composable
fun Composer(
    reconnecting: Boolean,
    window: ChatWindow,
    draft: TextFieldValue,
    reply: ReplyDraft?,
    error: String?,
    focusRequests: Int,
    suggesting: Boolean,
    chipCodes: Set<String>,
    attach: AttachState,
    panel: ComposerPanel?,
    onDraft: (TextFieldValue) -> Unit,
    onSend: () -> Unit,
    onPick: () -> Unit,
    onMove: (down: Boolean) -> Unit,
    onDismissSuggestions: () -> Unit,
    onFormat: (Format) -> Unit,
    onCancelReply: () -> Unit,
    attachActions: AttachActions,
) {
    if (!window.canSend) {
        ReadOnly(reconnecting)
        return
    }
    val colors = Gromi.colors
    val focus = remember { FocusRequester() }
    val keyboard = LocalSoftwareKeyboardController.current
    val handled = rememberSaveable { mutableIntStateOf(focusRequests) }
    LaunchedEffect(focusRequests) {
        if (focusRequests != handled.intValue) {
            handled.intValue = focusRequests
            focus.requestFocus()
            keyboard?.show()
        }
    }
    val enter = {
        if (suggesting) onPick() else onSend()
    }
    Column(Modifier.fillMaxWidth().padding(horizontal = 12.dp, vertical = 8.dp)) {
        reply?.let { ReplyBar(it, window, onCancelReply) }
        // A phone's row has no room for another button, so the bar comes with a selection.
        if (!draft.selection.collapsed) FormatBar(onFormat)
        error?.let { Text(it, color = colors.danger, fontSize = 10.sp, modifier = Modifier.padding(bottom = 8.dp)) }
        PendingAttachment(attach, window.isDm, attachActions.onRemove, attachActions.onViewOnce, attachActions.onEnlarge)
        val interaction = remember { MutableInteractionSource() }
        val focused by interaction.collectIsFocusedAsState()
        val shape = RoundedCornerShape(12.dp)
        Row(
            Modifier
                .fillMaxWidth()
                .heightIn(min = TouchTarget)
                .clip(shape)
                .background(colors.panel)
                .border(1.dp, if (focused) colors.accent else colors.borderStrong, shape)
                .padding(start = 8.dp, end = 10.dp, top = 7.dp, bottom = 7.dp),
            verticalAlignment = Alignment.Bottom,
            horizontalArrangement = Arrangement.spacedBy(8.dp),
        ) {
            ToolButton(DxIcons.Plus, t("Attach"), active = panel == ComposerPanel.Attach) { attachActions.onPanel(ComposerPanel.Attach) }
            val label = t("Message {0}", (if (window.isDm) "@" else "#") + window.name)
            val chipStyle = SpanStyle(color = colors.accentStrong, background = colors.accentSoft)
            val chips = remember(chipCodes, chipStyle) { ChipTransformation(chipCodes, chipStyle) }
            val context = LocalContext.current
            val platformToolbar = LocalTextToolbar.current
            val toolbar = remember(platformToolbar, context) {
                ImagePasteToolbar(platformToolbar, { clipboardHasImage(context) }, attachActions.onPasteImage)
            }
            CompositionLocalProvider(LocalTextToolbar provides toolbar) {
                BasicTextField(
                    value = draft,
                    onValueChange = onDraft,
                    modifier = Modifier
                        .weight(1f)
                        .heightIn(min = 32.dp, max = FIELD_MAX)
                        .focusRequester(focus)
                        .onPreviewKeyEvent { event ->
                            if (event.type != KeyEventType.KeyDown) return@onPreviewKeyEvent false
                            when {
                                event.key == Key.Enter && !event.isShiftPressed -> { enter(); true }
                                suggesting && (event.key == Key.DirectionUp || event.key == Key.DirectionDown) -> {
                                    onMove(event.key == Key.DirectionDown)
                                    true
                                }
                                suggesting && event.key == Key.Tab -> { onPick(); true }
                                suggesting && event.key == Key.Escape -> { onDismissSuggestions(); true }
                                else -> false
                            }
                        },
                    textStyle = TextStyle(color = colors.text, fontFamily = BodyFamily, fontSize = 14.sp, lineHeight = 21.sp),
                    cursorBrush = SolidColor(colors.accent),
                    keyboardOptions = KeyboardOptions(imeAction = ImeAction.Send),
                    keyboardActions = KeyboardActions(onSend = { enter() }),
                    visualTransformation = chips,
                    interactionSource = interaction,
                    decorationBox = { field ->
                        Box(Modifier.padding(vertical = 5.5.dp), contentAlignment = Alignment.CenterStart) {
                            if (draft.text.isEmpty()) {
                                Text(label, color = colors.textDim, fontSize = 14.sp, maxLines = 1, overflow = TextOverflow.Ellipsis)
                            }
                            field()
                        }
                    },
                )
            }
            ToolButton(DxIcons.Smile, t("Emoji"), active = panel == ComposerPanel.Emoji) { attachActions.onPanel(ComposerPanel.Emoji) }
            if (window.gifs) GifButton(active = panel == ComposerPanel.Gifs) { attachActions.onPanel(ComposerPanel.Gifs) }
            if (window.stickers) {
                ToolButton(DxIcons.Sticker, t("Stickers"), active = panel == ComposerPanel.Stickers) { attachActions.onPanel(ComposerPanel.Stickers) }
            }
            // Shown only with something to send; Enter already sends, and it never takes focus from the field.
            if (draft.text.isNotBlank() || attach.drafts.isNotEmpty()) SendButton(onSend)
        }
    }
}

/** Without reading the clip itself, which would raise Android's "pasted from your clipboard" notice. */
private fun clipboardHasImage(context: Context): Boolean {
    val clipboard = context.getSystemService(ClipboardManager::class.java) ?: return false
    return clipboard.primaryClipDescription?.hasMimeType("image/*") == true
}

/**
 * `PASTE_JS`: a picture on the clipboard is attached, not pasted as text. The long-press menu's
 * Paste is the only way in on a phone, so the platform toolbar is wrapped rather than replaced.
 */
private class ImagePasteToolbar(
    private val platform: TextToolbar,
    private val hasImage: () -> Boolean,
    private val onPasteImage: () -> Unit,
) : TextToolbar {
    override val status: TextToolbarStatus get() = platform.status

    override fun hide() = platform.hide()

    override fun showMenu(
        rect: Rect,
        onCopyRequested: (() -> Unit)?,
        onPasteRequested: (() -> Unit)?,
        onCutRequested: (() -> Unit)?,
        onSelectAllRequested: (() -> Unit)?,
    ) {
        val pasteImage: () -> Unit = {
            onPasteImage()
            platform.hide()
        }
        val paste = if (hasImage()) pasteImage else onPasteRequested
        platform.showMenu(rect, onCopyRequested, paste, onCutRequested, onSelectAllRequested)
    }
}

@Composable
private fun ReadOnly(reconnecting: Boolean) {
    val colors = Gromi.colors
    val shape = RoundedCornerShape(8.dp)
    Row(
        Modifier
            .fillMaxWidth()
            .padding(start = 12.dp, end = 12.dp, bottom = 12.dp)
            .clip(shape)
            .border(1.dp, colors.border, shape)
            .padding(horizontal = 12.dp, vertical = 8.dp),
        horizontalArrangement = Arrangement.spacedBy(8.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        if (!reconnecting) Text("🔒", fontSize = 12.sp)
        Text(if (reconnecting) t("Reconnecting…") else t("This channel is read-only."), color = colors.textDim, fontSize = 12.sp)
    }
}

@Composable
private fun ReplyBar(reply: ReplyDraft, window: ChatWindow, onCancel: () -> Unit) {
    val colors = Gromi.colors
    val shape = RoundedCornerShape(topStart = 6.dp, topEnd = 6.dp)
    // The name is read again from the row while it is held (trap 8).
    val name = window.rows.firstOrNull { it.id == reply.messageId }?.authorName ?: reply.authorName
    Row(
        Modifier
            .padding(bottom = 4.dp)
            .fillMaxWidth()
            .clip(shape)
            .background(colors.panelSolid)
            .border(1.dp, colors.border, shape)
            .padding(start = 8.dp),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(8.dp),
    ) {
        Text("↩", color = colors.textDim.copy(alpha = 0.6f), fontSize = 11.sp)
        Text(t("Replying to"), color = colors.textMuted, fontSize = 11.sp, maxLines = 1)
        Text(name, color = colors.accentStrong, fontSize = 11.sp, fontWeight = FontWeight.Medium, maxLines = 1)
        Text(
            reply.excerpt,
            color = colors.textDim,
            fontSize = 11.sp,
            maxLines = 1,
            overflow = TextOverflow.Ellipsis,
            modifier = Modifier.weight(1f),
        )
        val cancel = t("Cancel reply")
        Box(
            Modifier
                .sizeIn(minWidth = 36.dp, minHeight = 36.dp)
                .clickable(role = Role.Button, onClickLabel = cancel, onClick = onCancel)
                .semantics { contentDescription = cancel },
            contentAlignment = Alignment.Center,
        ) {
            Text("✕", color = colors.textDim, fontSize = 12.sp)
        }
    }
}

/** `.dxf-format-bar`: marks around the selection, as the desktop toolbar and shortcuts put them. */
@Composable
private fun FormatBar(onFormat: (Format) -> Unit) {
    val label = t("Text formatting")
    Row(
        Modifier.padding(bottom = 6.dp).semantics { contentDescription = label },
        horizontalArrangement = Arrangement.spacedBy(4.dp),
    ) {
        FormatButton(AnnotatedString("B", SpanStyle(fontWeight = FontWeight.Bold)), t("Bold")) { onFormat(Format.Bold) }
        FormatButton(AnnotatedString("I", SpanStyle(fontStyle = FontStyle.Italic)), t("Italic")) { onFormat(Format.Italic) }
        FormatButton(AnnotatedString("U", SpanStyle(textDecoration = TextDecoration.Underline)), t("Underline")) { onFormat(Format.Underline) }
        FormatButton(AnnotatedString("S", SpanStyle(textDecoration = TextDecoration.LineThrough)), t("Strikethrough")) { onFormat(Format.Strike) }
        FormatButton(AnnotatedString(t("Spoiler")), t("Spoiler: hidden until pressed")) { onFormat(Format.Spoiler) }
    }
}

@Composable
private fun FormatButton(text: AnnotatedString, label: String, onClick: () -> Unit) {
    val colors = Gromi.colors
    val shape = RoundedCornerShape(6.dp)
    Box(
        Modifier
            .sizeIn(minWidth = 40.dp, minHeight = 36.dp)
            .clip(shape)
            .background(colors.panel2)
            .border(1.dp, colors.border, shape)
            .clickable(role = Role.Button, onClickLabel = label, onClick = onClick)
            .semantics { contentDescription = label }
            .padding(horizontal = 8.dp),
        contentAlignment = Alignment.Center,
    ) {
        Text(text, color = colors.textMuted, fontSize = 14.sp)
    }
}

/** The composer's 32 px square buttons; one whose popover is open wears the accent. */
@Composable
private fun ToolButton(icon: ImageVector, label: String, active: Boolean = false, onClick: () -> Unit) {
    ToolFrame(label, active, onClick) { tint ->
        Icon(icon, contentDescription = null, tint = tint, modifier = Modifier.size(16.dp))
    }
}

/** `icons::GIF` draws its letters as SVG text, which a vector cannot hold. */
@Composable
private fun GifButton(active: Boolean, onClick: () -> Unit) {
    ToolFrame(t("GIFs"), active, onClick) { tint ->
        Box(contentAlignment = Alignment.Center) {
            Icon(DxIcons.GifFrame, contentDescription = null, tint = tint, modifier = Modifier.size(16.dp))
            Text("GIF", color = tint, fontSize = 5.sp, fontWeight = FontWeight.Bold, lineHeight = 5.sp)
        }
    }
}

@Composable
private fun ToolFrame(label: String, active: Boolean, onClick: () -> Unit, content: @Composable (Color) -> Unit) {
    val colors = Gromi.colors
    val shape = RoundedCornerShape(8.dp)
    Box(
        Modifier
            .size(32.dp)
            .clip(shape)
            .background(colors.panel2)
            .border(1.dp, if (active) colors.accent else colors.border, shape)
            .clickable(role = Role.Button, onClickLabel = label, onClick = onClick)
            .semantics {
                contentDescription = label
                selected = active
            },
        contentAlignment = Alignment.Center,
    ) {
        content(if (active) colors.accent else colors.textMuted)
    }
}

@Composable
private fun SendButton(onSend: () -> Unit) {
    val colors = Gromi.colors
    val shape = RoundedCornerShape(8.dp)
    val label = t("Send")
    Box(
        Modifier
            .size(32.dp)
            .clip(shape)
            .background(Brush.horizontalGradient(listOf(colors.accentStrong, colors.accent)))
            .clickable(role = Role.Button, onClickLabel = label, onClick = onSend)
            .semantics { contentDescription = label },
        contentAlignment = Alignment.Center,
    ) {
        Icon(DxIcons.Send, contentDescription = null, tint = colors.onAccent, modifier = Modifier.size(16.dp))
    }
}

/**
 * Draws each `:code:` this conversation has a picture for as a chip, in place of the `<img>`
 * `COMPOSER_JS` inserts. Only the look changes: the text is the serialised draft.
 */
private class ChipTransformation(private val codes: Set<String>, private val style: SpanStyle) : VisualTransformation {
    override fun filter(text: AnnotatedString): TransformedText {
        val ranges = chipRanges(text.text, codes)
        if (ranges.isEmpty()) return TransformedText(text, OffsetMapping.Identity)
        val styled = buildAnnotatedString {
            append(text)
            for (range in ranges) addStyle(style, range.first, range.last + 1)
        }
        return TransformedText(styled, OffsetMapping.Identity)
    }

    override fun equals(other: Any?): Boolean = other is ChipTransformation && other.codes == codes && other.style == style

    override fun hashCode(): Int = 31 * codes.hashCode() + style.hashCode()
}

/** `.dxf-composer-suggestions`, above the composer: members for `@`, emoji for `:`. */
@Composable
fun SuggestionList(
    token: String,
    suggestions: List<Suggestion>,
    selected: Int,
    customEmoji: Set<String>,
    onPick: (Int) -> Unit,
    modifier: Modifier = Modifier,
) {
    val colors = Gromi.colors
    val shape = RoundedCornerShape(6.dp)
    Column(
        modifier
            .padding(horizontal = 12.dp)
            .padding(bottom = 8.dp)
            .fillMaxWidth()
            .heightIn(max = 360.dp)
            .shadow(10.dp, shape)
            .clip(shape)
            .background(colors.panelSolid)
            .border(1.dp, colors.border, shape)
            .verticalScroll(rememberScrollState())
            .padding(4.dp),
    ) {
        Text(
            (if (token.startsWith("@")) t("Mention a user") else t("Emoji — ↑↓ to choose, Enter or Tab to insert")).uppercase(),
            color = colors.textDim,
            fontSize = 9.sp,
            letterSpacing = 0.05.em,
            modifier = Modifier.padding(start = 8.dp, end = 8.dp, bottom = 4.dp).semantics { heading() },
        )
        suggestions.forEachIndexed { index, suggestion ->
            val chosen = index == selected
            Row(
                Modifier
                    .fillMaxWidth()
                    .heightIn(min = TouchTarget)
                    .clip(RoundedCornerShape(4.dp))
                    .background(if (chosen) colors.text.copy(alpha = 0.08f) else Color.Transparent)
                    .clickable(role = Role.Button) { onPick(index) }
                    .semantics { this.selected = chosen }
                    .padding(horizontal = 8.dp, vertical = 7.dp),
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.spacedBy(8.dp),
            ) {
                Box(Modifier.width(24.dp), contentAlignment = Alignment.Center) {
                    when (suggestion) {
                        is Suggestion.Mention -> Avatar(suggestion.avatar, suggestion.name, size = 24.dp, key = suggestion.pubkey)
                        is Suggestion.Unicode -> Text(suggestion.glyph, fontSize = 16.sp, lineHeight = 16.sp)
                        is Suggestion.Custom -> EmojiGlyph(":${suggestion.code}:", customEmoji, size = 17f)
                    }
                }
                Text(
                    suggestionLine(suggestion, colors.textDim),
                    color = if (chosen) colors.text else colors.textMuted,
                    fontSize = 12.sp,
                    maxLines = 1,
                    overflow = TextOverflow.Ellipsis,
                )
            }
        }
    }
}

private fun suggestionLine(suggestion: Suggestion, dim: Color): AnnotatedString = when (suggestion) {
    is Suggestion.Mention -> buildAnnotatedString {
        append(suggestion.name)
        pushStyle(SpanStyle(color = dim))
        append("  @${suggestion.username} · #${discriminator(suggestion.pubkey)}")
        pop()
    }
    else -> AnnotatedString(":${suggestion.name}:")
}
