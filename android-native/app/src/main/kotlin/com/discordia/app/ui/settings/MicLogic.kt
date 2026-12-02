package com.discordia.app.ui.settings

import com.discordia.app.i18n.StringKey
import com.discordia.app.model.MicConfig
import com.discordia.app.model.MicProfile
import com.discordia.app.model.MicStatus
import com.discordia.app.model.MicTest
import com.discordia.app.model.MicTestMode
import java.util.Locale
import kotlin.math.log10
import kotlin.math.pow
import kotlin.math.roundToLong

/** `voice::METER_FLOOR_DB`. */
private const val METER_FLOOR_DB = -60.0

/** `peak_to_meter_pct`: a peak in thousandths, on a 60 dB scale. */
fun peakToMeterPct(peak: Int): Int {
    if (peak <= 0) return 0
    val db = 20.0 * log10(peak / 1000.0)
    return (((db - METER_FLOOR_DB) / -METER_FLOOR_DB) * 100.0).coerceIn(0.0, 100.0).toInt()
}

/** `meter_pct_to_peak`. */
fun meterPctToPeak(pct: Int): Int {
    val db = (pct.coerceIn(0, 100) / 100.0) * -METER_FLOOR_DB + METER_FLOOR_DB
    val amp = 10.0.pow(db / 20.0)
    return (amp * 1000.0).roundToLong().coerceIn(1, 1000).toInt()
}

/** `peak_to_db_label`. */
fun peakToDbLabel(peak: Int): String {
    if (peak <= 0) return "−∞"
    return String.format(Locale.ROOT, "%.0f dB", 20.0 * log10(peak / 1000.0))
}

/** `Profile::label`. */
fun MicProfile.label(): StringKey = when (this) {
    MicProfile.Natural -> StringKey("Natural")
    MicProfile.Balanced -> StringKey("Balanced")
    MicProfile.Noisy -> StringKey("Noisy environment")
    MicProfile.Custom -> StringKey("Custom")
}

/** `Profile::description`. */
fun MicProfile.description(): StringKey = when (this) {
    MicProfile.Natural -> StringKey("Keeps soft speech and music. Best in a quiet room or with an already processed microphone.")
    MicProfile.Balanced -> StringKey("Light noise reduction and a steady microphone level for everyday conversations.")
    MicProfile.Noisy -> StringKey("Stronger noise reduction for fans and keyboards. Adjust your microphone to preserve quiet words.")
    MicProfile.Custom -> StringKey("Keep your own sensitivity, volume and processing choices.")
}

/** A hand-made change leaves the preset (`slide`/`manual`). */
fun MicConfig.manual(): MicConfig = copy(profile = MicProfile.Custom)

/** "Listening with": headphones need no echo cancellation, speakers do. */
fun MicConfig.listeningWith(headphones: Boolean): MicConfig = copy(headphones = headphones, echo = !headphones).manual()

/** Voice detection rides on the gate, so turning it on opens the gate too. */
fun MicConfig.withVoiceDetection(on: Boolean): MicConfig = copy(voiceDetection = on, gate = gate || on).manual()

enum class MicTone { Neutral, Good, Warning }

/** `Status::title`. */
fun MicStatus.title(): StringKey = when (this) {
    MicStatus.Idle -> StringKey("Check your voice")
    MicStatus.Listening -> StringKey("Speak to check your microphone")
    MicStatus.Good -> StringKey("Good level")
    MicStatus.InputHigh, MicStatus.OutputHigh -> StringKey("Level too high")
    MicStatus.Muted -> StringKey("Microphone muted")
    MicStatus.Deafened -> StringKey("Call audio disabled")
    MicStatus.ZeroVolume -> StringKey("Microphone volume is zero")
    MicStatus.Unavailable -> StringKey("Audio device unavailable")
    MicStatus.AdjustmentFailed -> StringKey("Repeat microphone adjustment")
}

/** `Status::detail`. */
fun MicStatus.detail(): StringKey = when (this) {
    MicStatus.Idle -> StringKey("Start a local test to check your microphone level.")
    MicStatus.Listening -> StringKey("Silence is normal. Speak a sentence to see your level.")
    MicStatus.Good -> StringKey("Your microphone signal has a comfortable level.")
    MicStatus.InputHigh -> StringKey("Move away from the microphone or lower the device's input gain.")
    MicStatus.OutputHigh -> StringKey("Lower your microphone volume to leave room for louder words.")
    MicStatus.Muted -> StringKey("Your voice is muted in the call.")
    MicStatus.Deafened -> StringKey("You are neither hearing nor transmitting call audio.")
    MicStatus.ZeroVolume -> StringKey("Raise the microphone volume so your voice can be heard.")
    MicStatus.Unavailable -> StringKey("Check your audio devices and try again.")
    MicStatus.AdjustmentFailed -> StringKey("Your settings have not changed. Follow the instructions and try again.")
}

/** `Status::action`: the remedy's button, if there is one. */
fun MicStatus.action(): StringKey? = when (this) {
    MicStatus.InputHigh -> StringKey("Choose microphone")
    MicStatus.Unavailable -> StringKey("Check devices")
    MicStatus.OutputHigh, MicStatus.ZeroVolume -> StringKey("Adjust volume")
    MicStatus.Muted -> StringKey("Activate microphone")
    MicStatus.Deafened -> StringKey("Activate audio")
    else -> null
}

/** `Status::tone`. */
fun MicStatus.tone(): MicTone = when (this) {
    MicStatus.Good -> MicTone.Good
    MicStatus.InputHigh, MicStatus.OutputHigh, MicStatus.ZeroVolume, MicStatus.Unavailable, MicStatus.AdjustmentFailed -> MicTone.Warning
    else -> MicTone.Neutral
}

/** Where a status's remedy sends the person: the call's mute, or a control on this page. */
enum class MicRemedy { Unmute, Volume, Input }

fun MicStatus.remedy(): MicRemedy = when (this) {
    MicStatus.Muted, MicStatus.Deafened -> MicRemedy.Unmute
    MicStatus.ZeroVolume, MicStatus.OutputHigh -> MicRemedy.Volume
    else -> MicRemedy.Input
}

/** `calibration::{NORMAL_START, SOFT_START, QUIET_START, SECONDS}`, in milliseconds. */
const val CALIBRATION_NORMAL_MS = 1_500L
const val CALIBRATION_SOFT_MS = 7_500L
const val CALIBRATION_QUIET_MS = 13_500L
const val CALIBRATION_MS = 15_000L

/** The adjustment's elapsed time, held at its end. */
fun calibrationElapsed(elapsedMs: Long): Long = elapsedMs.coerceIn(0L, CALIBRATION_MS)

/** `instruction`: what to do at [elapsedMs] into the recording. */
fun calibrationInstruction(elapsedMs: Long): StringKey {
    val at = calibrationElapsed(elapsedMs)
    return when {
        at < CALIBRATION_NORMAL_MS -> StringKey("Stay quiet while we measure the room.")
        at < CALIBRATION_SOFT_MS -> StringKey("Read the text in your normal voice.")
        at < CALIBRATION_QUIET_MS -> StringKey("Read the same text softly, without whispering or moving away from the microphone.")
        else -> StringKey("Stay quiet again.")
    }
}

/** The sentence to read is shown until the last quiet stretch. */
fun showsCalibrationText(elapsedMs: Long): Boolean = calibrationElapsed(elapsedMs) < CALIBRATION_QUIET_MS

/** Recording, analysing or comparing: the page is locked and the status hides. */
fun MicTestMode.adjusting(): Boolean = this != MicTestMode.Idle && this != MicTestMode.Monitor

/** `meter_level`: what the meter shows, 0–100. */
fun meterLevel(test: MicTest): Int = when {
    test.mode == MicTestMode.Record -> peakToMeterPct(test.recordingPeak)
    (!test.inCall && test.mode != MicTestMode.Monitor) ||
        test.status == MicStatus.Muted || test.status == MicStatus.Deafened || test.status == MicStatus.Unavailable -> 0
    test.mode == MicTestMode.Monitor -> peakToMeterPct(test.monitorPeak)
    else -> peakToMeterPct(test.callPeak)
}

/** The panel's small heading. */
fun micEyebrow(test: MicTest): StringKey = when {
    test.inCall -> StringKey("Call microphone")
    test.mode == MicTestMode.Monitor -> StringKey("Local test in progress")
    else -> StringKey("Test and adjust")
}

/** A press on the panel, as the core's next mode and whether the last failure goes with it. */
data class MicTestStep(val mode: MicTestMode, val clearError: Boolean)

/** Test microphone / Stop test. */
fun testPressed(mode: MicTestMode) = MicTestStep(if (mode == MicTestMode.Monitor) MicTestMode.Idle else MicTestMode.Monitor, clearError = true)

/** Adjust my microphone, and Repeat adjustment. */
fun adjustPressed() = MicTestStep(MicTestMode.Record, clearError = true)

/** Listen to current ([after] false) or recommended: a second press stops the sample. */
fun listenPressed(mode: MicTestMode, after: Boolean): MicTestStep {
    val target = if (after) MicTestMode.After else MicTestMode.Before
    return MicTestStep(if (mode == target) MicTestMode.Ready else target, clearError = false)
}

/** Keep my settings. */
fun keepPressed() = MicTestStep(MicTestMode.Idle, clearError = false)
