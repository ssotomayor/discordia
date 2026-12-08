package com.discordia.app.ui.chat

import com.discordia.app.model.AttachmentDraft

/** `file_dialog::IMAGE_EXTENSIONS`: what the Image item offers. */
val IMAGE_EXTENSIONS = listOf("png", "jpg", "jpeg", "gif", "webp", "avif", "bmp")

/** `file_dialog::STORED_IMAGE_EXTENSIONS`: what a new sticker may be. */
val STORED_IMAGE_EXTENSIONS = listOf("png", "jpg", "jpeg", "gif", "webp")

/** `compose::MAX_ATTACHMENTS`: most attachments one send takes. */
const val MAX_ATTACHMENTS = 10

/** `compose::TOO_MANY_ATTACHMENTS`, in the catalog's English. */
const val TOO_MANY_ATTACHMENTS = "Up to 10 attachments at a time."

/** Which attachment of how many is going out. */
data class Sending(val index: Int, val total: Int)

/**
 * The composer's pending pictures and files (`Pending` in `chat.rs`). Each is sent as its own message,
 * the text with the first; the first refusal stops the rest, which stay with the reason. As
 * `generation` there, a read finishing after the composer was cleared is dropped.
 */
data class AttachState(
    val drafts: List<AttachmentDraft> = emptyList(),
    val reading: Boolean = false,
    val sending: Sending? = null,
    val error: String? = null,
    val viewOnce: Boolean = false,
    val generation: Long = 0,
) {
    /** `load_attachment` refuses while a read is under way: a held paste asks many times. */
    val canRead: Boolean get() = !reading && sending == null && drafts.size < MAX_ATTACHMENTS

    /** How many more a pick may add. */
    val room: Int get() = (MAX_ATTACHMENTS - drafts.size).coerceAtLeast(0)

    /** Nothing leaves while a batch goes out: what is left of it stays, with the reason, when one is refused. */
    val canRemove: Boolean get() = sending == null

    val hasPicture: Boolean get() = drafts.any { it.image }

    fun startReading(): AttachState = copy(reading = true)

    /**
     * What the core accepted joins the list, up to the limit; the first refusal is the reason shown,
     * else the limit when a pick held more than fit ([leftOut]: the picker already stopped at [room]).
     */
    fun read(generation: Long, results: List<Result<AttachmentDraft>>, leftOut: Boolean = false): AttachState {
        if (generation != this.generation) return copy(reading = false)
        val accepted = results.mapNotNull { it.getOrNull() }
        val fits = accepted.take(room)
        val refused = results.firstNotNullOfOrNull { it.exceptionOrNull() }?.let { it.message ?: it.toString() }
        val tooMany = leftOut || fits.size < accepted.size
        val next = drafts + fits
        return copy(
            drafts = next,
            reading = false,
            error = refused ?: TOO_MANY_ATTACHMENTS.takeIf { tooMany },
            viewOnce = viewOnce && next.any { it.image },
        )
    }

    fun remove(path: String): AttachState {
        val next = drafts.filterNot { it.path == path }
        return copy(drafts = next, viewOnce = viewOnce && next.any { it.image })
    }

    fun toggleViewOnce(): AttachState = copy(viewOnce = !viewOnce)

    fun startSending(): AttachState = copy(sending = Sending(0, drafts.size), error = null)

    fun progress(index: Int): AttachState = copy(sending = sending?.copy(index = index))

    /** One taken leaves the composer. */
    fun sentOne(path: String): AttachState = remove(path)

    fun failed(message: String): AttachState = copy(sending = null, error = message)

    fun finished(): AttachState = copy(sending = null)

    fun clearError(): AttachState = copy(error = null)
}

/** Saved state: four fields per attachment, then whether view once is on. One saved before this read as one. */
fun packAttachments(state: AttachState): ArrayList<String>? {
    if (state.drafts.isEmpty()) return null
    val fields = state.drafts.flatMap { listOf(it.path, it.name.orEmpty(), it.bytes.toString(), it.image.toString()) }
    return ArrayList(fields + state.viewOnce.toString())
}

fun unpackAttachments(packed: List<String>?): AttachState {
    val fields = packed?.takeIf { it.size > 1 && (it.size - 1) % 4 == 0 } ?: return AttachState()
    val drafts = fields.dropLast(1).chunked(4).mapNotNull { (path, name, bytes, image) ->
        bytes.toLongOrNull()?.let { AttachmentDraft(path, name.ifEmpty { null }, it, image.toBoolean()) }
    }.take(MAX_ATTACHMENTS)
    return AttachState(drafts = drafts, viewOnce = fields.last().toBoolean() && drafts.any { it.image })
}

/** `file_kb`: a size the way the pending file's chip writes it. */
fun kilobytes(bytes: Long): Long = maxOf(1L, (bytes + 999) / 1000)

/** `.dxf-gif-grid`'s two CSS columns: in order, the first column taking as many as keeps the two closest. */
fun splitColumns(heights: List<Float>): Int {
    if (heights.size < 2) return heights.size
    val total = heights.sum()
    var best = 1
    var bestTaller = Float.MAX_VALUE
    var running = 0f
    for (split in 1 until heights.size) {
        running += heights[split - 1]
        val taller = maxOf(running, total - running)
        if (taller < bestTaller) {
            bestTaller = taller
            best = split
        }
    }
    return best
}
