package com.discordia.app.platform

import android.annotation.SuppressLint
import android.media.AudioDeviceInfo

/** Where a call's audio goes: a headset the person put on, else the speaker; never the earpiece (#445). */
object CallRoute {
    // A type newer than the device is never reported by it, so listing it costs nothing there.
    @SuppressLint("InlinedApi")
    private val preference = listOf(
        AudioDeviceInfo.TYPE_BLE_HEADSET,
        AudioDeviceInfo.TYPE_BLUETOOTH_SCO,
        AudioDeviceInfo.TYPE_HEARING_AID,
        AudioDeviceInfo.TYPE_WIRED_HEADSET,
        AudioDeviceInfo.TYPE_USB_HEADSET,
        AudioDeviceInfo.TYPE_WIRED_HEADPHONES,
        AudioDeviceInfo.TYPE_BUILTIN_SPEAKER,
    )

    /** The device type to route to among [available], or null when none of them will do. */
    fun pick(available: Collection<Int>): Int? = preference.firstOrNull { it in available }
}
