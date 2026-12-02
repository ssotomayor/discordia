package com.discordia.app.ui.profile

import com.discordia.app.model.CropRect
import com.discordia.app.model.CropShape
import com.discordia.app.model.CropSource
import kotlin.math.abs
import kotlin.math.max
import kotlin.math.min

/** `OUT_LONG_EDGE`. */
private const val OUT_LONG_EDGE = 1024

/** `protocol::MAX_STICKER_SIDE`. */
const val MAX_STICKER_SIDE = 160

/** `protocol::MAX_IMAGE_BYTES`: what an avatar or banner may weigh once cropped (`embed_image`). */
const val MAX_IMAGE_BYTES = 2L * 1024 * 1024

fun CropShape.aspect(): Double = if (this == CropShape.Banner) 3.0 else 1.0

/** `CropShape::output`, width by height. */
fun CropShape.output(): Pair<Int, Int> = when (this) {
    CropShape.Square -> 512 to 512
    CropShape.Sticker -> MAX_STICKER_SIDE to MAX_STICKER_SIDE
    CropShape.Banner -> OUT_LONG_EDGE to (OUT_LONG_EDGE / 3.0).toInt()
}

/** `preview_w`, in dp; a narrower screen shrinks the frame, which the crop does not notice. */
fun CropShape.previewWidth(): Double = if (this == CropShape.Banner) 360.0 else 260.0

/** The frame the picture is positioned in, at most [available] wide. */
fun frameSize(shape: CropShape, available: Double): Pair<Double, Double> {
    val width = min(shape.previewWidth(), available)
    return width to width / shape.aspect()
}

/** `least_zoom`: a sticker may show all of the picture, anything else fills its frame. */
fun leastZoom(shape: CropShape, frame: Pair<Double, Double>, picture: CropSource): Double {
    val across = frame.first / picture.width
    val down = frame.second / picture.height
    return if (shape == CropShape.Sticker) min(across, down) else max(across, down)
}

/** Five times the zoom that fills the frame. */
fun mostZoom(frame: Pair<Double, Double>, picture: CropSource): Double =
    max(frame.first / picture.width, frame.second / picture.height) * 5.0

/** Where the picture sits: its scale and its centre's offset from the frame's, in dp. */
data class CropView(val zoom: Double, val dx: Double, val dy: Double)

/**
 * The view as `ImageEditor` draws it: zoom within its limits, and the offset within the slack. A
 * picture smaller than the frame moves inside it, a larger one only as far as its edges.
 */
fun clampView(view: CropView, shape: CropShape, frame: Pair<Double, Double>, picture: CropSource): CropView {
    val zoom = view.zoom.coerceIn(leastZoom(shape, frame, picture), max(leastZoom(shape, frame, picture), mostZoom(frame, picture)))
    val slackX = abs(picture.width * zoom - frame.first) / 2
    val slackY = abs(picture.height * zoom - frame.second) / 2
    return CropView(zoom, view.dx.coerceIn(-slackX, slackX), view.dy.coerceIn(-slackY, slackY))
}

/** The source rectangle under the frame (`[sx, sy, sw, sh]`). */
fun cropRect(view: CropView, frame: Pair<Double, Double>, picture: CropSource): CropRect {
    val width = frame.first / view.zoom
    val height = frame.second / view.zoom
    return CropRect(
        x = picture.width / 2.0 - view.dx / view.zoom - width / 2,
        y = picture.height / 2.0 - view.dy / view.zoom - height / 2,
        width = width,
        height = height,
    )
}

/** The Zoom slider's 0–100 for [zoom]. */
fun zoomPercent(zoom: Double, least: Double, most: Double): Int =
    if (most <= least) 0 else ((zoom - least) / (most - least) * 100.0).toInt().coerceIn(0, 100)

/** The zoom the slider's [percent] stands for. */
fun zoomAt(percent: Float, least: Double, most: Double): Double = least + (most - least) * (percent / 100.0)

/** `on_original`: offered only when the picture already fits the output and its file is within [limit]. */
fun offersOriginal(shape: CropShape, picture: CropSource, bytes: Long, limit: Long): Boolean {
    val (width, height) = shape.output()
    return bytes <= limit && picture.width <= width && picture.height <= height
}
