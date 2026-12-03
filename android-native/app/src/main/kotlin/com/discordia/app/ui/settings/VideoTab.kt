package com.discordia.app.ui.settings

import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import com.discordia.app.core.Core
import com.discordia.app.i18n.t
import com.discordia.app.model.CameraDevice
import com.discordia.app.theme.Ember
import com.discordia.app.ui.components.TouchTarget

/** The Video tab: the camera, the screen share preset Android offers, and adaptive quality. Cameras refresh on entry. */
@Composable
fun VideoTab(core: Core) {
    val settings by core.settings.collectAsStateWithLifecycle()
    val cameras by core.cameras.collectAsStateWithLifecycle()
    LaunchedEffect(Unit) { core.refreshCameras() }
    SettingsHeading(t("Video and screen"))
    SettingsBlurb(t("Your camera, and the shape of what you share."))
    CameraChoice(core, cameras, settings.cameraDeviceId)
    ScreenShare(core, settings.screenshareQuality, settings.screenshareAudio)
    CheckRow(t("Adaptive quality for viewers"), settings.screenshareAdaptiveQuality, core::setScreenshareAdaptiveQuality, Modifier.padding(top = 8.dp), size = 12f)
    SettingsNote(t("Send an additional quality for slower connections. Uses more upload bandwidth and encoding resources. Applies to the next screen share."), size = 10f)
}

@Composable
private fun CameraChoice(core: Core, cameras: List<CameraDevice>, selected: String?) {
    val colors = Ember.colors
    val options = mutableListOf<Pair<String?, String>>(null to t("System default"))
    if (selected != null && cameras.none { it.id == selected }) options += selected to t("{0} (unavailable)", selected)
    cameras.forEachIndexed { index, camera ->
        options += camera.id to camera.label.ifEmpty { t("Camera {0}", (index + 1).toString()) }
    }
    Column(Modifier.padding(bottom = 8.dp)) {
        FieldCaption(t("Camera"))
        SelectField(t("Camera"), options.firstOrNull { it.first == selected }?.second ?: t("System default"), options, core::setCamera)
        if (cameras.isNotEmpty() && cameras.all { it.label.isEmpty() }) {
            SettingsNote(t("Turn your camera on once to see device names."), size = 10f)
        }
        Box(
            Modifier
                .padding(top = 4.dp)
                .heightIn(min = TouchTarget)
                .clickable(role = Role.Button, onClick = core::refreshCameras),
            contentAlignment = Alignment.CenterStart,
        ) {
            Text(t("Refresh cameras"), color = colors.accent, fontSize = 12.sp)
        }
    }
}

@Composable
private fun ScreenShare(core: Core, saved: String, audio: Boolean) {
    val quality = qualityForPlatform(saved)
    val options = ANDROID_SCREEN_PRESETS.map { it.id to t(it.label) }
    val preset = ANDROID_SCREEN_PRESETS.firstOrNull { it.id == quality }
    Column(Modifier.padding(bottom = 8.dp)) {
        FieldCaption(t("Screen share"))
        SelectField(t("Screen share"), options.firstOrNull { it.first == quality }?.second.orEmpty(), options, core::setScreenshareQuality)
        preset?.let { SettingsNote(t(it.hint), size = 10f) }
        CheckRow(t("Share computer sound"), audio, core::setScreenshareAudio, size = 11f)
    }
}
