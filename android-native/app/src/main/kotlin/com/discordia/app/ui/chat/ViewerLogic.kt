package com.discordia.app.ui.chat

import kotlin.math.hypot
import kotlin.math.max
import kotlin.math.min

// `image-viewer.js`'s rules. Distances are in dp, as the script's are in CSS px.
const val MIN_ZOOM = 1f
const val MAX_ZOOM = 8f
const val ZOOM_IN_STEP = 1.25f
const val ZOOM_OUT_STEP = 0.8f
const val DOUBLE_TAP_ZOOM = 2f
const val DISMISS_DRAG_DP = 80f
const val MOVE_SLOP_DP = 5f
const val DOUBLE_TAP_SLOP_DP = 25f
const val DOUBLE_TAP_MILLIS = 300L

/** How long the viewer waits for the original before it says it could not load (`ZoomViewer`). */
const val ORIGINAL_TIMEOUT_MILLIS = 30_000L

/**
 * `translate3d(x, y, 0) scale(s)` about the picture's centre; every point here is relative to
 * that centre before the transform, as the script's `point` is.
 */
data class Zoom(val scale: Float = MIN_ZOOM, val x: Float = 0f, val y: Float = 0f) {
    /** `zoom`: the point under [atX], [atY] stays where it is. */
    fun zoomTo(next: Float, atX: Float = 0f, atY: Float = 0f): Zoom {
        val clamped = next.coerceIn(MIN_ZOOM, MAX_ZOOM)
        val ratio = clamped / scale
        return Zoom(clamped, atX - (atX - x) * ratio, atY - (atY - y) * ratio)
    }

    /** Two fingers: scaled by the change in their spread about where they were, then moved with them. */
    fun pinch(ratio: Float, fromX: Float, fromY: Float, toX: Float, toY: Float): Zoom {
        val zoomed = zoomTo(scale * ratio, fromX, fromY)
        return zoomed.copy(x = zoomed.x + toX - fromX, y = zoomed.y + toY - fromY)
    }

    /** A double tap: back to fit when zoomed, else twice the size about the tap. */
    fun toggle(atX: Float, atY: Float): Zoom = zoomTo(if (scale > MIN_ZOOM) MIN_ZOOM else DOUBLE_TAP_ZOOM, atX, atY)

    /**
     * `clamp`: no further than the picture's edge reaches the stage's. At fit it only moves down,
     * which is the drag that closes it.
     */
    fun clamped(contentWidth: Float, contentHeight: Float, stageWidth: Float, stageHeight: Float): Zoom {
        val s = scale.coerceIn(MIN_ZOOM, MAX_ZOOM)
        if (s <= MIN_ZOOM) return Zoom(s, 0f, max(0f, y))
        val maxX = max(0f, (contentWidth * s - stageWidth) / 2)
        val maxY = max(0f, (contentHeight * s - stageHeight) / 2)
        return Zoom(s, x.coerceIn(-maxX, maxX), y.coerceIn(-maxY, maxY))
    }

    /** `release` at fit: the downward drag springs back. */
    fun settled(): Zoom = if (scale <= MIN_ZOOM) copy(y = 0f) else this

    val percent: Int get() = Math.round(scale * 100)
}

/**
 * The picture's box in the stage. A preview that will be upgraded is fitted, small or not, as the
 * script sizes a progressive image; anything else is never enlarged past its own size.
 */
fun fittedSize(width: Float, height: Float, stageWidth: Float, stageHeight: Float, enlarge: Boolean): Pair<Float, Float> {
    if (width <= 0f || height <= 0f || stageWidth <= 0f || stageHeight <= 0f) return stageWidth to stageHeight
    var scale = min(stageWidth / width, stageHeight / height)
    if (!enlarge) scale = min(scale, 1f)
    return width * scale to height * scale
}

/** A finger lifted without moving, for telling a double tap. */
data class Tap(val x: Float, val y: Float, val atMillis: Long)

fun isDoubleTap(last: Tap?, now: Tap, slop: Float): Boolean =
    last != null && now.atMillis - last.atMillis < DOUBLE_TAP_MILLIS && hypot(now.x - last.x, now.y - last.y) < slop

enum class ViewerLoad { Loading, Failed, Ready }

/**
 * `ImageView`: the preview shows at once, and the original replaces it only once it has drawn. A
 * result for an earlier [attempt] is stale; nothing to upgrade to is already [ViewerLoad.Ready].
 */
data class ViewerProgress(val status: ViewerLoad, val attempt: Int = 0) {
    fun loaded(attempt: Int): ViewerProgress = if (attempt == this.attempt && status == ViewerLoad.Loading) copy(status = ViewerLoad.Ready) else this

    fun failed(attempt: Int): ViewerProgress = if (attempt == this.attempt && status == ViewerLoad.Loading) copy(status = ViewerLoad.Failed) else this

    fun retry(): ViewerProgress = ViewerProgress(ViewerLoad.Loading, attempt + 1)

    companion object {
        fun start(upgrades: Boolean) = ViewerProgress(if (upgrades) ViewerLoad.Loading else ViewerLoad.Ready)
    }
}
