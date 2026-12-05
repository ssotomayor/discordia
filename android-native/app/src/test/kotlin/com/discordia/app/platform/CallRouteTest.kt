package com.discordia.app.platform

import android.media.AudioDeviceInfo.TYPE_BLE_HEADSET
import android.media.AudioDeviceInfo.TYPE_BLUETOOTH_A2DP
import android.media.AudioDeviceInfo.TYPE_BLUETOOTH_SCO
import android.media.AudioDeviceInfo.TYPE_BUILTIN_EARPIECE
import android.media.AudioDeviceInfo.TYPE_BUILTIN_SPEAKER
import android.media.AudioDeviceInfo.TYPE_USB_HEADSET
import android.media.AudioDeviceInfo.TYPE_WIRED_HEADPHONES
import android.media.AudioDeviceInfo.TYPE_WIRED_HEADSET
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Test

class CallRouteTest {
    @Test
    fun aHeadsetTheyPutOnWinsAndTheEarpieceNever() {
        val phone = listOf(TYPE_BUILTIN_EARPIECE, TYPE_BUILTIN_SPEAKER)
        assertEquals("Alone, the call is on the speaker", TYPE_BUILTIN_SPEAKER, CallRoute.pick(phone))
        assertEquals(TYPE_WIRED_HEADSET, CallRoute.pick(phone + TYPE_WIRED_HEADSET))
        assertEquals(TYPE_WIRED_HEADPHONES, CallRoute.pick(phone + TYPE_WIRED_HEADPHONES))
        assertEquals(TYPE_USB_HEADSET, CallRoute.pick(phone + TYPE_USB_HEADSET))
        assertEquals(
            "Bluetooth beats a cable",
            TYPE_BLUETOOTH_SCO,
            CallRoute.pick(phone + TYPE_WIRED_HEADSET + TYPE_BLUETOOTH_SCO),
        )
        assertEquals(TYPE_BLE_HEADSET, CallRoute.pick(phone + TYPE_BLUETOOTH_SCO + TYPE_BLE_HEADSET))
        assertEquals(
            "A2DP alone carries no call audio",
            TYPE_BUILTIN_SPEAKER,
            CallRoute.pick(phone + TYPE_BLUETOOTH_A2DP),
        )
        assertNull("The earpiece alone is not a route", CallRoute.pick(listOf(TYPE_BUILTIN_EARPIECE)))
    }
}
