package com.discordia.app.model

import androidx.compose.runtime.Immutable

/** `ClientSettings`, the fields the settings tabs draw; each has its own setter on `SettingsCore`. */
@Immutable
data class AppSettings(
    val showMobilePresence: Boolean = true,
    val publishGlobalLevel: Boolean = true,
    val dmNotificationText: Boolean = true,
    val selectedInputDevice: String? = null,
    val selectedOutputDevice: String? = null,
    val voiceBitrateKbps: Int = 64,
    val sfxVolume: Int = 70,
    val soundboardVolume: Int = 60,
    val cameraDeviceId: String? = null,
    /** `CameraQuality`, normalized: 480, 720 or 1080 lines at 15, 30 or 60 frames. */
    val cameraHeight: Int = 720,
    val cameraFps: Int = 30,
    val screenshareQuality: String = "720",
    val screenshareAudio: Boolean = true,
    val screenshareAdaptiveQuality: Boolean = false,
    /** Not a setting: a live session whose server does not take `SetMobilePresence` mid-session. */
    val mobilePresenceOnReconnect: Boolean = false,
)

/** The appearance half of `ClientSettings`; [background] is a picture this device keeps, drawn as a file. */
@Immutable
data class Appearance(
    val theme: String = "ember",
    val accent: String? = null,
    val keepMyAccent: Boolean = false,
    val pattern: String = "dots",
    val background: String? = null,
    val backgroundDim: Int = 55,
    val textSizePercent: Int = 100,
    val emojiSizePercent: Int = 100,
    val reactionSizePercent: Int = 100,
)

/** `mic_profile::Profile`. */
enum class MicProfile { Natural, Balanced, Noisy, Custom }

/** `mic_profile::Config` flattened; [threshold] is a peak in thousandths (1–1000), [volume] 0–200, [suppression] 6–60 dB. */
@Immutable
data class MicConfig(
    val profile: MicProfile = MicProfile.Custom,
    val echo: Boolean = true,
    val highPass: Boolean = true,
    val gate: Boolean = true,
    val voiceDetection: Boolean = false,
    val headphones: Boolean = false,
    val threshold: Int = 10,
    val volume: Int = 100,
    val agc: Boolean = true,
    val denoise: Boolean = true,
    val suppression: Int = 30,
)

/** The audio devices and what has them open. */
@Immutable
data class AudioState(
    val inputs: List<String> = emptyList(),
    val outputs: List<String> = emptyList(),
    /** A test, a voice channel or a DM call holds the devices; [activeInput]/[activeOutput] mean something only then. */
    val inUse: Boolean = false,
    val activeInput: String? = null,
    val activeOutput: String? = null,
    /** A call is (re)connecting: the controls wait. */
    val reconnecting: Boolean = false,
    /** `denoise::Fallback::Off`. */
    val denoisePaused: Boolean = false,
)

/** `MicrophoneTestPanel`'s `Mode`: the panel sets it, the core moves it on when a step ends. */
enum class MicTestMode { Idle, Monitor, Record, Analyze, Ready, Before, After }

/** `settings_mic_status::Status`. */
enum class MicStatus { Idle, Listening, Good, InputHigh, OutputHigh, Muted, Deafened, ZeroVolume, Unavailable, AdjustmentFailed }

/** `calibration::Analysis`, as far as the panel shows it. */
@Immutable
data class MicRecommendation(
    val profile: MicProfile,
    val volume: Int,
    val threshold: Int,
    val keepCurrent: Boolean,
    val limitedGain: Boolean,
    val backgroundNoise: Boolean,
)

/**
 * The microphone test. Peaks are thousandths of full scale: [monitorPeak] the local test's processed
 * level, [recordingPeak] the adjustment's raw one, [callPeak] the call's (`mic_level`).
 */
@Immutable
data class MicTest(
    val mode: MicTestMode = MicTestMode.Idle,
    val status: MicStatus = MicStatus.Idle,
    val monitorPeak: Int = 0,
    val recordingPeak: Int = 0,
    val callPeak: Int = 0,
    val elapsedMs: Long = 0,
    val recommendation: MicRecommendation? = null,
    /** In the core's English. */
    val error: String? = null,
    /** A voice channel or DM call: the test waits for it to end. */
    val inCall: Boolean = false,
)

@Immutable
data class CameraDevice(val id: String, val label: String)

/** `push::device::Preferences`. */
@Immutable
data class PushPreferences(val dms: Boolean = true, val mentions: Boolean = true)

/** `update_ui::Check`; the failure's English is [UpdateState.checkError]. */
enum class UpdateCheck { Idle, Searching, Current, Local, Failed }

/** `update_ui::Phase` as Android reaches it; the failure's English is [UpdateState.phaseError]. */
enum class UpdatePhase { Offered, Downloading, Ready, Leaving, Installing, Finished, Failed }

/** `update_ui::State`. [lastChecked] is epoch milliseconds. */
@Immutable
data class UpdateState(
    val installedVersion: String = "",
    val availableVersion: String? = null,
    val releaseUrl: String? = null,
    val downloadable: Boolean = false,
    val check: UpdateCheck = UpdateCheck.Idle,
    val checkError: String? = null,
    val phase: UpdatePhase = UpdatePhase.Offered,
    val phaseError: String? = null,
    val installError: String? = null,
    val downloaded: Long = 0,
    val total: Long? = null,
    val lastChecked: Long? = null,
    val dismissed: Boolean = false,
    val inCall: Boolean = false,
) {
    val offered: Boolean get() = availableVersion != null
}

/** `topology::Seal`: how protected a leg is. */
enum class Seal { EndToEnd, InTransit, Local }

/**
 * `topology::Leg`. [what] and [node] are catalog keys; [where] is drawn as it is; [note] is
 * English that may carry arguments, so it goes through `I18n.message` as `i18n::message` takes it.
 */
@Immutable
data class Leg(
    val what: String,
    val node: String,
    val where: String,
    val seal: Seal,
    val note: String,
    val holdsDb: Boolean,
    val travels: Boolean,
    val via: String?,
)

/** `TopologyDialog` as the core lays it out (`topology_legs`); [you] and [database] are its English. */
@Immutable
data class Topology(val you: String, val database: String, val legs: List<Leg>)

/** `state::TrackStats`, one per voice in the call, under its resolved [name]. */
@Immutable
sealed interface TrackStats {
    val name: String

    data class Unavailable(override val name: String) : TrackStats

    data class Inbound(
        override val name: String,
        val lossPct: Double,
        val recentLossPct: Double?,
        val discardedPackets: Long?,
        val concealedPct: Double?,
        val jitterMs: Double,
        val bufferMs: Double,
        val concealmentEvents: Long,
    ) : TrackStats

    data class Outbound(
        override val name: String,
        val bitrateKbps: Int?,
        val packetsPerSec: Int?,
        val targetKbps: Int,
        val lossPct: Double?,
    ) : TrackStats
}

/** `state::ScreenShareReception`. */
@Immutable
data class ScreenReception(
    val decodeMs: Double? = null,
    val droppedPct: Double? = null,
    val renderDroppedPct: Double? = null,
    val lossPct: Double? = null,
    val freezes: Double? = null,
    val frozenMs: Double? = null,
    val bufferMs: Double? = null,
    val assemblyMs: Double? = null,
)

/** `state::ScreenShareStats`. */
@Immutable
data class ScreenStats(
    val outbound: Boolean,
    val captureWidth: Int? = null,
    val captureHeight: Int? = null,
    val captureFps: Double? = null,
    val encodedWidth: Int? = null,
    val encodedHeight: Int? = null,
    val encodedFps: Double? = null,
    val codec: String? = null,
    val codecImplementation: String? = null,
    val powerEfficient: Boolean? = null,
    val qualityLimitationReason: String? = null,
    val frames: Long? = null,
    val packets: Long? = null,
    val packetsLost: Long? = null,
    val bitrateKbps: Int? = null,
    val targetBitrateKbps: Int? = null,
    val jitterMs: Double? = null,
    val captureProcessingMs: Double? = null,
    val captureConversionMs: Double? = null,
    val captureCopyMs: Double? = null,
    val encodeMs: Double? = null,
    val captureCallbacksFps: Double? = null,
    val capturePacedOut: Long? = null,
    val adapterDroppedFrames: Long? = null,
    val reception: ScreenReception? = null,
    val error: String? = null,
)

/** `ConnectionStats`' inputs, read while [SettingsCore.setStatsPolling] is on. */
@Immutable
data class MediaStats(
    val voice: List<TrackStats> = emptyList(),
    val screenOut: ScreenStats? = null,
    val screenIn: ScreenStats? = null,
    val nativeScreenShare: Boolean = false,
)

/** `ProfileEditor`'s fields as `load_current` fills them; an image is a value the core issued. */
@Immutable
data class ProfileDraft(
    val name: String,
    val avatar: String?,
    val banner: String?,
    val bio: String,
    val status: String,
    val customStatus: String,
    val showCrown: Boolean,
    val showOperator: Boolean,
)

/** Who may see what in the editor: the name field needs the account, the toggles a guild or the server. */
@Immutable
data class ProfileEditing(val draft: ProfileDraft, val canRename: Boolean, val ownsGuild: Boolean, val operator: Boolean)

/** `image_editor::CropShape`. */
enum class CropShape { Square, Banner, Sticker }

/** A picture the core decoded for cropping: its upright size, and whether it moves. */
@Immutable
data class CropSource(val width: Int, val height: Int, val animated: Boolean)

/** `[sx, sy, sw, sh]` in the source picture's pixels; may reach past its edges for a sticker. */
@Immutable
data class CropRect(val x: Double, val y: Double, val width: Double, val height: Double)

/** The core's output: a file it wrote, drawn as a local picture, and its size for the limits. */
@Immutable
data class CroppedImage(val path: String, val bytes: Long)
