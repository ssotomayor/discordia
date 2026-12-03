package com.discordia.app.ui.voice

import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.compose.ui.geometry.Offset
import androidx.lifecycle.SavedStateHandle
import androidx.lifecycle.ViewModel
import androidx.lifecycle.viewModelScope
import com.discordia.app.core.AppPermission
import com.discordia.app.core.Core
import com.discordia.app.core.Platform
import com.discordia.app.ui.media.InlineView
import com.discordia.app.ui.media.normalizedCameraFps
import com.discordia.app.ui.media.normalizedCameraHeight
import com.discordia.app.ui.media.sameCall
import com.discordia.app.ui.settings.qualityForPlatform
import kotlinx.coroutines.launch

/** The voice panel's, the strip's and the soundboard's commands, with the permission each needs asked on use. */
class VoiceViewModel(
    val core: Core,
    private val platform: Platform,
    private val saved: SavedStateHandle,
) : ViewModel() {

    /** A refusal the core never hears of, shown as its toast is. */
    var notice by mutableStateOf<String?>(null)
        private set

    var streamView by mutableStateOf(restoreInline())
        private set

    var soundboardAdjusting by mutableStateOf(saved.get<Boolean>(ADJUSTING) == true)
        private set

    var lastPlay by mutableStateOf<Long?>(null)
        private set

    // A refusal still joins: the core reports the microphone error in the panel, as `prepare_voice` does.
    fun join(channelId: String) = withPermission(AppPermission.Microphone) { core.joinVoice(channelId) }

    /** A refusal is the card's toast ("This invitation has expired.", …), shown as [notice]. */
    fun followInvite(messageId: String) {
        viewModelScope.launch {
            ensure(AppPermission.Microphone)
            core.followVoiceInvite(messageId).onFailure { notice = it.message }
        }
    }

    fun dismissNotice() {
        notice = null
    }

    /** Stopping goes straight to the core; starting asks Android's consent first, which is the picker. */
    fun toggleShare(sharing: Boolean) {
        val settings = core.settings.value
        val preset = qualityForPlatform(settings.screenshareQuality)
        if (sharing) {
            core.toggleScreenShare(preset, settings.screenshareAudio)
            return
        }
        val call = core.myVoice.value.channelId ?: return
        viewModelScope.launch {
            val granted = try {
                platform.requestScreenCapture()
            } catch (error: Exception) {
                notice = "Couldn't share your screen: ${error.message}"
                return@launch
            }
            if (!granted) {
                notice = "Couldn't share your screen: Screen sharing was refused."
                return@launch
            }
            if (sameCall(call, core.myVoice.value.channelId)) core.toggleScreenShare(preset, settings.screenshareAudio)
        }
    }

    // The permission prompt can outlive the dialog; a preview it no longer wants must not open the camera.
    private var previewRequest = 0

    fun startPreview(deviceId: String?, height: Int, fps: Int) {
        val request = ++previewRequest
        viewModelScope.launch {
            ensure(AppPermission.Camera)
            if (request == previewRequest) core.startCameraPreview(deviceId, height, fps)
        }
    }

    fun stopPreview() {
        previewRequest++
        core.stopCameraPreview()
    }

    /** "Start camera": the preview lets go of the device, then the choice is saved and the camera starts. */
    fun startCamera(openedFor: String, deviceId: String?, height: Int, fps: Int) {
        stopPreview()
        if (!sameCall(openedFor, core.myVoice.value.channelId)) return
        core.setCamera(deviceId)
        core.setCameraQuality(normalizedCameraHeight(height), normalizedCameraFps(fps))
        core.toggleCamera()
    }

    fun showInline(next: InlineView) {
        streamView = next
        saved[INLINE] = when (next) {
            InlineView.Mosaic -> null
            is InlineView.Focused -> arrayListOf("focused", next.sharer)
            is InlineView.Fullscreen -> arrayListOf("fullscreen", next.sharer)
        }
    }

    /** Where the soundboard button is, in root coordinates; not kept, so a recreated popover opens over the panel. */
    var soundboardAnchor by mutableStateOf<Offset?>(null)

    fun pressSoundboard(open: Boolean, volumePress: Boolean, anchor: Offset?) {
        soundboardAnchor = anchor
        val next = soundboardOpenAfter(open, soundboardAdjusting, volumePress)
        setAdjusting(volumePress)
        if (next != open) core.toggleSoundboard()
    }

    fun setAdjusting(adjusting: Boolean) {
        soundboardAdjusting = adjusting
        saved[ADJUSTING] = adjusting
    }

    fun play(soundId: String, nowMillis: Long) {
        if (coolingDown(lastPlay, nowMillis)) return
        lastPlay = nowMillis
        core.playSound(soundId)
    }

    private fun withPermission(permission: AppPermission, then: () -> Unit) {
        viewModelScope.launch {
            ensure(permission)
            then()
        }
    }

    private suspend fun ensure(permission: AppPermission) {
        if (!platform.permissionGranted(permission)) runCatching { platform.requestPermission(permission) }
    }

    private fun restoreInline(): InlineView {
        val parts = saved.get<ArrayList<String>>(INLINE) ?: return InlineView.Mosaic
        val sharer = parts.getOrNull(1) ?: return InlineView.Mosaic
        return when (parts[0]) {
            "focused" -> InlineView.Focused(sharer)
            "fullscreen" -> InlineView.Fullscreen(sharer)
            else -> InlineView.Mosaic
        }
    }

    private companion object {
        const val INLINE = "inline"
        const val ADJUSTING = "soundboardAdjusting"
    }
}
