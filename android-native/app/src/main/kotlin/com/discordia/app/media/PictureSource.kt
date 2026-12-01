package com.discordia.app.media

/** Where a picture comes from: only what the core hands over, never an address a message wrote. */
sealed interface PictureSource {
    /** A blob the core resolves (trap 3). */
    data class Media(val sentinel: String) : PictureSource

    /** A GIPHY rendition: the one fetch Kotlin makes itself. */
    data class Giphy(val url: String) : PictureSource

    /** A file this app holds: a pending attachment's private copy. */
    data class Local(val path: String) : PictureSource

    /** A decrypted DM picture, which only the core's memory holds. */
    data class DmImage(val messageId: String) : PictureSource

    /** Bytes held by whoever shows them: an opened view-once picture, whose message is already gone. */
    class Held(val bytes: ByteArray) : PictureSource

    companion object {
        /** Anything else draws nothing: a model field is either a sentinel or a GIPHY rendition. */
        fun of(raw: String?): PictureSource? {
            if (raw == null) return null
            MediaSentinel.parse(raw)?.let { return Media(it) }
            return GiphyUrl.check(raw)?.let(::Giphy)
        }
    }
}

object MediaSentinel {
    private const val PREFIX = "media:"
    private const val HASH_LENGTH = 64

    /** `media::STORED_EXTENSIONS`. */
    val EXTENSIONS = setOf("png", "jpg", "gif", "webp", "avif", "mp3", "ogg", "wav", "bin", "dxa")

    /**
     * [raw] when it names exactly what `media::sanitize` writes: 64 lowercase hex digits and a
     * stored extension. Any other spelling opens the same file on a case-insensitive volume (trap 3).
     */
    fun parse(raw: String): String? {
        if (!raw.startsWith(PREFIX)) return null
        val name = raw.substring(PREFIX.length)
        val dot = name.indexOf('.')
        if (dot != HASH_LENGTH) return null
        if (!name.substring(0, dot).all { it in '0'..'9' || it in 'a'..'f' }) return null
        return raw.takeIf { name.substring(dot + 1) in EXTENSIONS }
    }

    fun mimeType(sentinel: String): String? = when (sentinel.substringAfterLast('.')) {
        "png" -> "image/png"
        "jpg" -> "image/jpeg"
        "gif" -> "image/gif"
        "webp" -> "image/webp"
        "avif" -> "image/avif"
        else -> null
    }
}

object GiphyUrl {
    private val RENDITION = Regex("https://media\\.giphy\\.com/media/[A-Za-z0-9]{1,64}/(100|200)\\.webp")

    /** `giphy::preview_url` and `embed_url` exactly, which is all the core ever builds from an id. */
    fun check(raw: String): String? = raw.takeIf { RENDITION.matches(it) }
}
