package com.discordia.app.core

import android.graphics.Bitmap
import android.graphics.Canvas
import android.graphics.LinearGradient
import android.graphics.Paint
import android.graphics.Shader
import java.io.ByteArrayOutputStream
import java.security.MessageDigest
import java.util.Base64
import java.util.concurrent.ConcurrentHashMap
import kotlin.math.min
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.delay
import kotlinx.coroutines.withContext

/**
 * [FakeCore]'s blob store: pictures drawn on demand from their sentinel, so nothing is downloaded or
 * licensed. Called from Coil's threads, unlike the rest of the fake, so it shares nothing mutable unguarded.
 */
internal class FakeMedia {
    private val stored = ConcurrentHashMap<String, ByteArray>()
    private val shapes = ConcurrentHashMap<String, Pair<Int, Int>>()
    private val files = ConcurrentHashMap<String, Long>()

    /** A picture's stored size, which the preview is fitted from. */
    fun shape(sentinel: String, width: Int, height: Int) {
        shapes[sentinel] = width to height
    }

    /** A file attachment: its bytes are made up at the stated length, so a download's size check passes. */
    fun file(sentinel: String, bytes: Long) {
        files[sentinel] = bytes
    }

    /** What an upload stored: the bytes themselves, under the sentinel of their hash. */
    fun store(bytes: ByteArray, extension: String): String {
        val sentinel = "media:" + sha256(bytes) + "." + extension
        stored[sentinel] = bytes
        return sentinel
    }

    suspend fun preview(sentinel: String): ByteArray? = fetch(sentinel, preview = true)

    suspend fun original(sentinel: String): ByteArray? = fetch(sentinel, preview = false)

    suspend fun cached(sentinel: String): ByteArray? = withContext(Dispatchers.Default) { draw(sentinel, preview = true) }

    private suspend fun fetch(sentinel: String, preview: Boolean): ByteArray? = withContext(Dispatchers.Default) {
        delay(if (preview) PREVIEW_DELAY else ORIGINAL_DELAY)
        draw(sentinel, preview)
    }

    private fun draw(sentinel: String, preview: Boolean): ByteArray? {
        stored[sentinel]?.let { return it }
        files[sentinel]?.let { length -> return ByteArray(length.toInt()).also { PDF_HEAD.copyInto(it, endIndex = min(PDF_HEAD.size, it.size)) } }
        if (sentinel.startsWith(MISSING)) return null
        val extension = sentinel.substringAfterLast('.')
        if (extension == "gif") return ANIMATED
        val (width, height) = shapes[sentinel] ?: (SQUARE to SQUARE)
        val scale = if (preview) min(1f, min(PREVIEW_WIDTH.toFloat() / width, PREVIEW_HEIGHT.toFloat() / height)) else 1f
        return gradient(sentinel, (width * scale).toInt().coerceAtLeast(1), (height * scale).toInt().coerceAtLeast(1), extension == "jpg")
    }

    private fun gradient(seed: String, width: Int, height: Int, jpeg: Boolean): ByteArray {
        val hash = seed.hashCode()
        val from = 0xFF000000.toInt() or (hash and 0x00FFFFFF)
        val to = 0xFF000000.toInt() or ((hash * 31 + 0x5A17) and 0x00FFFFFF)
        val bitmap = Bitmap.createBitmap(width, height, Bitmap.Config.ARGB_8888)
        val canvas = Canvas(bitmap)
        val paint = Paint(Paint.ANTI_ALIAS_FLAG)
        paint.shader = LinearGradient(0f, 0f, width.toFloat(), height.toFloat(), from, to, Shader.TileMode.CLAMP)
        canvas.drawRect(0f, 0f, width.toFloat(), height.toFloat(), paint)
        paint.shader = null
        paint.color = 0x55FFFFFF
        canvas.drawCircle(width * 0.7f, height * 0.35f, min(width, height) * 0.22f, paint)
        val out = ByteArrayOutputStream()
        bitmap.compress(if (jpeg) Bitmap.CompressFormat.JPEG else Bitmap.CompressFormat.PNG, 90, out)
        bitmap.recycle()
        return out.toByteArray()
    }

    companion object {
        const val PREVIEW_DELAY = 250L
        const val ORIGINAL_DELAY = 900L
        const val SQUARE = 256
        const val PREVIEW_WIDTH = 640
        const val PREVIEW_HEIGHT = 480

        /** A sentinel this fake never resolves, to show a picture's failure and retry. */
        val MISSING = "media:" + "0f".repeat(4)

        private val PDF_HEAD = "%PDF-1.4\n".encodeToByteArray()

        /** Four 32×32 frames of a pulsing ring, written by a few lines of LZW for this fake. */
        private val ANIMATED: ByteArray = Base64.getDecoder().decode(
            "R0lGODlhIAAgAIEAABoSBvWmI//Ya+BdKiH/C05FVFNDQVBFMi4wAwEAAAAh+QQEDAAAACwAAAAAIAAgAAACj5yBqWmzjw5c" +
            "bVJnmcxg58p13gRypXWiI5SS61MF8gy/1zDndGQrjQ4MiDAfg06AFOh6GtwsCVXuio5nFDp1Va1XZE6F4Xa9Mm1CPM42Feiu" +
            "mrdoX9+r3Jhc9hHjsrtUqLfHJvcHyCPIJ6YTGBK0uGbi5MgYGfYISRUyFNLCwnSo2XkT+rnJWSo6WkmK+FAAACH5BAQMAAAA" +
            "LAAAAAAgACAAAAKShI82m63s0BoxzXoufnTPAIagBWGLiIbcBgzpG5aViwr2nbJ0ePe4aBL5hr+R4wQiKgWqBjK5HAIlz6iy" +
            "yRFapVgGb0tsQr5gn6pELhc1gLSaCZK51bHEvIw9aN9TO5Rv1LAH1if4RxjoMBhVSFKzhDLj9diTE8EGAyPZgZCZ5yTjZ2nC" +
            "SVoqydISennK2nq0UAAAIfkEBAwAAAAsAAAAACAAIAAAAo2Eb6PIqNPai3LRMy+2OmvgXaHIkdAHltS4qhF7BPJ8dq4x5/N3" +
            "A/ofIFF0gqJA96oxcsbmcefozZxOaEI6pRpzV+VSpq3KUt5vINyk9WJgdFGNyrppqAETzeUp5FqryceX5pdUQ7SV94cAhGRT" +
            "Brio58iGaINCZrkWJcmQubGpWdfZFfrpSYopClOhVAAAIfkEBAwAAAAsAAAAACAAIAAAAnmEMXnLqM3SgE3SZe/Jmvf3TZrh" +
            "XWA4kuJYUqf5unE10yt842kL8dETCAZ6NYxCiBxuiktRUtjcAYUCAdKRI66oVWvQZ7xxq0KmKockl6VZwPPLpryVKA2yTUth" +
            "9eYzH/8DGBZHWMfSBzZ4KBi1+Me4V6gjKQMZ2VAAADs=",
        )

        fun sha256(bytes: ByteArray): String =
            MessageDigest.getInstance("SHA-256").digest(bytes).joinToString("") { "%02x".format(it) }

        fun sentinel(seed: String, extension: String): String = "media:" + sha256(seed.encodeToByteArray()) + "." + extension

        /** Some people have a picture and some keep their initial, as on a real server. */
        fun avatarOf(pubkey: String): String? = sentinel("avatar:$pubkey", "png").takeIf { pubkey.last().digitToIntOrNull(16)?.let { it % 3 != 0 } == true }

        fun bannerOf(pubkey: String): String? = sentinel("banner:$pubkey", "jpg").takeIf { pubkey.startsWith("5") }
    }
}
