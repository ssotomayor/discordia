package com.discordia.app.ui.chat

import androidx.compose.animation.core.Animatable
import androidx.compose.animation.core.tween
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
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.Icon
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.compositionLocalOf
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableLongStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.layout.ScaleFactor
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.em
import androidx.compose.ui.unit.sp
import com.discordia.app.i18n.LocalI18n
import com.discordia.app.i18n.t
import com.discordia.app.media.PictureSource
import com.discordia.app.model.FileRef
import com.discordia.app.model.ImageRef
import com.discordia.app.theme.Ember
import com.discordia.app.ui.components.DxIcons
import com.discordia.app.ui.components.Picture
import com.discordia.app.ui.components.PictureState
import java.time.ZoneId
import kotlinx.coroutines.delay

/** This conversation's emoji pictures by shortcode, for anything drawing a `:code:` inside the chat. */
val LocalEmojiPictures = compositionLocalOf<Map<String, String>> { emptyMap() }

/** A custom emoji's picture at the size its holder gives it; the box shows until it draws. */
@Composable
fun CustomEmojiImage(code: String, modifier: Modifier = Modifier) {
    val sentinel = LocalEmojiPictures.current[code]
    val source = remember(sentinel) { PictureSource.of(sentinel) }
    var shown by remember(source) { mutableStateOf(false) }
    Box(
        modifier
            .fillMaxSize()
            .clip(RoundedCornerShape(3.dp))
            .background(if (shown) Color.Transparent else Ember.colors.panel2),
    ) {
        Picture(source, ":$code:", Modifier.fillMaxSize(), contentScale = ContentScale.Fit) { shown = it is PictureState.Ready }
    }
}

/** `.dxf-late`: a waiting note that fades in only after two seconds, so a quick load never flashes it. */
@Composable
fun LateText(text: String, color: Color, fontSize: Float) {
    val alpha = remember { Animatable(0f) }
    LaunchedEffect(Unit) {
        delay(LATE_MILLIS)
        alpha.animateTo(1f, tween(200))
    }
    Text(text, color = color, fontSize = fontSize.sp, modifier = Modifier.graphicsLayer { this.alpha = alpha.value })
}

private const val LATE_MILLIS = 2_000L

/**
 * `ChatImage` and `ImageAttachment`: the frame is held from before the picture loads, so nothing
 * below moves when it does. A picture still uploading is not opened; a sticker has no frame.
 */
@Composable
fun ChatImage(image: ImageRef, onOpen: (ImageRef) -> Unit) {
    val colors = Ember.colors
    val source = remember(image.media) { PictureSource.of(image.media) }
    var state by remember(image.media) { mutableStateOf(if (source == null) PictureState.Failed else PictureState.Loading) }
    var attempt by remember(image.media) { mutableIntStateOf(0) }
    val frame = imageFrame(image.width, image.height)
    val shape = RoundedCornerShape(8.dp)
    val ready = state as? PictureState.Ready
    val sized = when {
        frame != null -> Modifier.widthIn(max = frame.first.dp).fillMaxWidth().aspectRatio(frame.second)
        // Without a stored size the width follows the picture; the height is what holds.
        ready != null && ready.width > 0f && ready.height > 0f ->
            Modifier.widthIn(max = 480.dp).height(240.dp).aspectRatio(ready.width / ready.height, matchHeightConstraintsFirst = true)
        else -> Modifier.widthIn(max = 280.dp).fillMaxWidth().height(240.dp)
    }
    val openable = !image.uploadPending && ready != null
    val label = t("Click to view full size")
    Box(
        Modifier
            .padding(top = 4.dp)
            .then(sized)
            .then(if (image.sticker) Modifier else Modifier.clip(shape).background(colors.panel2).border(1.dp, colors.borderStrong, shape))
            .then(if (openable) Modifier.clickable(role = Role.Image, onClickLabel = label) { onOpen(image) } else Modifier),
        contentAlignment = Alignment.Center,
    ) {
        // `scale-down`: previews are bounded (640×480), so one with no stored size is decoded whole to learn its own.
        val density = LocalDensity.current.density
        Picture(
            source,
            t("attachment"),
            Modifier.fillMaxSize(),
            contentScale = remember(density) { ScaleDownDp(density) },
            fullSize = frame == null,
            attempt = attempt,
        ) { state = it }
        when {
            state == PictureState.Failed && !image.sticker -> Column(horizontalAlignment = Alignment.CenterHorizontally) {
                Text(t("Could not load image."), color = colors.textDim, fontSize = 10.sp)
                Box(
                    Modifier
                        .sizeIn(minWidth = 48.dp, minHeight = 48.dp)
                        .clickable(role = Role.Button) {
                            state = PictureState.Loading
                            attempt++
                        },
                    contentAlignment = Alignment.Center,
                ) {
                    Text(t("Retry"), color = colors.accent, fontSize = 11.sp)
                }
            }
            state == PictureState.Loading && !image.sticker -> LateText(t("Loading image…"), colors.textDim, 10f)
            else -> Unit
        }
    }
    image.name?.let {
        Text(it, color = colors.textDim, fontSize = 10.sp, modifier = Modifier.padding(top = 4.dp).widthIn(max = 320.dp))
    }
}

/** `GifEmbed`: a message that is one GIPHY link, drawn as the GIF; the link stays if it will not load. */
@Composable
fun GifEmbed(url: String, fallback: @Composable () -> Unit) {
    val source = remember(url) { PictureSource.of(url) }
    var state by remember(url) { mutableStateOf<PictureState>(PictureState.Loading) }
    if (source == null || state == PictureState.Failed) {
        fallback()
        return
    }
    val ready = state as? PictureState.Ready
    val sized = if (ready != null && ready.width > 0f && ready.height > 0f) {
        Modifier.height(GIF_HEIGHT).aspectRatio(ready.width / ready.height, matchHeightConstraintsFirst = true)
    } else {
        Modifier.height(GIF_HEIGHT).fillMaxWidth()
    }
    Picture(
        source,
        "GIF",
        Modifier.padding(top = 4.dp).then(sized).clip(RoundedCornerShape(6.dp)),
        contentScale = ContentScale.Fit,
    ) { state = it }
}

/** `.dxf-platform-mobile .dxf-gif-embed`. */
private val GIF_HEIGHT = 160.dp

/** A file card's download, as the card shows it. */
data class Download(val busy: Boolean, val error: String?)

/** `FileAttachment`: name, size, expiry, and Download, which saves through Android's document picker. */
@Composable
fun FileCard(file: FileRef, zone: ZoneId, download: Download?, onDownload: (FileRef) -> Unit) {
    val colors = Ember.colors
    val i18n = LocalI18n.current
    val shape = RoundedCornerShape(12.dp)
    var now by remember { mutableLongStateOf(System.currentTimeMillis()) }
    LaunchedEffect(file.expiresAtMillis) {
        while (file.expiresAtMillis != null) {
            delay(30_000)
            now = System.currentTimeMillis()
        }
    }
    val expired = file.expiresAtMillis?.let { it <= now } == true
    val busy = download?.busy == true
    val cardLabel = t("File attachment: {0}", file.name)
    Column(
        Modifier
            .padding(top = 8.dp)
            .widthIn(max = 448.dp)
            .fillMaxWidth()
            .clip(shape)
            .background(colors.panel2)
            .border(1.dp, colors.border, shape)
            .padding(12.dp)
            .semantics { contentDescription = cardLabel },
    ) {
        Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(12.dp)) {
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
                )
                Row(Modifier.padding(top = 4.dp), horizontalArrangement = Arrangement.spacedBy(10.dp)) {
                    Text(fileSize(file.bytes), color = colors.textDim, fontSize = 11.sp)
                    when {
                        expired -> Text(t("File expired"), color = colors.danger, fontSize = 11.sp)
                        file.expiresAtMillis != null -> Text(t("Expires {0}", fileExpiry(file.expiresAtMillis, zone)), color = colors.textDim, fontSize = 11.sp)
                    }
                }
            }
            DownloadButton(file, expired, busy, onDownload)
        }
        download?.error?.let {
            Text(i18n.message(it), color = colors.danger, fontSize = 11.sp, modifier = Modifier.padding(top = 12.dp))
        }
    }
}

@Composable
private fun DownloadButton(file: FileRef, expired: Boolean, busy: Boolean, onDownload: (FileRef) -> Unit) {
    val colors = Ember.colors
    val shape = RoundedCornerShape(8.dp)
    val enabled = !busy && !expired
    val label = t("Download {0}", file.name)
    val hint = if (expired) t("This file has expired") else t("Save a copy to your computer")
    Row(
        Modifier
            .heightIn(min = 48.dp)
            .clip(shape)
            .background(colors.panel)
            .border(1.dp, colors.borderStrong, shape)
            .clickable(enabled = enabled, role = Role.Button, onClickLabel = hint) { onDownload(file) }
            .semantics { contentDescription = label }
            .graphicsLayer { alpha = if (enabled) 1f else 0.55f }
            .padding(horizontal = 10.dp),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(6.dp),
    ) {
        Icon(DxIcons.Download, contentDescription = null, tint = colors.textMuted, modifier = Modifier.size(16.dp))
        Text(if (busy) t("Downloading…") else t("Download"), color = colors.textMuted, fontSize = 11.sp, fontWeight = FontWeight.SemiBold)
    }
}

/**
 * CSS `scale-down` with the desktop's pixel: an image pixel is drawn as a dp, as the desktop draws it as a
 * CSS pixel, and shrunk only to fit. `Inside` drew it as a device pixel, a third of its box on a 3× screen.
 */
private class ScaleDownDp(private val density: Float) : ContentScale {
    override fun computeScaleFactor(srcSize: Size, dstSize: Size): ScaleFactor {
        val scale = scaleDown(srcSize.width, srcSize.height, dstSize.width, dstSize.height, density)
        return ScaleFactor(scale, scale)
    }
}
