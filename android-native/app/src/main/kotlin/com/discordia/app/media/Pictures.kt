package com.discordia.app.media

import android.content.Context
import android.os.Build
import androidx.compose.runtime.staticCompositionLocalOf
import coil.ImageLoader
import coil.decode.DataSource
import coil.decode.GifDecoder
import coil.decode.ImageDecoderDecoder
import coil.decode.ImageSource
import coil.fetch.FetchResult
import coil.fetch.Fetcher
import coil.fetch.SourceResult
import coil.key.Keyer
import coil.memory.MemoryCache
import coil.request.Options
import com.discordia.app.core.Core
import okio.Buffer

/** Which of a blob's copies to ask the core for. */
enum class MediaVariant { Preview, Original, Cached }

/** What Coil is handed for a sentinel; [attempt] only makes a retry a new request. */
internal data class MediaRequest(val sentinel: String, val variant: MediaVariant, val still: Boolean, val attempt: Int)

class MediaUnavailable(sentinel: String) : Exception("media unavailable: $sentinel")

/**
 * The one image loader. Sentinels come from [Core] (whose cache is the only disk cache), GIPHY
 * renditions through Coil's own network stack; decoded pictures stay in a bounded memory cache.
 */
class Pictures(context: Context, core: Core) {
    val loader: ImageLoader = ImageLoader.Builder(context)
        .components {
            add(MediaKeyer())
            add(MediaFetcher.Factory(core))
            if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.P) add(ImageDecoderDecoder.Factory()) else add(GifDecoder.Factory())
        }
        .memoryCache { MemoryCache.Builder(context).maxSizePercent(MEMORY_SHARE).build() }
        .diskCache(null)
        .build()

    private companion object {
        /** `media_cache.rs` holds 64 MiB of encoded data on Android; decoded bitmaps take a share of the heap instead. */
        const val MEMORY_SHARE = 0.2
    }
}

val LocalPictures = staticCompositionLocalOf<ImageLoader?> { null }

private class MediaKeyer : Keyer<MediaRequest> {
    override fun key(data: MediaRequest, options: Options): String = "${data.sentinel}#${data.variant}#${data.still}"
}

private class MediaFetcher(private val request: MediaRequest, private val options: Options, private val core: Core) : Fetcher {
    override suspend fun fetch(): FetchResult {
        val bytes = when (request.variant) {
            MediaVariant.Preview -> core.media(request.sentinel)
            MediaVariant.Original -> core.originalMedia(request.sentinel)
            MediaVariant.Cached -> core.cachedMedia(request.sentinel)
        }
        if (bytes == null || bytes.isEmpty()) throw MediaUnavailable(request.sentinel)
        return SourceResult(
            source = ImageSource(Buffer().write(bytes), options.context),
            mimeType = MediaSentinel.mimeType(request.sentinel),
            dataSource = DataSource.DISK,
        )
    }

    class Factory(private val core: Core) : Fetcher.Factory<MediaRequest> {
        override fun create(data: MediaRequest, options: Options, imageLoader: ImageLoader): Fetcher = MediaFetcher(data, options, core)
    }
}
