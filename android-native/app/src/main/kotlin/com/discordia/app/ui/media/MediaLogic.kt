package com.discordia.app.ui.media

import com.discordia.app.model.Channel
import com.discordia.app.model.ChannelKind
import com.discordia.app.model.Selection
import com.discordia.app.model.VideoKind
import com.discordia.app.model.VideoTile
import kotlin.math.ceil
import kotlin.math.max
import kotlin.math.min
import kotlin.math.sqrt

/** `media_guild`: the guild my call is in. */
fun mediaGuild(voiceChannel: String?, channels: List<Channel>): String? =
    voiceChannel?.let { id -> channels.firstOrNull { it.id == id }?.guildId }

/** `media_chat_visible`: the strip belongs to its guild's chat, whichever channel of it is open. */
fun mediaChatVisible(voiceChannel: String?, selection: Selection, channels: List<Channel>): Boolean {
    val guild = mediaGuild(voiceChannel, channels) ?: return false
    return selection.guildId == guild && channels.any { it.id == selection.channelId && it.guildId == guild }
}

/** Whether the strip is drawn, which is what the room is told (`setMediaPanelVisibility`). */
fun mediaPanelVisible(onChat: Boolean, voiceChannel: String?, selection: Selection, channels: List<Channel>): Boolean =
    onChat && mediaChatVisible(voiceChannel, selection, channels)

/**
 * `open_media_chat`: the channel to select so the strip shows, or null when it already does. The
 * guild's first text channel, else the call's own.
 */
fun mediaChatTarget(voiceChannel: String?, selection: Selection, channels: List<Channel>): String? {
    if (mediaChatVisible(voiceChannel, selection, channels)) return null
    val guild = mediaGuild(voiceChannel, channels) ?: return null
    return channels.firstOrNull { it.guildId == guild && it.kind == ChannelKind.Text }?.id ?: voiceChannel
}

/** What `MobileWorkspace` watches to notice media starting. */
data class MediaKeys(
    val sharing: Boolean = false,
    val camera: Boolean = false,
    val screens: Set<String> = emptySet(),
    val cameras: Set<String> = emptySet(),
)

fun mediaKeys(sharing: Boolean, camera: Boolean, tiles: List<VideoTile>): MediaKeys = MediaKeys(
    sharing = sharing,
    camera = camera,
    screens = tiles.filter { it.kind == VideoKind.Screen && it.watching && !it.isSelf }.mapTo(HashSet()) { it.pubkey },
    cameras = tiles.filter { it.kind == VideoKind.Camera && it.watching && !it.isSelf }.mapTo(HashSet()) { it.pubkey },
)

/** Starting my share or camera, or watching someone new, turns to their chat; stopping does not. */
fun mediaStarted(old: MediaKeys, new: MediaKeys): Boolean =
    (new.sharing && !old.sharing) ||
        (new.camera && !old.camera) ||
        !old.screens.containsAll(new.screens) ||
        !old.cameras.containsAll(new.cameras)

/** `stream_placement::InlineView`: all streams, one focused, or one full screen. A phone has no popout. */
sealed interface InlineView {
    data object Mosaic : InlineView
    data class Focused(val sharer: String) : InlineView
    data class Fullscreen(val sharer: String) : InlineView
}

fun InlineView.toggleFocus(sharer: String): InlineView =
    if (this is InlineView.Focused && this.sharer == sharer) InlineView.Mosaic else InlineView.Focused(sharer)

fun InlineView.toggleFullscreen(sharer: String): InlineView =
    if (this is InlineView.Fullscreen && this.sharer == sharer) InlineView.Mosaic else InlineView.Fullscreen(sharer)

/** A view may name only a watched stream; focus also needs another one to leave. */
fun InlineView.reconciled(watched: List<String>): InlineView = when (this) {
    is InlineView.Fullscreen -> if (sharer in watched) this else InlineView.Mosaic
    is InlineView.Focused -> if (sharer in watched && watched.size > 1) this else InlineView.Mosaic
    InlineView.Mosaic -> this
}

/** The stream drawn alone, if any. */
fun InlineView.selected(): String? = when (this) {
    InlineView.Mosaic -> null
    is InlineView.Focused -> sharer
    is InlineView.Fullscreen -> sharer
}

/**
 * `stream_viewer::grid_style`: the columns and rows whose 16:9 video is largest, up to four
 * across, with 8 px gaps and 82 px of chrome per tile. Sizes are in the same unit as the gaps.
 */
fun streamGrid(count: Int, width: Float, height: Float): Pair<Int, Int> {
    val n = max(count, 1)
    var best = Triple(1, n, 0f)
    for (cols in 1..min(n, 4)) {
        val rows = (n + cols - 1) / cols
        val tileWidth = (width - 8f * (cols - 1)) / cols
        val tileHeight = max((height - 8f * (rows - 1)) / rows - 82f, 0f)
        val videoWidth = min(tileWidth, tileHeight * 16f / 9f)
        val area = videoWidth * videoWidth * 9f / 16f
        if (area > best.third) best = Triple(cols, rows, area)
    }
    return best.first to best.second
}

/** `CameraGridWindow`: a square-ish grid, columns first. */
fun cameraGrid(count: Int): Pair<Int, Int> {
    val cols = max(ceil(sqrt(count.toDouble())).toInt(), 1)
    val rows = max((count + cols - 1) / cols, 1)
    return cols to rows
}

/** `CameraQuality` as the setup dialog offers it. */
val CAMERA_HEIGHTS = listOf(480, 720, 1080)
val CAMERA_RATES = listOf(15, 30, 60)

fun normalizedCameraHeight(height: Int): Int = if (height in CAMERA_HEIGHTS) height else 720

fun normalizedCameraFps(fps: Int): Int = if (fps in CAMERA_RATES) fps else 30

/**
 * `finish_setup` and `screen_consent_matches`: a dialog or consent answered after the call
 * changed starts nothing.
 */
fun sameCall(askedIn: String?, current: String?): Boolean = askedIn != null && askedIn == current
