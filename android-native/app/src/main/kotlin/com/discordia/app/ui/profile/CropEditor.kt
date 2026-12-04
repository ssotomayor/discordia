package com.discordia.app.ui.profile

import com.discordia.app.ui.components.CoversChrome
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.gestures.detectDragGestures
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.requiredSize
import androidx.compose.foundation.layout.safeDrawing
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.layout.windowInsetsPadding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Slider
import androidx.compose.material3.SliderDefaults
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.alpha
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.semantics.stateDescription
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.em
import androidx.compose.ui.unit.sp
import com.discordia.app.core.Core
import com.discordia.app.i18n.LocalI18n
import com.discordia.app.i18n.t
import com.discordia.app.media.PictureSource
import com.discordia.app.model.CropRect
import com.discordia.app.model.CropShape
import com.discordia.app.model.CropSource
import com.discordia.app.model.CroppedImage
import com.discordia.app.nav.BackEntry
import com.discordia.app.nav.BackPriority
import com.discordia.app.theme.Ember
import com.discordia.app.ui.components.Picture
import com.discordia.app.ui.components.TouchTarget
import kotlinx.coroutines.launch

/** Where the editor's load stands. */
private sealed interface CropLoad {
    data object Loading : CropLoad
    data class Ready(val source: CropSource) : CropLoad
    data class Failed(val message: String) : CropLoad
}

/**
 * `image_editor::ImageEditor` for the picture at [path]: drag to place it, the slider to zoom, and
 * the core crops and encodes. [originalBytes] offers "Use as is" for a sticker whose file is within
 * [originalLimit] and already small enough.
 */
@Composable
fun CropEditor(
    core: Core,
    path: String,
    shape: CropShape,
    onCancel: () -> Unit,
    onApply: (CroppedImage) -> Unit,
    onOriginal: (() -> Unit)? = null,
    originalBytes: Long = 0,
    originalLimit: Long = 0,
) = CropEditorFor(core, path, shape, { core.cropImage(path, shape, it) }, onCancel, onApply, onOriginal, originalBytes, originalLimit)

/** The same editor for any output: [crop] turns the chosen rectangle into what [onApply] takes. */
@Composable
fun <T> CropEditorFor(
    core: Core,
    path: String,
    shape: CropShape,
    crop: suspend (CropRect) -> Result<T>,
    onCancel: () -> Unit,
    onApply: (T) -> Unit,
    onOriginal: (() -> Unit)? = null,
    originalBytes: Long = 0,
    originalLimit: Long = 0,
) {
    CoversChrome()
    val colors = Ember.colors
    var load by remember(path, shape) { mutableStateOf<CropLoad>(CropLoad.Loading) }
    LaunchedEffect(path, shape) {
        load = core.cropSource(path, shape).fold({ CropLoad.Ready(it) }, { CropLoad.Failed(it.message.orEmpty()) })
    }
    BackEntry(BackPriority.OVERLAY, onBack = onCancel)
    Box(
        Modifier
            .fillMaxSize()
            .background(Color.Black.copy(alpha = 0.6f))
            .clickable(interactionSource = remember { MutableInteractionSource() }, indication = null, onClickLabel = t("Cancel"), onClick = onCancel)
            .windowInsetsPadding(WindowInsets.safeDrawing)
            .padding(16.dp),
        contentAlignment = Alignment.Center,
    ) {
        when (val state = load) {
            CropLoad.Loading -> Text(t("Loading image…"), color = colors.textDim, fontSize = 12.sp)
            is CropLoad.Failed -> Card {
                Text(LocalI18n.current.message(state.message), color = colors.textDim, fontSize = 12.sp)
                Box(Modifier.heightIn(min = TouchTarget).clickable(role = Role.Button, onClick = onCancel), contentAlignment = Alignment.CenterStart) {
                    Text(t("Cancel"), color = colors.accent, fontSize = 12.sp)
                }
            }
            is CropLoad.Ready -> Card {
                Positioner(path, shape, state.source, crop, onCancel, onApply, onOriginal?.takeIf { offersOriginal(shape, state.source, originalBytes, originalLimit) })
            }
        }
    }
}

@Composable
private fun Card(content: @Composable () -> Unit) {
    val colors = Ember.colors
    val shape = RoundedCornerShape(8.dp)
    Column(
        Modifier
            .clip(shape)
            .background(colors.panelSolid)
            .border(1.dp, colors.border, shape)
            .clickable(interactionSource = remember { MutableInteractionSource() }, indication = null) {}
            .verticalScroll(rememberScrollState())
            .padding(16.dp),
    ) { content() }
}

@Composable
private fun <T> Positioner(
    path: String,
    shape: CropShape,
    source: CropSource,
    crop: suspend (CropRect) -> Result<T>,
    onCancel: () -> Unit,
    onApply: (T) -> Unit,
    onOriginal: (() -> Unit)?,
) {
    val colors = Ember.colors
    val scope = rememberCoroutineScope()
    var working by remember { mutableStateOf(false) }
    var error by remember { mutableStateOf<String?>(null) }
    BoxWithConstraints(Modifier.widthIn(max = shape.previewWidth().dp + 2.dp)) {
        val frame = frameSize(shape, maxWidth.value.toDouble())
        val least = leastZoom(shape, frame, source)
        val most = maxOf(least, mostZoom(frame, source))
        var zoom by rememberSaveable(path, shape) { mutableStateOf(least) }
        var dx by rememberSaveable(path, shape) { mutableStateOf(0.0) }
        var dy by rememberSaveable(path, shape) { mutableStateOf(0.0) }
        val view = clampView(CropView(zoom, dx, dy), shape, frame, source)
        val current by rememberUpdatedState(view)
        val density = LocalDensity.current
        Column {
            Text(t("Position your image").uppercase(), color = colors.textMuted, fontSize = 10.sp, fontWeight = FontWeight.SemiBold, letterSpacing = 0.05.em, modifier = Modifier.padding(bottom = 8.dp))
            val placeLabel = t("Drag the image to reposition it.")
            Box(
                Modifier
                    .align(Alignment.CenterHorizontally)
                    .size(frame.first.dp, frame.second.dp)
                    .clip(RoundedCornerShape(6.dp))
                    .background(colors.bg2)
                    .border(1.dp, colors.border, RoundedCornerShape(6.dp))
                    .semantics { contentDescription = placeLabel }
                    .pointerInput(source, frame) {
                        detectDragGestures { change, drag ->
                            change.consume()
                            val moved = clampView(
                                current.copy(dx = current.dx + drag.x / density.density, dy = current.dy + drag.y / density.density),
                                shape,
                                frame,
                                source,
                            )
                            dx = moved.dx
                            dy = moved.dy
                        }
                    },
                contentAlignment = Alignment.Center,
            ) {
                Picture(
                    PictureSource.Local(path),
                    null,
                    Modifier
                        .offset(view.dx.dp, view.dy.dp)
                        .requiredSize((source.width * view.zoom).dp, (source.height * view.zoom).dp),
                    contentScale = ContentScale.FillBounds,
                )
            }
            val zoomLabel = t("Zoom")
            val percent = zoomPercent(view.zoom, least, most)
            Row(Modifier.padding(top = 12.dp), verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                Text(zoomLabel, color = colors.textDim, fontSize = 10.sp)
                Slider(
                    value = percent.toFloat(),
                    onValueChange = { zoom = zoomAt(it, least, most) },
                    valueRange = 0f..100f,
                    colors = SliderDefaults.colors(thumbColor = colors.accent, activeTrackColor = colors.accent, inactiveTrackColor = colors.border),
                    modifier = Modifier.weight(1f).heightIn(min = TouchTarget).semantics {
                        contentDescription = zoomLabel
                        stateDescription = "$percent%"
                    },
                )
            }
            Text(placeLabel, color = colors.textDim, fontSize = 10.sp, modifier = Modifier.padding(top = 4.dp))
            if (source.animated) {
                Text(t("GIFs keep their animation; resolution adjusts to fit the 2 MiB limit."), color = colors.textDim, fontSize = 10.sp, modifier = Modifier.padding(top = 4.dp))
            }
            error?.let { Text(LocalI18n.current.message(it), color = colors.textDim, fontSize = 12.sp, modifier = Modifier.padding(top = 4.dp)) }
            Row(Modifier.fillMaxWidth().padding(top = 12.dp), horizontalArrangement = Arrangement.spacedBy(8.dp, Alignment.End)) {
                EditorButton(t("Cancel"), colors.textMuted, enabled = true, onClick = onCancel)
                onOriginal?.let { EditorButton(t("Use as is"), colors.textMuted, enabled = !working, onClick = it) }
                EditorButton(if (working) t("Working…") else t("Use image"), colors.accent, enabled = !working) {
                    working = true
                    error = null
                    scope.launch {
                        crop(cropRect(current, frame, source))
                            .onSuccess(onApply)
                            .onFailure { error = it.message }
                        working = false
                    }
                }
            }
        }
    }
}

@Composable
private fun EditorButton(text: String, color: Color, enabled: Boolean, onClick: () -> Unit) {
    val colors = Ember.colors
    val shape = RoundedCornerShape(4.dp)
    Box(
        Modifier
            .heightIn(min = TouchTarget)
            .alpha(if (enabled) 1f else 0.5f)
            .clickable(enabled = enabled, role = Role.Button, onClick = onClick),
        contentAlignment = Alignment.Center,
    ) {
        Text(
            text.uppercase(),
            color = color,
            fontSize = 10.sp,
            letterSpacing = 0.05.em,
            modifier = Modifier.border(1.dp, colors.border, shape).padding(horizontal = 12.dp, vertical = 6.dp),
        )
    }
}
