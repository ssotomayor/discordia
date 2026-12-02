package com.discordia.app.model

import androidx.compose.runtime.Immutable

/** `video_viewer::VideoKind`. */
enum class VideoKind { Camera, Screen }

/**
 * A camera or screen of someone in my call (`Viewer::tiles`). [hasTrack] is a picture this device
 * receives; a camera draws while a surface shows it, a screen only while [watching].
 */
@Immutable
data class VideoTile(
    val pubkey: String,
    val name: String,
    val kind: VideoKind,
    val isSelf: Boolean,
    val watching: Boolean,
    val hasTrack: Boolean,
    val stalled: Boolean,
    val width: Int?,
    val height: Int?,
)
