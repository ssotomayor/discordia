package com.discordia.app.ui.chat

import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.gestures.awaitEachGesture
import androidx.compose.foundation.gestures.awaitFirstDown
import androidx.compose.foundation.gestures.calculateCentroid
import androidx.compose.foundation.gestures.calculateZoom
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.safeDrawing
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.sizeIn
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.layout.windowInsetsPadding
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.Icon
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.key
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.alpha
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.shadow
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Rect
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.input.pointer.positionChange
import androidx.compose.ui.input.pointer.positionChanged
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.layout.boundsInParent
import androidx.compose.ui.layout.onGloballyPositioned
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.platform.LocalLayoutDirection
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.paneTitle
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.discordia.app.i18n.t
import com.discordia.app.media.MediaVariant
import com.discordia.app.media.PictureSource
import com.discordia.app.nav.BackEntry
import com.discordia.app.nav.BackPriority
import com.discordia.app.theme.Ember
import com.discordia.app.ui.components.DxIcons
import com.discordia.app.ui.components.Picture
import com.discordia.app.ui.components.PictureState
import com.discordia.app.ui.components.TouchTarget
import kotlin.math.abs
import kotlin.math.max
import kotlinx.coroutines.delay

/** `ImageViewer`: mounted at the app's root, over everything, Back closing it before settings. */
@Composable
fun ImageViewer(model: ImageViewerModel) {
    val target = model.target ?: return
    key(target) { ZoomViewer(target, model::close) }
}

/** The transform and the boxes it is clamped against, in px; read by the gesture loop as it runs. */
private class ZoomBox {
    var zoom by mutableStateOf(Zoom())
    var content by mutableStateOf(Rect.Zero)
    var width = 0f
    var height = 0f

    fun set(next: Zoom) {
        zoom = next.clamped(width, height, content.width, content.height)
    }

    /** A point relative to the picture's untransformed centre, as the script's `point` is. */
    fun relative(at: Offset): Offset = at - content.center

    fun hits(at: Offset): Boolean {
        val p = relative(at)
        return abs(p.x - zoom.x) <= width * zoom.scale / 2 && abs(p.y - zoom.y) <= height * zoom.scale / 2
    }
}

@Composable
private fun ZoomViewer(target: ViewerTarget, onClose: () -> Unit) {
    val density = LocalDensity.current
    val close by rememberUpdatedState(onClose)
    BackEntry(BackPriority.IMAGE_VIEWER) { close() }

    val upgrades = target is ViewerTarget.Media || target is ViewerTarget.Dm
    val source = when (target) {
        is ViewerTarget.Media -> PictureSource.Media(target.sentinel)
        is ViewerTarget.Local -> PictureSource.Local(target.path)
        is ViewerTarget.Dm -> PictureSource.DmImage(target.messageId)
        is ViewerTarget.Held -> PictureSource.Held(target.bytes)
    }
    var progress by remember { mutableStateOf(ViewerProgress.start(upgrades)) }
    var natural by remember { mutableStateOf<Pair<Float, Float>?>(null) }
    val box = remember { ZoomBox() }
    LaunchedEffect(progress) {
        if (progress.status == ViewerLoad.Loading) {
            delay(ORIGINAL_TIMEOUT_MILLIS)
            progress = progress.failed(progress.attempt)
        }
    }

    val viewerLabel = t("Image viewer")
    Box(
        Modifier
            .fillMaxSize()
            .background(Color.Black.copy(alpha = 0.88f))
            .semantics { paneTitle = viewerLabel }
            .viewerGestures(box, density.density, close),
    ) {
        Box(
            Modifier
                .fillMaxSize()
                .windowInsetsPadding(WindowInsets.safeDrawing)
                .padding(start = 16.dp, end = 16.dp, top = 76.dp, bottom = 20.dp)
                .onGloballyPositioned { box.content = it.boundsInParent() },
            contentAlignment = Alignment.Center,
        ) {
            val stage = box.content
            val (width, height) = natural?.let { (w, h) -> fittedSize(w, h, stage.width, stage.height, enlarge = upgrades) }
                ?: (stage.width to stage.height)
            box.width = width
            box.height = height
            val zoom = box.zoom
            Box(
                Modifier
                    .size(with(density) { width.toDp() }, with(density) { height.toDp() })
                    .graphicsLayer {
                        translationX = zoom.x
                        translationY = zoom.y
                        scaleX = zoom.scale
                        scaleY = zoom.scale
                    }
                    .shadow(20.dp, RoundedCornerShape(6.dp))
                    .clip(RoundedCornerShape(6.dp)),
            ) {
                Picture(source, t("attachment"), Modifier.fillMaxSize(), contentScale = ContentScale.Fit, fullSize = true) { state ->
                    if (state is PictureState.Ready && state.width.isFinite() && state.height.isFinite()) natural = state.width to state.height
                }
                if (upgrades && progress.status != ViewerLoad.Failed) {
                    val attempt = progress.attempt
                    Picture(
                        source,
                        null,
                        Modifier.fillMaxSize(),
                        variant = MediaVariant.Original,
                        contentScale = ContentScale.Fit,
                        fullSize = true,
                        attempt = attempt,
                    ) { state ->
                        when (state) {
                            is PictureState.Ready -> progress = progress.loaded(attempt)
                            PictureState.Failed -> progress = progress.failed(attempt)
                            PictureState.Loading -> Unit
                        }
                    }
                }
            }
        }
        ZoomControls(box.zoom, Modifier.align(Alignment.TopEnd), onZoom = { box.set(it) }, onClose = close)
        if (progress.status != ViewerLoad.Ready) {
            LoadStatus(progress.status, Modifier.align(Alignment.BottomCenter)) { progress = progress.retry() }
        }
    }
}

/**
 * `image-viewer.js`'s pointer rules: pinch, pan when zoomed, drag down at fit to close; a still
 * tap off the picture closes and a double tap on it toggles 2×.
 */
private fun Modifier.viewerGestures(box: ZoomBox, density: Float, close: () -> Unit): Modifier = pointerInput(box) {
    var lastTap: Tap? = null
    awaitEachGesture {
        val down = awaitFirstDown(requireUnconsumed = false)
        val start = down.position
        val onPicture = box.hits(start)
        var moved = false
        var last = down.position
        var lastTime = down.uptimeMillis
        while (true) {
            val event = awaitPointerEvent()
            val pressed = event.changes.filter { it.pressed }
            if (pressed.isEmpty()) {
                event.changes.firstOrNull()?.let {
                    last = it.position
                    lastTime = it.uptimeMillis
                }
                break
            }
            if (pressed.size >= 2) {
                moved = true
                lastTap = null
                val before = box.relative(event.calculateCentroid(useCurrent = false))
                val after = box.relative(event.calculateCentroid(useCurrent = true))
                box.set(box.zoom.pinch(event.calculateZoom(), before.x, before.y, after.x, after.y))
            } else {
                val change = pressed[0]
                if ((change.position - start).getDistance() > MOVE_SLOP_DP * density) moved = true
                val zoom = box.zoom
                box.set(
                    if (zoom.scale > MIN_ZOOM) {
                        val delta = change.positionChange()
                        zoom.copy(x = zoom.x + delta.x, y = zoom.y + delta.y)
                    } else {
                        zoom.copy(y = max(0f, change.position.y - start.y))
                    },
                )
            }
            event.changes.forEach { if (it.positionChanged()) it.consume() }
        }
        val zoom = box.zoom
        if (zoom.scale <= MIN_ZOOM && last.y - start.y > DISMISS_DRAG_DP * density) {
            close()
            return@awaitEachGesture
        }
        box.set(zoom.settled())
        if (!moved) {
            if (!onPicture) {
                close()
            } else {
                val p = box.relative(last)
                val tap = Tap(p.x, p.y, lastTime)
                if (isDoubleTap(lastTap, tap, DOUBLE_TAP_SLOP_DP * density)) {
                    box.set(box.zoom.toggle(p.x, p.y))
                    lastTap = null
                } else {
                    lastTap = tap
                }
            }
        }
    }
}

/** `.dxf-image-controls`: out, the zoom as a reset, in, close; kept clear of the cut-out. */
@Composable
private fun ZoomControls(zoom: Zoom, modifier: Modifier, onZoom: (Zoom) -> Unit, onClose: () -> Unit) {
    val colors = Ember.colors
    val density = LocalDensity.current
    val direction = LocalLayoutDirection.current
    val insets = WindowInsets.safeDrawing
    val top = with(density) { max(12.dp.roundToPx(), insets.getTop(this)).toDp() }
    val end = with(density) { max(12.dp.roundToPx(), insets.getRight(this, direction)).toDp() }
    val shape = RoundedCornerShape(12.dp)
    val toolbar = t("Image zoom")
    Row(
        modifier
            .padding(top = top, end = end)
            .clip(shape)
            .background(colors.panelSolid)
            .border(1.dp, colors.border, shape)
            .padding(4.dp)
            .semantics { contentDescription = toolbar },
        horizontalArrangement = Arrangement.spacedBy(4.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        ControlButton(t("Zoom out"), enabled = zoom.scale > MIN_ZOOM, onClick = { onZoom(zoom.zoomTo(zoom.scale * ZOOM_OUT_STEP)) }) {
            Text("−", color = colors.textMuted, fontSize = 18.sp)
        }
        ControlButton(t("Reset zoom"), enabled = true, minWidth = 62.dp, onClick = { onZoom(Zoom()) }) {
            Text("${zoom.percent}%", color = colors.textMuted, fontSize = 12.sp)
        }
        ControlButton(t("Zoom in"), enabled = zoom.scale < MAX_ZOOM, onClick = { onZoom(zoom.zoomTo(zoom.scale * ZOOM_IN_STEP)) }) {
            ControlIcon(DxIcons.Plus)
        }
        ControlButton(t("Close"), enabled = true, onClick = onClose) { ControlIcon(DxIcons.Close) }
    }
}

@Composable
private fun ControlIcon(icon: ImageVector) {
    Icon(icon, contentDescription = null, tint = Ember.colors.textMuted, modifier = Modifier.size(16.dp))
}

@Composable
private fun ControlButton(label: String, enabled: Boolean, onClick: () -> Unit, minWidth: Dp = TouchTarget, content: @Composable () -> Unit) {
    Box(
        Modifier
            .sizeIn(minWidth = minWidth, minHeight = TouchTarget)
            .clip(RoundedCornerShape(8.dp))
            .clickable(enabled = enabled, role = Role.Button, onClickLabel = label, onClick = onClick)
            .semantics { contentDescription = label }
            .alpha(if (enabled) 1f else 0.35f),
        contentAlignment = Alignment.Center,
    ) {
        content()
    }
}

/** `.dxf-image-status`: the original on its way, or not coming, with a retry. */
@Composable
private fun LoadStatus(status: ViewerLoad, modifier: Modifier, onRetry: () -> Unit) {
    val colors = Ember.colors
    val density = LocalDensity.current
    val bottom = with(density) { max(16.dp.roundToPx(), WindowInsets.safeDrawing.getBottom(this)).toDp() }
    Row(
        modifier
            .padding(bottom = bottom, start = 16.dp, end = 16.dp)
            .widthIn(max = 480.dp)
            .clip(RoundedCornerShape(10.dp))
            .background(colors.panelSolid)
            .padding(horizontal = 12.dp, vertical = 6.dp),
        horizontalArrangement = Arrangement.spacedBy(12.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        if (status == ViewerLoad.Loading) {
            Text(t("Loading image…"), color = colors.text, fontSize = 13.sp)
        } else {
            Text(t("Could not load image."), color = colors.text, fontSize = 13.sp)
            val retry = t("Retry")
            Box(
                Modifier
                    .sizeIn(minWidth = TouchTarget, minHeight = TouchTarget)
                    .clickable(role = Role.Button, onClick = onRetry),
                contentAlignment = Alignment.Center,
            ) {
                Text(retry, color = colors.accent, fontSize = 13.sp)
            }
        }
    }
}
