package com.discordia.app.ui.call

import androidx.lifecycle.ViewModel
import androidx.lifecycle.viewModelScope
import com.discordia.app.core.AppPermission
import com.discordia.app.core.Core
import com.discordia.app.core.Platform
import com.discordia.app.model.DmCall
import com.discordia.app.model.MyVoice
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.launch

/** `CallPanel` and `CallButton`'s commands. The microphone is asked for on use, as Android expects. */
class CallViewModel(private val core: Core, private val platform: Platform) : ViewModel() {
    val call: StateFlow<DmCall?> = core.dmCall
    val voice: StateFlow<MyVoice> = core.myVoice
    val micVolume: StateFlow<Int> = core.micVolume

    // A refusal still places the call: the core reports the microphone error on the panel, as it does on desktop.
    fun start(peer: String) = withMicrophone { core.startCall(peer) }

    fun accept() = withMicrophone { core.acceptCall() }

    fun decline() = core.declineCall()

    fun end() = core.endCall()

    fun toggleMute() = core.toggleMute()

    fun toggleDeafen() = core.toggleDeafen()

    fun setMicVolume(percent: Int) = core.setMicVolume(percent)

    fun setPeerVolume(peer: String, percent: Int) = core.setUserVolume(peer, percent)

    fun setPeerMuted(peer: String, muted: Boolean) = core.setUserMuted(peer, muted)

    private fun withMicrophone(then: () -> Unit) {
        viewModelScope.launch {
            if (!platform.permissionGranted(AppPermission.Microphone)) {
                runCatching { platform.requestPermission(AppPermission.Microphone) }
            }
            then()
        }
    }
}
