package com.discordia.app.platform

import android.content.Context
import android.media.AudioAttributes
import android.media.AudioDeviceCallback
import android.media.AudioDeviceInfo
import android.media.AudioFocusRequest
import android.media.AudioManager
import android.os.Build
import android.os.Handler
import android.os.Looper
import android.util.Log
import com.discordia.app.core.PlatformEvents

/**
 * A call's hold on Android's audio, from when it takes the microphone until it lets go (#445):
 * focus, communication mode and the route, which the core's streams follow because they open as
 * voice communication while a call is held. A transient loss (a phone call, an alarm) silences the
 * call without touching the person's own mute; everything is on the main thread.
 */
class CallAudio(context: Context, private val events: () -> PlatformEvents) {
    private val audio = context.getSystemService(AudioManager::class.java)
    private val handler = Handler(Looper.getMainLooper())
    private var focus: AudioFocusRequest? = null
    private var previousMode = AudioManager.MODE_NORMAL
    private var interrupted = false
    private var sco = false
    private val devices = object : AudioDeviceCallback() {
        override fun onAudioDevicesAdded(added: Array<out AudioDeviceInfo>) = route()
        override fun onAudioDevicesRemoved(removed: Array<out AudioDeviceInfo>) = route()
    }

    fun start() {
        val attributes = AudioAttributes.Builder()
            .setUsage(AudioAttributes.USAGE_VOICE_COMMUNICATION)
            .setContentType(AudioAttributes.CONTENT_TYPE_SPEECH)
            .build()
        // Delayed, not refused: a call started during a phone call waits for it to end.
        val request = AudioFocusRequest.Builder(AudioManager.AUDIOFOCUS_GAIN)
            .setAudioAttributes(attributes)
            .setAcceptsDelayedFocusGain(true)
            .setOnAudioFocusChangeListener({ change -> onFocus(change) }, handler)
            .build()
        focus = request
        if (audio.requestAudioFocus(request) != AudioManager.AUDIOFOCUS_REQUEST_GRANTED) interrupt(true)
        previousMode = audio.mode
        audio.mode = AudioManager.MODE_IN_COMMUNICATION
        audio.registerAudioDeviceCallback(devices, handler)
        route()
    }

    fun stop() {
        audio.unregisterAudioDeviceCallback(devices)
        clearRoute()
        audio.mode = previousMode
        focus?.let { audio.abandonAudioFocusRequest(it) }
        focus = null
        interrupt(false)
    }

    private fun onFocus(change: Int) {
        when (change) {
            AudioManager.AUDIOFOCUS_LOSS_TRANSIENT -> interrupt(true)
            AudioManager.AUDIOFOCUS_GAIN -> interrupt(false)
            // A permanent loss or a duck: the person chose the other audio, and the call carries on.
        }
    }

    private fun interrupt(on: Boolean) {
        if (on == interrupted) return
        interrupted = on
        try {
            events().onAudioInterrupted(on)
        } catch (error: Exception) {
            Log.w(TAG, "Could not tell the core about the call's audio focus", error)
        }
    }

    private fun route() {
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.S) {
            val available = audio.availableCommunicationDevices
            val pick = CallRoute.pick(available.map { it.type }) ?: return
            val device = available.first { it.type == pick }
            if (audio.communicationDevice?.id != device.id && !audio.setCommunicationDevice(device)) {
                Log.w(TAG, "Android refused the call route ${device.type}")
            }
        } else {
            legacyRoute()
        }
    }

    @Suppress("DEPRECATION")
    private fun legacyRoute() {
        when (CallRoute.pick(audio.getDevices(AudioManager.GET_DEVICES_OUTPUTS).map { it.type })) {
            AudioDeviceInfo.TYPE_BLUETOOTH_SCO -> {
                if (!sco) {
                    audio.startBluetoothSco()
                    sco = true
                }
                audio.isBluetoothScoOn = true
                audio.isSpeakerphoneOn = false
            }
            AudioDeviceInfo.TYPE_BUILTIN_SPEAKER, null -> {
                stopSco()
                audio.isSpeakerphoneOn = true
            }
            else -> {
                stopSco()
                audio.isSpeakerphoneOn = false
            }
        }
    }

    @Suppress("DEPRECATION")
    private fun stopSco() {
        if (!sco) return
        audio.isBluetoothScoOn = false
        audio.stopBluetoothSco()
        sco = false
    }

    @Suppress("DEPRECATION")
    private fun clearRoute() {
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.S) {
            audio.clearCommunicationDevice()
        } else {
            stopSco()
            audio.isSpeakerphoneOn = false
        }
    }

    private companion object {
        const val TAG = "DiscordiaCallAudio"
    }
}
