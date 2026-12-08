package com.discordia.app.ui.chat

import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.aspectRatio
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.sizeIn
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.Icon
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.key
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.input.key.Key
import androidx.compose.ui.input.key.KeyEventType
import androidx.compose.ui.input.key.key
import androidx.compose.ui.input.key.onPreviewKeyEvent
import androidx.compose.ui.input.key.type
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.platform.LocalConfiguration
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.selected
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.em
import androidx.compose.ui.unit.min
import androidx.compose.ui.unit.sp
import com.discordia.app.i18n.LocalI18n
import com.discordia.app.i18n.t
import com.discordia.app.media.PictureSource
import com.discordia.app.model.AttachmentDraft
import com.discordia.app.model.Gif
import com.discordia.app.model.Sticker
import com.discordia.app.model.StickerShelf
import com.discordia.app.theme.Ember
import com.discordia.app.ui.components.PrimaryButton
import com.discordia.app.ui.components.DxIcons
import com.discordia.app.ui.components.DxTextField
import com.discordia.app.ui.components.Picture
import com.discordia.app.ui.components.PictureState
import com.discordia.app.ui.components.TouchTarget
import kotlinx.coroutines.delay

/** Every keystroke would spend the build's shared hourly GIPHY quota. */
private const val GIF_DEBOUNCE_MILLIS = 450L

private sealed interface GifResults {
    data object Loading : GifResults
    data class Ready(val gifs: List<Gif>) : GifResults
    data class Failed(val why: String) : GifResults
}

/** `GifPicker`: trending until something is typed, two columns of renditions, Powered by GIPHY. */
@Composable
fun GifPicker(search: suspend (String) -> Result<List<Gif>>, onPick: (Gif) -> Unit, onClose: () -> Unit, modifier: Modifier = Modifier) {
    val colors = Ember.colors
    val i18n = LocalI18n.current
    val screen = LocalConfiguration.current
    var query by rememberSaveable { mutableStateOf("") }
    var results by remember { mutableStateOf<GifResults>(GifResults.Loading) }
    LaunchedEffect(query) {
        if (query.isNotBlank()) delay(GIF_DEBOUNCE_MILLIS)
        results = GifResults.Loading
        results = search(query).fold({ GifResults.Ready(it) }, { GifResults.Failed(it.message ?: it.toString()) })
    }
    val label = t("Search GIPHY…")
    Column(
        modifier
            .width(min(416.dp, (screen.screenWidthDp - 32).dp))
            .height(min(448.dp, (screen.screenHeightDp * 0.6f).dp))
            .popoverFrame(colors.panelSolid, colors.border, 12.dp),
    ) {
        DxTextField(
            value = query,
            onValueChange = { query = it },
            placeholder = label,
            fontSize = 12f,
            modifier = Modifier
                .padding(8.dp)
                .semantics { contentDescription = label }
                .onPreviewKeyEvent { event ->
                    if (event.type == KeyEventType.KeyDown && event.key == Key.Escape) {
                        onClose()
                        true
                    } else {
                        false
                    }
                },
        )
        Box(Modifier.weight(1f).fillMaxWidth().verticalScroll(rememberScrollState()).padding(horizontal = 8.dp)) {
            when (val shown = results) {
                GifResults.Loading -> GifNote(t("Loading…"), colors.textDim)
                is GifResults.Failed -> GifNote(i18n.message(shown.why), colors.danger)
                is GifResults.Ready -> if (shown.gifs.isEmpty()) GifNote(t("No GIFs found."), colors.textDim) else GifColumns(shown.gifs, onPick)
            }
        }
        Row(
            Modifier
                .fillMaxWidth()
                .height(28.dp)
                .drawBehind { drawRect(colors.border, size = size.copy(height = 1.dp.toPx())) }
                .padding(horizontal = 8.dp),
            horizontalArrangement = Arrangement.End,
            verticalAlignment = Alignment.CenterVertically,
        ) {
            Text(t("Powered by GIPHY"), color = colors.textDim, fontSize = 10.sp)
        }
    }
}

@Composable
private fun GifNote(text: String, color: Color) {
    Text(text, color = color, fontSize = 12.sp, textAlign = TextAlign.Center, modifier = Modifier.fillMaxWidth().padding(vertical = 24.dp))
}

/** `.dxf-gif-grid`: two columns, each GIF at its own shape. */
@Composable
private fun GifColumns(gifs: List<Gif>, onPick: (Gif) -> Unit) {
    val split = remember(gifs) { splitColumns(gifs.map { if (it.width > 0) it.height.toFloat() / it.width else 1f }) }
    Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(4.dp)) {
        for (column in listOf(gifs.take(split), gifs.drop(split))) {
            Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(4.dp)) {
                for (gif in column) GifCell(gif, onPick)
            }
        }
    }
}

@Composable
private fun GifCell(gif: Gif, onPick: (Gif) -> Unit) {
    val colors = Ember.colors
    val source = remember(gif.preview) { PictureSource.of(gif.preview) }
    val ratio = if (gif.width > 0 && gif.height > 0) gif.width.toFloat() / gif.height else 1f
    Box(
        Modifier
            .fillMaxWidth()
            .aspectRatio(ratio)
            .clip(RoundedCornerShape(4.dp))
            .background(colors.panel2)
            .clickable(role = Role.Button, onClickLabel = gif.title) { onPick(gif) },
    ) {
        Picture(source, gif.title, Modifier.fillMaxSize(), contentScale = ContentScale.Crop)
    }
}

/** What the sticker panel asks of the page. */
class StickerActions(
    val onSend: (Sticker) -> Unit,
    val onDelete: (Sticker) -> Unit,
    val onPickImage: () -> Unit,
    val onName: (String) -> Unit,
    val onCreate: () -> Unit,
)

/** A new sticker being put together: its name, the picked picture, and why it was refused. */
data class StickerDraft(val name: String = "", val path: String? = null, val error: String? = null)

/** A picked sticker picture in the crop editor: its size and the guild's limit decide "Use as is". */
data class StickerCrop(val path: String, val bytes: Long, val limit: Long)

/**
 * `StickerPicker`: the guild's stickers to send, and for a manager, delete and add. A picked picture
 * goes through the crop editor, which the workspace mounts above everything.
 */
@Composable
fun StickerPicker(shelf: StickerShelf, draft: StickerDraft, actions: StickerActions, onClose: () -> Unit, modifier: Modifier = Modifier) {
    val colors = Ember.colors
    val i18n = LocalI18n.current
    val screen = LocalConfiguration.current
    Column(
        modifier
            .width((screen.screenWidthDp - 24).dp.let { min(it, 480.dp) })
            .heightIn(max = (screen.screenHeightDp * 0.7f).dp)
            .popoverFrame(colors.panelSolid, colors.border, 12.dp),
    ) {
        Row(
            Modifier
                .fillMaxWidth()
                .height(48.dp)
                .drawBehind { drawRect(colors.border, topLeft = Offset(0f, size.height - 1.dp.toPx()), size = size.copy(height = 1.dp.toPx())) }
                .padding(start = 12.dp),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            Text(t("Stickers").uppercase(), color = colors.textDim, fontSize = 11.sp, letterSpacing = 0.05.em, modifier = Modifier.weight(1f).semantics { heading() })
            SquareButton(DxIcons.Close, t("Close"), onClose)
        }
        Column(
            Modifier.weight(1f, fill = false).verticalScroll(rememberScrollState()).padding(12.dp),
            verticalArrangement = Arrangement.spacedBy(12.dp),
        ) {
            draft.error?.let { Text(i18n.message(it), color = colors.danger, fontSize = 12.sp) }
            if (shelf.stickers.isEmpty()) {
                Text(t("No stickers yet."), color = colors.textDim, fontSize = 12.sp, textAlign = TextAlign.Center, modifier = Modifier.fillMaxWidth().padding(vertical = 16.dp))
            }
            StickerGrid(shelf, actions)
            if (shelf.canManage) NewSticker(draft, actions)
        }
    }
}

/** `grid-template-columns: repeat(auto-fill, minmax(5.5rem, 1fr))`. */
@Composable
private fun StickerGrid(shelf: StickerShelf, actions: StickerActions) {
    val width = LocalConfiguration.current.screenWidthDp - 24 - 24
    val columns = ((width + 8) / (88 + 8)).coerceAtLeast(1)
    Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
        for (row in shelf.stickers.chunked(columns)) {
            Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                for (sticker in row) Box(Modifier.weight(1f)) { StickerCell(sticker, shelf.canManage, actions) }
                repeat(columns - row.size) { Box(Modifier.weight(1f)) }
            }
        }
    }
}

@Composable
private fun StickerCell(sticker: Sticker, canManage: Boolean, actions: StickerActions) {
    val colors = Ember.colors
    val source = remember(sticker.media) { PictureSource.of(sticker.media) }
    var shown by remember(source) { mutableStateOf(false) }
    val shape = RoundedCornerShape(8.dp)
    Box {
        Box(
            Modifier
                .fillMaxWidth()
                .aspectRatio(1f)
                .clip(shape)
                .background(colors.panel2)
                .border(1.dp, colors.border, shape)
                .clickable(role = Role.Button, onClickLabel = ":${sticker.shortcode}:") { actions.onSend(sticker) }
                .padding(6.dp),
            contentAlignment = Alignment.Center,
        ) {
            if (!shown) Text(sticker.shortcode, color = colors.textDim, fontSize = 12.sp, maxLines = 1, overflow = TextOverflow.Ellipsis)
            Picture(source, sticker.shortcode, Modifier.fillMaxSize(), contentScale = ContentScale.Fit) { shown = it is PictureState.Ready }
        }
        if (canManage) {
            val delete = t("Delete sticker")
            Box(
                Modifier
                    .align(Alignment.TopEnd)
                    .size(TouchTarget)
                    .clickable(role = Role.Button, onClickLabel = delete) { actions.onDelete(sticker) }
                    .semantics { contentDescription = delete },
                contentAlignment = Alignment.TopEnd,
            ) {
                Box(
                    Modifier
                        .padding(4.dp)
                        .size(20.dp)
                        .clip(RoundedCornerShape(4.dp))
                        .background(colors.panelSolid)
                        .border(1.dp, colors.border, RoundedCornerShape(4.dp)),
                    contentAlignment = Alignment.Center,
                ) {
                    Icon(DxIcons.Close, contentDescription = null, tint = colors.textDim, modifier = Modifier.size(12.dp))
                }
            }
        }
    }
}

@Composable
private fun NewSticker(draft: StickerDraft, actions: StickerActions) {
    val colors = Ember.colors
    Row(
        Modifier
            .fillMaxWidth()
            .drawBehind { drawRect(colors.border, size = size.copy(height = 1.dp.toPx())) }
            .padding(top = 12.dp),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(8.dp),
    ) {
        draft.path?.let { path ->
            Picture(PictureSource.Local(path), null, Modifier.size(32.dp).clip(RoundedCornerShape(4.dp)), contentScale = ContentScale.Fit)
        }
        DxTextField(
            value = draft.name,
            onValueChange = { actions.onName(it.take(MAX_STICKER_NAME)) },
            placeholder = t("New sticker name"),
            fontSize = 12f,
            modifier = Modifier.weight(1f),
        )
        Box(
            Modifier
                .heightIn(min = TouchTarget)
                .clip(RoundedCornerShape(8.dp))
                .border(1.dp, colors.border, RoundedCornerShape(8.dp))
                .clickable(role = Role.Button, onClick = actions.onPickImage)
                .padding(horizontal = 12.dp),
            contentAlignment = Alignment.Center,
        ) {
            Text(t("Image…"), color = colors.textMuted, fontSize = 12.sp)
        }
        PrimaryButton(
            t("Add"),
            enabled = draft.path != null && draft.name.isNotBlank(),
            onClick = actions.onCreate,
            modifier = Modifier.widthIn(max = 72.dp),
        )
    }
}

/** The new-sticker field's `maxlength`. */
private const val MAX_STICKER_NAME = 32

/** The attach button's menu, above it: Image, and File where the server takes files. */
@Composable
fun AttachMenu(files: Boolean, poll: Boolean, onImage: () -> Unit, onFile: () -> Unit, onPoll: () -> Unit, modifier: Modifier = Modifier, onDirectFile: (() -> Unit)? = null) {
    val colors = Ember.colors
    Column(modifier.width(144.dp).popoverFrame(colors.panelSolid, colors.border).padding(4.dp)) {
        AttachItem(DxIcons.Image, t("Image"), onImage)
        if (files) AttachItem(DxIcons.Paperclip, t("File"), onFile)
        if (onDirectFile != null) AttachItem(DxIcons.Paperclip, t("Transfer file live"), onDirectFile)
        if (poll) AttachItem(DxIcons.Poll, t("Poll"), onPoll)
    }
}

@Composable
private fun AttachItem(icon: ImageVector, label: String, onClick: () -> Unit) {
    val colors = Ember.colors
    Row(
        Modifier
            .fillMaxWidth()
            .heightIn(min = TouchTarget)
            .clip(RoundedCornerShape(4.dp))
            .clickable(role = Role.Button, onClick = onClick)
            .padding(horizontal = 8.dp),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(8.dp),
    ) {
        Icon(icon, contentDescription = null, tint = colors.textMuted, modifier = Modifier.size(16.dp))
        Text(label, color = colors.textMuted, fontSize = 12.sp)
    }
}

@Composable
private fun SquareButton(icon: ImageVector, label: String, onClick: () -> Unit) {
    Box(
        Modifier
            .size(TouchTarget)
            .clickable(role = Role.Button, onClickLabel = label, onClick = onClick)
            .semantics { contentDescription = label },
        contentAlignment = Alignment.Center,
    ) {
        Icon(icon, contentDescription = null, tint = Ember.colors.textMuted, modifier = Modifier.size(16.dp))
    }
}

/**
 * Above the field: what is being read or sent, the pending pictures and files in a row, each with its
 * Remove, View once in a DM, and why the last attempt failed.
 */
@Composable
fun PendingAttachment(state: AttachState, isDm: Boolean, onRemove: (String) -> Unit, onViewOnce: () -> Unit, onEnlarge: (AttachmentDraft) -> Unit) {
    val colors = Ember.colors
    val i18n = LocalI18n.current
    val sending = state.sending
    when {
        state.reading -> Busy(t("Reading the picture…"))
        sending != null && sending.total > 1 -> Busy(t("Sending {0} of {1}…", (sending.index + 1).toString(), sending.total.toString()))
        sending != null -> Busy(t("Sending…"))
    }
    if (state.drafts.isNotEmpty()) {
        Row(
            Modifier.padding(bottom = 8.dp).horizontalScroll(rememberScrollState()),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(8.dp),
        ) {
            for (draft in state.drafts) {
                key(draft.path) {
                    if (draft.image) PictureTile(draft, state.canRemove, onRemove, onEnlarge) else FileTile(draft, state.canRemove, onRemove)
                }
            }
            if (isDm && state.hasPicture) ViewOnceToggle(state.viewOnce, onViewOnce)
        }
    }
    state.error?.let { Text(i18n.message(it), color = colors.danger, fontSize = 10.sp, modifier = Modifier.padding(bottom = 8.dp)) }
}

@Composable
private fun PictureTile(draft: AttachmentDraft, removable: Boolean, onRemove: (String) -> Unit, onEnlarge: (AttachmentDraft) -> Unit) {
    val colors = Ember.colors
    val enlarge = t("Enlarge image preview")
    val shape = RoundedCornerShape(4.dp)
    Row(verticalAlignment = Alignment.CenterVertically) {
        Box(
            Modifier
                .size(64.dp)
                .clip(shape)
                .background(colors.panel2)
                .border(1.dp, colors.borderStrong, shape)
                .clickable(role = Role.Button, onClickLabel = enlarge) { onEnlarge(draft) }
                .semantics { contentDescription = enlarge },
        ) {
            Picture(PictureSource.Local(draft.path), t("pending attachment"), Modifier.fillMaxSize(), contentScale = ContentScale.Crop)
        }
        RemoveAction(removable) { onRemove(draft.path) }
    }
}

@Composable
private fun FileTile(draft: AttachmentDraft, removable: Boolean, onRemove: (String) -> Unit) {
    val colors = Ember.colors
    val shape = RoundedCornerShape(4.dp)
    Row(verticalAlignment = Alignment.CenterVertically) {
        Row(
            Modifier
                .height(40.dp)
                .widthIn(max = 240.dp)
                .clip(shape)
                .background(colors.panel2)
                .border(1.dp, colors.borderStrong, shape)
                .padding(horizontal = 12.dp),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(8.dp),
        ) {
            Icon(DxIcons.File, contentDescription = null, tint = colors.textDim, modifier = Modifier.size(16.dp))
            Text(
                draft.name.orEmpty(),
                color = colors.text,
                fontSize = 12.sp,
                maxLines = 1,
                overflow = TextOverflow.Ellipsis,
                modifier = Modifier.weight(1f, fill = false),
            )
            Text(t("{0} KB", kilobytes(draft.bytes).toString()), color = colors.textDim, fontSize = 12.sp)
        }
        RemoveAction(removable) { onRemove(draft.path) }
    }
}

/** The ✕ beside one attachment, a whole touch target. */
@Composable
private fun RemoveAction(enabled: Boolean, onClick: () -> Unit) {
    val colors = Ember.colors
    val label = t("Remove")
    Box(
        Modifier
            .size(TouchTarget)
            .clickable(enabled = enabled, role = Role.Button, onClickLabel = label, onClick = onClick)
            .semantics { contentDescription = label },
        contentAlignment = Alignment.Center,
    ) {
        Text("✕", color = if (enabled) colors.textDim else colors.textDim.copy(alpha = 0.5f), fontSize = 14.sp)
    }
}

@Composable
private fun Busy(text: String) {
    val colors = Ember.colors
    Row(
        Modifier.padding(bottom = 8.dp).semantics(mergeDescendants = true) {},
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(6.dp),
    ) {
        CircularProgressIndicator(Modifier.size(12.dp), color = colors.textDim, strokeWidth = 1.5.dp)
        Text(text, color = colors.textDim, fontSize = 11.sp)
    }
}

/** `.dxf-view-once-toggle`: they can open it one time, then it is deleted for both. */
@Composable
private fun ViewOnceToggle(on: Boolean, onToggle: () -> Unit) {
    val colors = Ember.colors
    val shape = RoundedCornerShape(999.dp)
    val hint = t("They can open it one time, then it is deleted for both of you")
    Box(Modifier.heightIn(min = TouchTarget), contentAlignment = Alignment.Center) {
        Text(
            t("View once").uppercase(),
            color = if (on) colors.accent else colors.textDim,
            fontSize = 10.sp,
            letterSpacing = 0.05.em,
            modifier = Modifier
                .clip(shape)
                .background(if (on) colors.accentSoft else Color.Transparent)
                .border(1.dp, if (on) colors.accent else colors.border, shape)
                .clickable(role = Role.Switch, onClickLabel = hint, onClick = onToggle)
                .semantics { selected = on }
                .padding(horizontal = 8.dp, vertical = 3.dp),
        )
    }
}
