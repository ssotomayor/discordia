package com.gromi.app.ui.components

import androidx.compose.foundation.Image
import androidx.compose.foundation.border
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.TextUnit
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import coil.compose.AsyncImage
import coil.compose.AsyncImagePainter
import coil.decode.BitmapFactoryDecoder
import coil.request.ImageRequest
import coil.size.Size
import com.gromi.app.media.DmImageRequest
import com.gromi.app.media.EmbeddedRequest
import com.gromi.app.media.HeldRequest
import com.gromi.app.media.LocalPictures
import com.gromi.app.media.MediaRequest
import com.gromi.app.media.MediaVariant
import com.gromi.app.media.PictureSource
import com.gromi.app.theme.Gromi
import java.io.File

/** Where a picture's load stands; [Ready] carries its own size, which is unknown for some painters. */
sealed interface PictureState {
    data object Loading : PictureState
    data class Ready(val width: Float, val height: Float) : PictureState
    data object Failed : PictureState
}

/**
 * Decoded no larger than [modifier] draws it, unless [fullSize] (the viewer zooms 8×). [still] holds
 * an animated one on its first frame, as `data-gif-hover` does on a screen that never hovers.
 */
@Composable
fun Picture(
    source: PictureSource?,
    contentDescription: String?,
    modifier: Modifier = Modifier,
    variant: MediaVariant = MediaVariant.Preview,
    contentScale: ContentScale = ContentScale.Fit,
    still: Boolean = false,
    fullSize: Boolean = false,
    attempt: Int = 0,
    onState: (PictureState) -> Unit = {},
) {
    val loader = LocalPictures.current ?: return
    if (source == null) return
    val context = LocalContext.current
    val request = remember(source, variant, still, fullSize, attempt) {
        val data: Any = when (source) {
            is PictureSource.Media -> MediaRequest(source.sentinel, variant, still, attempt)
            is PictureSource.Giphy -> source.url
            is PictureSource.Local -> File(source.path)
            is PictureSource.DmImage -> DmImageRequest(source.messageId, variant == MediaVariant.Original, attempt)
            is PictureSource.Held -> HeldRequest(source.bytes)
            is PictureSource.Embedded -> EmbeddedRequest(source.url, source.key, still, attempt)
        }
        ImageRequest.Builder(context)
            .data(data)
            .apply {
                if (still) decoderFactory(BitmapFactoryDecoder.Factory())
                if (fullSize) size(Size.ORIGINAL)
            }
            .build()
    }
    val latest by rememberUpdatedState(onState)
    AsyncImage(
        model = request,
        contentDescription = contentDescription,
        imageLoader = loader,
        modifier = modifier,
        onState = { latest(it.toPicture()) },
        contentScale = contentScale,
    )
}

private fun AsyncImagePainter.State.toPicture(): PictureState = when (this) {
    is AsyncImagePainter.State.Success -> painter.intrinsicSize.let { PictureState.Ready(it.width, it.height) }
    is AsyncImagePainter.State.Error -> PictureState.Failed
    else -> PictureState.Loading
}

/**
 * `profiles::Avatar`: the picture the core resolved, else (and until it draws) the gnome whose hat
 * [key] colours; [name] stands in for a key the model does not carry.
 */
@Composable
fun Avatar(
    picture: String?,
    name: String,
    size: Dp,
    modifier: Modifier = Modifier,
    key: String? = null,
    description: String? = null,
    corner: Dp = 6.dp,
) {
    val colors = Gromi.colors
    val shape = RoundedCornerShape(corner)
    val source = remember(picture, key) { PictureSource.avatar(picture, key) }
    var shown by remember(source) { mutableStateOf(false) }
    Box(
        modifier = modifier
            .size(size)
            .clip(shape)
            .border(1.dp, colors.border, shape),
        contentAlignment = Alignment.Center,
    ) {
        if (!shown) Image(GnomeAvatar.of(key ?: name), if (source == null) description else null, Modifier.fillMaxSize())
        val variant = if (picture?.startsWith("cached-avatar:") == true) MediaVariant.Cached else MediaVariant.Preview
        Picture(source, description, Modifier.fillMaxSize(), variant, ContentScale.Crop) { shown = it is PictureState.Ready }
    }
}

fun initialOf(name: String): String = name.firstOrNull()?.let { if (it in 'a'..'z') it - 32 else it }?.toString() ?: "?"

/** `EmojiText { compact }` for one emoji: the guild picture the core found for a `:code:`, else the glyph. */
@Composable
fun EmojiMark(emoji: String, media: String?, size: Dp, modifier: Modifier = Modifier, lineHeight: TextUnit = TextUnit.Unspecified) {
    val source = remember(media) { PictureSource.of(media) }
    if (source != null) {
        Picture(source, null, modifier.size(size * COMPACT_EMOJI_EM))
    } else {
        Text(emoji, modifier, fontSize = size.value.sp, lineHeight = lineHeight)
    }
}

private const val COMPACT_EMOJI_EM = 1.25f
