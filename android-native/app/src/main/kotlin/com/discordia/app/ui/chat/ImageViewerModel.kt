package com.discordia.app.ui.chat

import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.lifecycle.SavedStateHandle
import androidx.lifecycle.ViewModel

/** What the viewer shows: a blob it upgrades from preview to original, or a pending attachment as it is. */
sealed interface ViewerTarget {
    data class Media(val sentinel: String) : ViewerTarget
    data class Local(val path: String) : ViewerTarget

    /** An encrypted DM picture, upgraded to its original as a blob is. */
    data class Dm(val messageId: String) : ViewerTarget

    /** An opened view-once picture: never saved, since the viewer holds the only copy (`dm_images::ViewOnce`). */
    class Held(val bytes: ByteArray) : ViewerTarget
}

/** `AppState::image_viewer`: one at a time, over everything, kept across a recreation by reference. */
class ImageViewerModel(private val saved: SavedStateHandle) : ViewModel() {
    var target by mutableStateOf(restore())
        private set

    fun open(next: ViewerTarget) = store(next)

    fun close() = store(null)

    private fun store(next: ViewerTarget?) {
        target = next
        saved[TARGET] = when (next) {
            null -> null
            is ViewerTarget.Media -> arrayListOf(MEDIA, next.sentinel)
            is ViewerTarget.Local -> arrayListOf(LOCAL, next.path)
            is ViewerTarget.Dm -> arrayListOf(DM, next.messageId)
            is ViewerTarget.Held -> null
        }
    }

    private fun restore(): ViewerTarget? {
        val held = saved.get<ArrayList<String>>(TARGET)?.takeIf { it.size == 2 } ?: return null
        return when (held[0]) {
            MEDIA -> ViewerTarget.Media(held[1])
            LOCAL -> ViewerTarget.Local(held[1])
            DM -> ViewerTarget.Dm(held[1])
            else -> null
        }
    }

    private companion object {
        const val TARGET = "viewer"
        const val MEDIA = "media"
        const val LOCAL = "local"
        const val DM = "dm"
    }
}
