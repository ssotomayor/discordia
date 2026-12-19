package com.gromi.app.media

import java.security.MessageDigest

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

    /**
     * A picture the core made or holds as a `data:` URL (a crop, an event cover, my own avatar),
     * which `Core.media` resolves to its own bytes. [key] stands for it in caches.
     */
    class Embedded(val url: String, val key: String) : PictureSource {
        override fun equals(other: Any?): Boolean = other is Embedded && other.key == key
        override fun hashCode(): Int = key.hashCode()
    }

    companion object {
        fun avatar(raw: String?, owner: String?): PictureSource? {
            if (owner != null && raw != null && raw == "cached-avatar:$owner") return Media(raw)
            return of(raw)
        }

        /** Anything else draws nothing: a model field is a sentinel, a GIPHY rendition or an embedded picture. */
        fun of(raw: String?): PictureSource? {
            if (raw == null) return null
            MediaSentinel.parse(raw)?.let { return Media(it) }
            GiphyUrl.check(raw)?.let { return Giphy(it) }
            return DataPicture.check(raw)?.let { Embedded(it, DataPicture.key(it)) }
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

object DataPicture {
    /** What the core encodes or reads back as a picture: `image_edit::data_url`, `read_file_with_limit`. */
    val MIME_TYPES = setOf("image/png", "image/jpeg", "image/gif", "image/webp", "image/avif")

    private const val BASE64 = ";base64,"

    /** [raw] when it is a base64 `data:` URL of a picture type, else null: no other scheme or media type. */
    fun check(raw: String): String? {
        if (!raw.startsWith("data:")) return null
        val comma = raw.indexOf(BASE64)
        if (comma < 0 || raw.substring("data:".length, comma) !in MIME_TYPES) return null
        val start = comma + BASE64.length
        if (start == raw.length || (raw.length - start) % 4 != 0) return null
        for (i in start until raw.length) {
            val c = raw[i]
            val ok = c in 'A'..'Z' || c in 'a'..'z' || c in '0'..'9' || c == '+' || c == '/' || (c == '=' && i >= raw.length - 2)
            if (!ok) return null
        }
        return raw
    }

    fun mimeType(url: String): String? = url.substringAfter("data:").substringBefore(";").takeIf { it in MIME_TYPES }

    /** A multi-megabyte URL is never a cache key itself. */
    fun key(url: String): String {
        val digest = MessageDigest.getInstance("SHA-256").digest(url.toByteArray(Charsets.UTF_8))
        return "data:" + digest.joinToString("") { "%02x".format(it) }
    }
}
