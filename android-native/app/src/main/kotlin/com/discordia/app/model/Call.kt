package com.discordia.app.model

import androidx.compose.runtime.Immutable

/** `dm_call::Phase`. */
enum class CallPhase { Incoming, Switching, Ringing, Connecting, Connected, Reconnecting }

/**
 * The FFI's `DmCall`: [sinceMillis] is when it first connected. [peerVolume] and [peerMuted] are
 * `user_volumes`/`user_muted` for the peer, which the panel's call-volume row draws.
 */
@Immutable
data class DmCall(
    val callId: String,
    val peer: String,
    val peerName: String,
    val phase: CallPhase,
    val sinceMillis: Long?,
    val microphoneError: String?,
    val peerVolume: Int = 100,
    val peerMuted: Boolean = false,
    val peerAvatar: String? = null,
)
