package com.discordia.app.ui.chat

import com.discordia.app.model.AttachmentDraft

/** `file_dialog::IMAGE_EXTENSIONS`: what the Image item offers. */
val IMAGE_EXTENSIONS = listOf("png", "jpg", "jpeg", "gif", "webp", "avif", "bmp")

/** `file_dialog::STORED_IMAGE_EXTENSIONS`: what a new sticker may be. */
val STORED_IMAGE_EXTENSIONS = listOf("png", "jpg", "jpeg", "gif", "webp")

/**
 * The composer's one pending picture or file (`pending_image`/`pending_file`). As `generation` in
 * `chat.rs`, a read or a picture's send finishing after a remove or newer pick is dropped.
 */
data class AttachState(
    val draft: AttachmentDraft? = null,
    val reading: Boolean = false,
    val sending: Boolean = false,
    val error: String? = null,
    val viewOnce: Boolean = false,
    val generation: Long = 0,
) {
    /** `load_attachment` refuses while a read is under way: a held paste asks many times. */
    val canRead: Boolean get() = !reading

    /** A file stays until the server takes it (its Remove is disabled); a picture's send can be abandoned. */
    val canRemove: Boolean get() = draft != null && !(sending && !draft.image)

    fun startReading(): AttachState = copy(reading = true, generation = generation + 1)

    fun read(generation: Long, result: Result<AttachmentDraft>): AttachState {
        if (generation != this.generation) return copy(reading = false)
        return result.fold(
            onSuccess = { copy(draft = it, reading = false, error = null, viewOnce = viewOnce && it.image) },
            onFailure = { copy(reading = false, error = it.message ?: it.toString()) },
        )
    }

    fun remove(): AttachState = copy(draft = null, sending = false, viewOnce = false, generation = generation + 1)

    fun toggleViewOnce(): AttachState = copy(viewOnce = !viewOnce)

    fun startSending(): AttachState = copy(sending = true, error = null)

    /** Success clears it; a failure keeps it with the reason, as the draft is kept. */
    fun sent(generation: Long, result: Result<Unit>): AttachState {
        if (generation != this.generation) return this
        return result.fold(
            onSuccess = { copy(draft = null, sending = false, viewOnce = false, generation = this.generation + 1) },
            onFailure = { copy(sending = false, error = it.message ?: it.toString()) },
        )
    }

    fun clearError(): AttachState = copy(error = null)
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
