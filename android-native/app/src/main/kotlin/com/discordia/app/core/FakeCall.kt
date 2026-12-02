package com.discordia.app.core

import com.discordia.app.model.CallPhase
import com.discordia.app.model.DmCall
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Job
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.flow.update
import kotlinx.coroutines.launch

/**
 * [FakeCore]'s DM call, scripted: an outgoing one rings, connects and drops briefly; an incoming one
 * arrives a while after signing in and is missed if nobody answers within the ring.
 */
internal class FakeCall(
    private val scope: CoroutineScope,
    private val nameOf: (String) -> String,
    private val avatarOf: (String) -> String?,
    private val onBusy: (Boolean) -> Unit,
) {
    private val flow = MutableStateFlow<DmCall?>(null)
    val call: StateFlow<DmCall?> = flow.asStateFlow()

    private val micFlow = MutableStateFlow(100)
    val micVolume: StateFlow<Int> = micFlow.asStateFlow()

    private var job: Job? = null
    private var calls = 0

    /** The incoming call, once, [after] signing in. */
    fun scheduleIncoming(peer: String, after: Long) {
        scope.launch {
            delay(after)
            if (flow.value != null) return@launch
            place(peer, CallPhase.Incoming)
            script {
                delay(RING)
                if (flow.value?.phase == CallPhase.Incoming) end()
            }
        }
    }

    fun start(peer: String) {
        if (flow.value != null) return
        place(peer, CallPhase.Ringing)
        script {
            delay(ANSWER)
            connect()
        }
    }

    fun accept() {
        if (flow.value?.phase != CallPhase.Incoming) return
        flow.update { it?.copy(phase = CallPhase.Connecting) }
        script { connect() }
    }

    fun end() {
        job?.cancel()
        flow.value = null
        onBusy(false)
    }

    fun setMic(percent: Int) {
        micFlow.value = percent.coerceIn(0, 200)
    }

    fun setPeerVolume(pubkey: String, percent: Int) = flow.update { call ->
        if (call == null || call.peer != pubkey) call else call.copy(peerVolume = percent, peerMuted = call.peerMuted && percent == 0)
    }

    fun setPeerMuted(pubkey: String, muted: Boolean) = flow.update { call ->
        if (call == null || call.peer != pubkey) call else call.copy(peerMuted = muted)
    }

    private fun place(peer: String, phase: CallPhase) {
        flow.value = DmCall(
            callId = "call-${calls++}",
            peer = peer,
            peerName = nameOf(peer),
            phase = phase,
            sinceMillis = null,
            microphoneError = null,
            peerAvatar = avatarOf(peer),
        )
        onBusy(true)
    }

    private suspend fun connect() {
        flow.update { it?.copy(phase = CallPhase.Connecting) }
        delay(CONNECT)
        flow.update { it?.copy(phase = CallPhase.Connected, sinceMillis = System.currentTimeMillis()) }
        delay(STEADY)
        flow.update { it?.copy(phase = CallPhase.Reconnecting, microphoneError = "the audio device was disconnected") }
        delay(CONNECT)
        flow.update { it?.copy(phase = CallPhase.Connected, microphoneError = null) }
    }

    private fun script(block: suspend () -> Unit) {
        job?.cancel()
        job = scope.launch { block() }
    }

    private companion object {
        const val RING = 45_000L
        const val ANSWER = 3_000L
        const val CONNECT = 1_500L
        const val STEADY = 20_000L
    }
}
