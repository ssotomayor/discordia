package com.discordia.app.ui.call

import com.discordia.app.i18n.StringKey
import com.discordia.app.model.CallPhase
import com.discordia.app.model.MyVoice
import com.discordia.app.model.VoicePhase
import java.util.Locale
import kotlin.math.round

/** `Phase::label`. */
fun phaseLabel(phase: CallPhase): StringKey = when (phase) {
    CallPhase.Incoming -> StringKey("Incoming voice call")
    CallPhase.Switching -> StringKey("Leaving voice channel…")
    CallPhase.Ringing -> StringKey("Calling…")
    CallPhase.Connecting -> StringKey("Connecting…")
    CallPhase.Connected -> StringKey("Voice call connected")
    CallPhase.Reconnecting -> StringKey("Reconnecting…")
}

/** The line under the label; an incoming call warns when answering ends a guild call. */
fun phaseHint(phase: CallPhase, guildBusy: Boolean): StringKey = when (phase) {
    CallPhase.Incoming -> if (guildBusy) {
        StringKey("Accepting leaves your voice channel and stops its camera and screen share.")
    } else {
        StringKey("Your microphone stays off until you accept.")
    }
    CallPhase.Switching -> StringKey("Leaving your voice channel to answer this private call. Ending this call will not rejoin the channel.")
    CallPhase.Ringing -> StringKey("Waiting for an answer.")
    CallPhase.Connecting -> StringKey("Establishing a secure voice connection.")
    CallPhase.Connected -> StringKey("Only you and this contact can hear this call.")
    CallPhase.Reconnecting -> StringKey("Trying to restore your voice connection.")
}

enum class CallTone { Accent, Success, Warn }

fun statusTone(phase: CallPhase): CallTone = when (phase) {
    CallPhase.Connected -> CallTone.Success
    CallPhase.Reconnecting -> CallTone.Warn
    else -> CallTone.Accent
}

enum class CallControls { AnswerOrDecline, EndOnly, Full }

fun controlsFor(phase: CallPhase): CallControls = when (phase) {
    CallPhase.Incoming -> CallControls.AnswerOrDecline
    CallPhase.Switching -> CallControls.EndOnly
    else -> CallControls.Full
}

/** A call nobody answered yet is cancelled; any other is ended. */
fun hangUpLabel(phase: CallPhase): StringKey =
    if (phase == CallPhase.Ringing) StringKey("Cancel") else StringKey("End call")

/** The microphone and call volume rows wait until the call is ours to talk in. */
fun showsVolumes(phase: CallPhase): Boolean = phase != CallPhase.Incoming && phase != CallPhase.Switching

/** `guild_busy`: a guild call in progress, which answering a DM call would end. */
fun guildBusy(voice: MyVoice): Boolean =
    voice.channelId != null || voice.phase == VoicePhase.Connecting || voice.phase == VoicePhase.Connected

/** `CallButton`'s `unavailable`: one call at a time, and none over a guild call. */
fun callBlocked(inCall: Boolean, voice: MyVoice): Boolean = inCall || guildBusy(voice)

/** Elapsed since the call connected: `m:ss`, or `h:mm:ss` past the hour. */
fun elapsed(sinceMillis: Long, nowMillis: Long): String {
    val total = ((nowMillis - sinceMillis).coerceAtLeast(0L)) / 1000
    val hours = total / 3600
    val minutes = (total % 3600) / 60
    val seconds = total % 60
    return if (hours > 0) {
        String.format(Locale.ROOT, "%d:%02d:%02d", hours, minutes, seconds)
    } else {
        String.format(Locale.ROOT, "%d:%02d", minutes, seconds)
    }
}

const val MAX_CALL_VOLUME = 200
const val CALL_VOLUME_STEP = 5

/** The sliders move in fives from 0 to 200 percent. */
fun snapVolume(value: Float): Int =
    (round(value / CALL_VOLUME_STEP) * CALL_VOLUME_STEP).toInt().coerceIn(0, MAX_CALL_VOLUME)
