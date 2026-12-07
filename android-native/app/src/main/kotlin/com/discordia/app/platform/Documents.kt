package com.discordia.app.platform

import android.app.Activity
import android.content.Context
import android.content.Intent
import android.provider.OpenableColumns
import android.webkit.MimeTypeMap
import com.discordia.app.core.DocumentPicks
import com.discordia.app.core.PlatformError
import com.discordia.app.core.PlatformException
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
            .filter { it >= ' ' && it != '\u007f' }.take(200)
        return name.takeUnless { it.isBlank() || it == "." || it == ".." } ?: FALLBACK_NAME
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
        val uris = if (clip != null) List(clip.itemCount) { clip.getItemAt(it).uri } else listOfNotNull(data.data)
        val copies = mutableListOf<String>()
        try {
            for (uri in uris.take(max.coerceAtLeast(0))) copies += copy(uri)
        } catch (error: Throwable) {
            copies.forEach { File(it).parentFile?.deleteRecursively() }
            throw error
        }
        DocumentPicks(copies, leftOut = uris.size > copies.size)
    }

    private fun openIntent(extensions: List<String>, many: Boolean): Intent {
        val intent = Intent(Intent.ACTION_OPEN_DOCUMENT).addCategory(Intent.CATEGORY_OPENABLE).setType("*/*")
        val types = extensions.mapNotNull { MimeTypeMap.getSingleton().getMimeTypeFromExtension(it.lowercase()) }.distinct()
        if (types.isNotEmpty()) intent.putExtra(Intent.EXTRA_MIME_TYPES, types.toTypedArray())
        if (many) intent.putExtra(Intent.EXTRA_ALLOW_MULTIPLE, true)
        return intent
    }

    /** A private copy in its own cache folder, which is gone again if the copy fails. */
    private suspend fun copy(uri: android.net.Uri): String {
        var directory: File? = null
        try {
            return withContext(Dispatchers.IO) {
                require(uri.scheme == "content") { "Unsupported document provider" }
                val resolver = context.contentResolver
                val displayName = resolver.query(uri, arrayOf(OpenableColumns.DISPLAY_NAME), null, null, null)?.use {
                    if (it.moveToFirst()) it.getString(0) else null
                }
                val folder = File(context.cacheDir, "document-${UUID.randomUUID()}").apply { check(mkdir()) }
                directory = folder
                val file = File(folder, DocumentRules.safeName(displayName))
                resolver.openInputStream(uri)?.use { input ->
                    file.outputStream().use { output -> DocumentRules.copyBounded(input, output) }
                } ?: error("Selected file unavailable")
                file.absolutePath
            }
        } catch (error: Throwable) {
            directory?.deleteRecursively()
            throw failure(error)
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
