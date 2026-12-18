package com.gromi.app.platform

import android.app.Activity
import android.content.Context
import android.content.Intent
import android.graphics.Bitmap
import android.graphics.BitmapFactory
import android.graphics.ImageDecoder
import android.media.ExifInterface
import android.os.Build
import android.provider.OpenableColumns
import android.webkit.MimeTypeMap
import com.gromi.app.core.DocumentPicks
import com.gromi.app.core.PlatformError
import com.gromi.app.core.PlatformException
import java.io.File
import java.io.InputStream
import java.io.OutputStream
import java.util.UUID
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.ensureActive
import kotlinx.coroutines.sync.Mutex
import kotlinx.coroutines.withContext

object DocumentRules {
    // The core reads a picked file whole; a bound here keeps a huge pick from filling the cache.
    const val MAX_BYTES = 32 * 1024 * 1024
    const val FALLBACK_NAME = "attachment"

    fun safeName(displayName: String?): String {
        val name = (displayName ?: FALLBACK_NAME).substringAfterLast('/').substringAfterLast('\\')
            .filter { it >= ' ' && it != '\u007f' }
        if (name.isBlank() || name == "." || name == "..") return FALLBACK_NAME
        if (name.length <= 200 && name.toByteArray().size <= 255) return name
        val suffix = name.lastIndexOf('.').takeIf { it > 0 && name.length - it <= 16 }
            ?.let { name.substring(it) }.orEmpty()
        var stem = name.removeSuffix(suffix).take(200 - suffix.length)
        while (stem.lastOrNull()?.isHighSurrogate() == true || (stem + suffix).toByteArray().size > 255) {
            stem = stem.dropLast(1)
        }
        return stem + suffix
    }

    // Keep the core's pixel bound. A sampled decode avoids allocating a full camera frame.
    fun photoSample(width: Int, height: Int): Int {
        if (width !in 1..16384 || height !in 1..16384) return 1
        if (width <= 8192 && height <= 8192 && width.toLong() * height <= 16_000_000) return 1
        var sample = 2
        while (width.toLong() * height > 6_000_000L * sample * sample) sample *= 2
        return sample
    }

    fun saveTitle(name: String): String = name.substringAfterLast('/').substringAfterLast('\\')

    fun copyBounded(input: InputStream, output: OutputStream, limit: Int = MAX_BYTES) {
        val buffer = ByteArray(8192)
        var total = 0L
        while (true) {
            val count = input.read(buffer)
            if (count < 0) break
            total += count
            require(total <= limit) { "Selected file exceeds 32 MiB" }
            output.write(buffer, 0, count)
        }
    }
}

class Documents(private val context: Context, private val bridge: ActivityBridge) {
    private val lock = Mutex()

    suspend fun withDirectDocument(send: suspend (UInt, String) -> Unit): Boolean {
        val uri = exclusive {
            val intent = Intent(Intent.ACTION_OPEN_DOCUMENT).addCategory(Intent.CATEGORY_OPENABLE).setType("*/*")
            val answer = bridge.startForResult(intent)
            answer.data?.data.takeIf { answer.resultCode == Activity.RESULT_OK }
        } ?: return false
        withContext(Dispatchers.IO) {
            require(uri.scheme == "content") { "Unsupported document provider" }
            val resolver = context.contentResolver
            val name = resolver.query(uri, arrayOf(OpenableColumns.DISPLAY_NAME), null, null, null)?.use {
                if (it.moveToFirst()) it.getString(0) else null
            }
            val safe = DocumentRules.safeName(name)
                .map { if (it in ":*?\"<>|") '_' else it }.joinToString("")
                .take(80).trimEnd(' ', '.').ifBlank { DocumentRules.FALLBACK_NAME }
            resolver.openFileDescriptor(uri, "r")?.use { send(it.fd.toUInt(), safe) }
                ?: error("Selected file unavailable")
        }
        return true
    }

    suspend fun saveDirectDocument(name: String, path: String): Boolean = exclusive {
        val intent = Intent(Intent.ACTION_CREATE_DOCUMENT).addCategory(Intent.CATEGORY_OPENABLE)
            .setType("application/octet-stream")
            .putExtra(Intent.EXTRA_TITLE, DocumentRules.saveTitle(name))
        val answer = bridge.startForResult(intent)
        val uri = answer.data?.data
        if (answer.resultCode != Activity.RESULT_OK || uri == null) return@exclusive false
        withContext(Dispatchers.IO) {
            require(uri.scheme == "content") { "Unsupported document provider" }
            val resolver = context.contentResolver
            try {
                resolver.openOutputStream(uri, "wt")?.use { output ->
                    File(path).inputStream().use { input ->
                        val buffer = ByteArray(1024 * 1024)
                        while (true) {
                            coroutineContext.ensureActive()
                            val count = input.read(buffer)
                            if (count < 0) break
                            output.write(buffer, 0, count)
                        }
                    }
                } ?: error("Destination unavailable")
                File(path).delete()
            } catch (error: Throwable) {
                runCatching { android.provider.DocumentsContract.deleteDocument(resolver, uri) }
                throw failure(error)
            }
        }
        true
    }

    suspend fun pick(extensions: List<String>): String? = exclusive {
        val answer = bridge.startForResult(openIntent(extensions, many = false))
        val uri = answer.data?.data
        if (answer.resultCode != Activity.RESULT_OK || uri == null) return@exclusive null
        copy(uri)
    }

    /** Copies the first [max] picked, in the order the picker gives them. */
    suspend fun pickMany(extensions: List<String>, max: Int): DocumentPicks = exclusive {
        val answer = bridge.startForResult(openIntent(extensions, many = true))
        val data = answer.data
        if (answer.resultCode != Activity.RESULT_OK || data == null) return@exclusive DocumentPicks(emptyList(), leftOut = false)
        val clip = data.clipData
        val uris = (0 until (clip?.itemCount ?: 0)).mapNotNull { clip?.getItemAt(it)?.uri }
            .ifEmpty { listOfNotNull(data.data) }
        val copies = mutableListOf<String>()
        val selected = uris.take(max.coerceAtLeast(0))
        var refusal: String? = null
        try {
            for (uri in selected) {
                try {
                    copies += copy(uri, photo = extensions.isNotEmpty())
                } catch (error: PlatformException) {
                    if (refusal == null) refusal = error.message ?: "Document operation failed"
                }
            }
        } catch (error: Throwable) {
            copies.forEach { File(it).parentFile?.deleteRecursively() }
            throw error
        }
        DocumentPicks(copies, leftOut = uris.size > selected.size, refusal = refusal)
    }

    private fun openIntent(extensions: List<String>, many: Boolean): Intent {
        val intent = Intent(Intent.ACTION_OPEN_DOCUMENT).addCategory(Intent.CATEGORY_OPENABLE).setType("*/*")
        val types = extensions.mapNotNull { MimeTypeMap.getSingleton().getMimeTypeFromExtension(it.lowercase()) }.distinct()
        if (types.isNotEmpty()) intent.putExtra(Intent.EXTRA_MIME_TYPES, types.toTypedArray())
        if (many) intent.putExtra(Intent.EXTRA_ALLOW_MULTIPLE, true)
        return intent
    }

    /** A private copy in its own cache folder, which is gone again if the copy fails. */
    private suspend fun copy(uri: android.net.Uri, photo: Boolean = false): String {
        var directory: File? = null
        try {
            return withContext(Dispatchers.IO) {
                require(uri.scheme == "content") { "Unsupported document provider" }
                val resolver = context.contentResolver
                // Some providers can stream a document without exposing its metadata.
                val displayName = try {
                    resolver.query(uri, arrayOf(OpenableColumns.DISPLAY_NAME), null, null, null)?.use {
                        val column = it.getColumnIndex(OpenableColumns.DISPLAY_NAME)
                        if (column >= 0 && it.moveToFirst()) it.getString(column) else null
                    }
                } catch (_: IllegalArgumentException) {
                    null
                }
                val folder = File(context.cacheDir, "document-${UUID.randomUUID()}").apply { check(mkdir()) }
                directory = folder
                val file = File(folder, DocumentRules.safeName(displayName))
                resolver.openInputStream(uri)?.use { input ->
                    file.outputStream().use { output -> DocumentRules.copyBounded(input, output) }
                } ?: error("Selected file unavailable")
                if (photo) fitPhoto(file)
                file.absolutePath
            }
        } catch (error: Throwable) {
            directory?.deleteRecursively()
            throw failure(error)
        }
    }

    private fun fitPhoto(file: File) {
        val bounds = BitmapFactory.Options().apply { inJustDecodeBounds = true }
        BitmapFactory.decodeFile(file.path, bounds)
        if (bounds.outMimeType != "image/jpeg") return
        val sample = DocumentRules.photoSample(bounds.outWidth, bounds.outHeight)
        if (sample == 1) return
        // ImageDecoder applies EXIF rotation, BitmapFactory on Android 8 leaves it to the viewer.
        val orientation = if (Build.VERSION.SDK_INT < Build.VERSION_CODES.P) {
            ExifInterface(file.path).getAttribute(ExifInterface.TAG_ORIENTATION)
        } else null
        val bitmap = if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.P) {
            ImageDecoder.decodeBitmap(ImageDecoder.createSource(file)) { decoder, _, _ ->
                decoder.allocator = ImageDecoder.ALLOCATOR_SOFTWARE
                decoder.setTargetSampleSize(sample)
            }
        } else {
            BitmapFactory.decodeFile(file.path, BitmapFactory.Options().apply { inSampleSize = sample }) ?: return
        }
        try {
            file.outputStream().use { check(bitmap.compress(Bitmap.CompressFormat.JPEG, 92, it)) }
        } finally {
            bitmap.recycle()
        }
        if (orientation != null) {
            ExifInterface(file.path).apply {
                setAttribute(ExifInterface.TAG_ORIENTATION, orientation)
                saveAttributes()
            }
        }
    }

    suspend fun save(name: String, bytes: ByteArray): Boolean = exclusive {
        val intent = Intent(Intent.ACTION_CREATE_DOCUMENT).addCategory(Intent.CATEGORY_OPENABLE)
            .setType("application/octet-stream")
            .putExtra(Intent.EXTRA_TITLE, DocumentRules.saveTitle(name))
        val answer = bridge.startForResult(intent)
        val uri = answer.data?.data
        if (answer.resultCode != Activity.RESULT_OK || uri == null) return@exclusive false
        try {
            withContext(Dispatchers.IO) {
                require(uri.scheme == "content") { "Unsupported document provider" }
                context.contentResolver.openOutputStream(uri, "wt")?.use { it.write(bytes) } ?: error("Destination unavailable")
            }
        } catch (error: Throwable) {
            throw failure(error)
        }
        true
    }

    private suspend fun <T> exclusive(work: suspend () -> T): T {
        if (!lock.tryLock()) throw PlatformException(PlatformError.Busy, "A document request is already open.")
        try {
            return work()
        } finally {
            lock.unlock()
        }
    }

    private fun failure(error: Throwable): Throwable = when (error) {
        is PlatformException, is kotlinx.coroutines.CancellationException -> error
        else -> PlatformException(PlatformError.Failed, error.message ?: "Document operation failed")
    }
}
