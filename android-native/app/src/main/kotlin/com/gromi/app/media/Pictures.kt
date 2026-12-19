package com.gromi.app.media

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
import com.gromi.app.core.Core
import okio.Buffer

/** Which of a blob's copies to ask the core for. */
enum class MediaVariant { Preview, Original, Cached }

/** What Coil is handed for a sentinel; [attempt] only makes a retry a new request. */
internal data class MediaRequest(val sentinel: String, val variant: MediaVariant, val still: Boolean, val attempt: Int)

internal data class DmImageRequest(val messageId: String, val original: Boolean, val attempt: Int)

/** A `data:` picture, keyed by its digest. */
internal class EmbeddedRequest(val url: String, val key: String, val still: Boolean, val attempt: Int) {
    override fun equals(other: Any?): Boolean =
        other is EmbeddedRequest && other.key == key && other.still == still && other.attempt == attempt

    override fun hashCode(): Int = (key.hashCode() * 31 + still.hashCode()) * 31 + attempt
}

/** No keyer: without a key Coil keeps it out of the memory cache, so the holder's copy is the only one. */
internal class HeldRequest(val bytes: ByteArray)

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
            add(DmImageKeyer())
            add(DmImageFetcher.Factory(core))
            add(HeldFetcher.Factory())
            add(EmbeddedKeyer())
            add(EmbeddedFetcher.Factory(core))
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
    override fun key(data: MediaRequest, options: Options): String? {
        // A peer key can point to a different image after the next server session.
        if (data.sentinel.startsWith("cached-avatar:")) return null
        return "${data.sentinel}#${data.variant}#${data.still}"
    }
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

private class DmImageKeyer : Keyer<DmImageRequest> {
    override fun key(data: DmImageRequest, options: Options): String = "dm:${data.messageId}#${data.original}"
}

private class DmImageFetcher(private val request: DmImageRequest, private val options: Options, private val core: Core) : Fetcher {
    override suspend fun fetch(): FetchResult {
        val bytes = core.dmImage(request.messageId, request.original)
        if (bytes == null || bytes.isEmpty()) throw MediaUnavailable(request.messageId)
        return SourceResult(
            source = ImageSource(Buffer().write(bytes), options.context),
            mimeType = null,
            dataSource = DataSource.MEMORY,
        )
    }

    class Factory(private val core: Core) : Fetcher.Factory<DmImageRequest> {
        override fun create(data: DmImageRequest, options: Options, imageLoader: ImageLoader): Fetcher = DmImageFetcher(data, options, core)
    }
}

private class HeldFetcher(private val request: HeldRequest, private val options: Options) : Fetcher {
    override suspend fun fetch(): FetchResult = SourceResult(
        source = ImageSource(Buffer().write(request.bytes), options.context),
        mimeType = null,
        dataSource = DataSource.MEMORY,
    )

    class Factory : Fetcher.Factory<HeldRequest> {
        override fun create(data: HeldRequest, options: Options, imageLoader: ImageLoader): Fetcher = HeldFetcher(data, options)
    }
}

private class EmbeddedKeyer : Keyer<EmbeddedRequest> {
    override fun key(data: EmbeddedRequest, options: Options): String = "${data.key}#${data.still}"
}

private class EmbeddedFetcher(private val request: EmbeddedRequest, private val options: Options, private val core: Core) : Fetcher {
    override suspend fun fetch(): FetchResult {
        val bytes = core.media(request.url)
        if (bytes == null || bytes.isEmpty()) throw MediaUnavailable(request.key)
        return SourceResult(
            source = ImageSource(Buffer().write(bytes), options.context),
            mimeType = DataPicture.mimeType(request.url),
            dataSource = DataSource.MEMORY,
        )
    }

    class Factory(private val core: Core) : Fetcher.Factory<EmbeddedRequest> {
        override fun create(data: EmbeddedRequest, options: Options, imageLoader: ImageLoader): Fetcher = EmbeddedFetcher(data, options, core)
    }
}
