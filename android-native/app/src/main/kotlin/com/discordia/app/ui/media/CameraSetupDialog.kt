package com.discordia.app.ui.media

import android.graphics.BitmapFactory
import androidx.compose.foundation.Image
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.aspectRatio
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.alpha
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.ImageBitmap
import androidx.compose.ui.graphics.asImageBitmap
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.semantics.LiveRegionMode
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.liveRegion
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import com.discordia.app.i18n.LocalI18n
import com.discordia.app.i18n.t
import com.discordia.app.model.CameraPreview
import com.discordia.app.theme.Ember
import com.discordia.app.ui.components.DxIcons
import com.discordia.app.ui.components.IconAction
import com.discordia.app.ui.components.ModalButton
import com.discordia.app.ui.components.ModalCard
import com.discordia.app.ui.components.ModalFooter
import com.discordia.app.ui.components.ModalHeading
import com.discordia.app.ui.settings.FieldCaption
import com.discordia.app.ui.settings.SelectField
import com.discordia.app.ui.voice.VoiceViewModel
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext

/**
 * `CameraSetupDialog`, opened by the camera button for the call it was pressed in: the device,
 * the resolution and rate, and a preview only I see. Start saves the choice and starts the camera.
 */
@Composable
fun CameraSetupDialog(vm: VoiceViewModel, openedFor: String, onClose: () -> Unit) {
    val colors = Ember.colors
    val core = vm.core
    val settings by core.settings.collectAsStateWithLifecycle()
    val cameras by core.cameras.collectAsStateWithLifecycle()
    val preview by core.cameraPreview.collectAsStateWithLifecycle()
    var device by rememberSaveable { mutableStateOf(settings.cameraDeviceId?.takeIf { id -> cameras.isEmpty() || cameras.any { it.id == id } }) }
    var height by rememberSaveable { mutableStateOf(normalizedCameraHeight(settings.cameraHeight)) }
    var fps by rememberSaveable { mutableStateOf(normalizedCameraFps(settings.cameraFps)) }
    var submitting by rememberSaveable { mutableStateOf(false) }
    LaunchedEffect(Unit) { core.refreshCameras() }
    LaunchedEffect(device, height, fps) { vm.startPreview(device, height, fps) }
    DisposableEffect(Unit) { onDispose { vm.stopPreview() } }
    val ready = preview?.let { it.image != null && it.error == null } == true
    val mirror = (cameras.firstOrNull { it.id == device } ?: cameras.firstOrNull())?.label == "Front camera"
    val close = {
        vm.stopPreview()
        onClose()
    }
    ModalCard(onDismiss = close, maxWidth = 608.dp) {
        ModalHeading(t("Set up your camera")) {
            IconAction(DxIcons.Close, t("Close camera setup"), close, tint = colors.textDim, iconSize = 16.dp)
        }
        Column(
            Modifier.weight(1f, fill = false).verticalScroll(rememberScrollState()).padding(12.dp),
            verticalArrangement = Arrangement.spacedBy(12.dp),
        ) {
            PreviewFrame(preview, ready, mirror)
            Text(t("Only you can see this preview."), color = colors.textMuted, fontSize = 12.sp)
            Column {
                FieldCaption(t("Camera"))
                val options = listOf<Pair<String?, String>>(null to t("Default camera")) + cameras.map { it.id to it.label }
                SelectField(t("Camera"), options.firstOrNull { it.first == device }?.second ?: t("Default camera"), options, { device = it }, enabled = !submitting)
            }
            Row(horizontalArrangement = Arrangement.spacedBy(12.dp)) {
                Column(Modifier.weight(1f)) {
                    FieldCaption(t("Resolution"))
                    val options = CAMERA_HEIGHTS.map { it to t("{0}p", it.toString()) }
                    SelectField(t("Resolution"), t("{0}p", height.toString()), options, { height = it }, enabled = !submitting)
                }
                Column(Modifier.weight(1f)) {
                    FieldCaption(t("Frames per second"))
                    val options = CAMERA_RATES.map { it to t("{0} FPS", it.toString()) }
                    SelectField(t("Frames per second"), t("{0} FPS", fps.toString()), options, { fps = it }, enabled = !submitting)
                }
            }
            Text(t("Bitrate adjusts automatically. Your camera may use the nearest supported resolution and FPS."), color = colors.textMuted, fontSize = 12.sp)
            val width = preview?.width
            val tall = preview?.height
            if (width != null && tall != null) {
                Text(t("Preview capture: {0} × {1}", width.toString(), tall.toString()), color = colors.textMuted, fontSize = 12.sp)
            }
            preview?.error?.let {
                Text(LocalI18n.current.message(it), color = colors.accent, fontSize = 12.sp, modifier = Modifier.semantics { liveRegion = LiveRegionMode.Polite })
            }
        }
        ModalFooter {
            ModalButton(t("Cancel"), colors.textMuted, outlined = false, onClick = close)
            StartButton(
                if (submitting) t("Starting…") else t("Start camera"),
                enabled = ready && !submitting,
            ) {
                submitting = true
                vm.startCamera(openedFor, device, height, fps)
                onClose()
            }
        }
    }
}

@Composable
private fun PreviewFrame(preview: CameraPreview?, ready: Boolean, mirror: Boolean) {
    val colors = Ember.colors
    val bytes = preview?.image
    var bitmap by remember { mutableStateOf<ImageBitmap?>(null) }
    LaunchedEffect(bytes) {
        bitmap = bytes?.let { data ->
            withContext(Dispatchers.Default) { BitmapFactory.decodeByteArray(data, 0, data.size)?.asImageBitmap() }
        }
    }
    Box(
        Modifier.fillMaxWidth().aspectRatio(16f / 9f).clip(RoundedCornerShape(8.dp)).background(Color.Black),
        contentAlignment = Alignment.Center,
    ) {
        val image = bitmap
        if (image != null && bytes != null) {
            Image(
                image,
                contentDescription = t("Local camera preview"),
                contentScale = ContentScale.Fit,
                modifier = Modifier.fillMaxSize().graphicsLayer { scaleX = if (mirror) -1f else 1f },
            )
        }
        if (!ready) {
            Text(
                if (preview?.error != null) t("Preview unavailable") else t("Opening camera…"),
                color = colors.textMuted,
                fontSize = 12.sp,
                modifier = Modifier.semantics { liveRegion = LiveRegionMode.Polite },
            )
        }
    }
}

@Composable
private fun StartButton(label: String, enabled: Boolean, onClick: () -> Unit) {
    val colors = Ember.colors
    val shape = RoundedCornerShape(4.dp)
    Box(
        Modifier.heightIn(min = 48.dp).clickable(enabled = enabled, role = Role.Button, onClick = onClick),
        contentAlignment = Alignment.Center,
    ) {
        Text(
            label,
            color = colors.text,
            fontSize = 14.sp,
            modifier = Modifier
                .alpha(if (enabled) 1f else 0.5f)
                .clip(shape)
                .background(colors.accentSoft)
                .border(1.dp, colors.accent, shape)
                .padding(horizontal = 12.dp, vertical = 8.dp),
        )
    }
}
