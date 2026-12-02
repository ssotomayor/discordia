package com.discordia.app.core

import com.discordia.app.model.AppSettings
import com.discordia.app.model.Appearance
import com.discordia.app.model.AudioState
import com.discordia.app.model.CameraDevice
import com.discordia.app.model.CropRect
import com.discordia.app.model.CropShape
import com.discordia.app.model.CropSource
import com.discordia.app.model.CroppedImage
import com.discordia.app.model.CustomEmoji
import com.discordia.app.model.MediaStats
import com.discordia.app.model.MicConfig
import com.discordia.app.model.MicProfile
import com.discordia.app.model.MicTest
import com.discordia.app.model.MicTestMode
import com.discordia.app.model.ProfileDraft
import com.discordia.app.model.ProfileEditing
import com.discordia.app.model.PushPreferences
import com.discordia.app.model.Topology
import com.discordia.app.model.UpdateState
import kotlinx.coroutines.flow.StateFlow

/**
 * Settings, Appearance, the profile editor, Your connection and updates: `ClientSettings` and the
 * `AppState` they read. Every setter saves, as `crate::settings::save` does after each change.
 */
interface SettingsCore {
    val settings: StateFlow<AppSettings>

    /** `SetMobilePresence` to a live server that takes it, else on the next connect. */
    fun setShowMobilePresence(on: Boolean)

    /** Trap 20: the cross-server total, signed and self-reported. */
    fun setPublishGlobalLevel(on: Boolean)
    fun setDmNotificationText(on: Boolean)

    /** `push::device::preferences`, read from disk. */
    suspend fun pushPreferences(): PushPreferences

    /** `set_dms`/`set_mentions`: re-registers the device, or unregisters it with both off. */
    suspend fun setDmAlerts(on: Boolean): Result<Unit>
    suspend fun setMentionAlerts(on: Boolean): Result<Unit>

    // Audio (`settings_microphone.rs`, `settings_audio.rs`).
    val audio: StateFlow<AudioState>
    val micConfig: StateFlow<MicConfig>

    /** `VoiceCmd::ApplyMicrophone`, saved when [persist]: a slider applies while it moves and saves on release. */
    fun applyMicrophone(config: MicConfig, persist: Boolean)

    /** `Config::select_profile`, or this device's saved calibration for [profile] when one matches. */
    fun selectMicProfile(profile: MicProfile)

    /** Null is the system default; the microphone profile becomes Custom. */
    fun setInputDevice(name: String?)

    /** Null is the system default; a new output resets the profile for speakers (`for_new_output`). */
    fun setOutputDevice(name: String?)
    fun retryNoiseCancellation()

    /** 24, 48 or 64 (`normalize_voice_bitrate`). */
    fun setVoiceBitrate(kbps: Int)
    fun setSfxVolume(percent: Int)

    /** Only what I hear (`SetSoundboardVolume`). */
    fun setSoundboardVolume(percent: Int)

    /** `native_sounds::preview("call-connected")` at the saved volume. */
    fun previewAppSound()

    val micTest: StateFlow<MicTest>

    /** The test panel is on screen: the core runs its 30 ms loop only while it is (`set_mic_test_open`). */
    fun setMicTestOpen(open: Boolean)

    /** Setting [MicTestMode.Record] starts the 15 s adjustment; the core moves on to Analyze and Ready. */
    fun setMicTestMode(mode: MicTestMode, clearError: Boolean)

    /** Saves and applies the recommendation, remembering it for this device (`mic_profile::remember`). */
    fun applyMicRecommendation()

    // Video.
    val cameras: StateFlow<List<CameraDevice>>
    fun refreshCameras()

    /** Null is the system default; a camera that is on restarts on the new one. */
    fun setCamera(id: String?)

    /** `camera_quality`, normalized by the core; applies at the next start. */
    fun setCameraQuality(height: Int, fps: Int)

    /** A `QUALITY_PRESETS` id; clears the saved frame rate. */
    fun setScreenshareQuality(id: String)
    fun setScreenshareAudio(on: Boolean)
    fun setScreenshareAdaptiveQuality(on: Boolean)

    // Diagnostics.
    val mediaStats: StateFlow<MediaStats>

    /** `VoiceCmd::SetStatsPolling`, on while the stats are shown. */
    fun setStatsPolling(enabled: Boolean)

    /** `voice_record::folder`: never saved, so a restart stops recording. */
    fun callRecordingFolder(): String?

    /** The folder it records into; a failure is its English. */
    fun startCallRecording(): Result<String>
    fun stopCallRecording()

    /** `chat_tools::open_folder`; a failure is its English. */
    fun openCallRecordingFolder(): Result<Unit>

    // Appearance (`appearance.rs`).
    val appearance: StateFlow<Appearance>
    fun setTheme(id: String)

    /** `#rrggbb`, or null for the theme's. */
    fun setAccent(hex: String?)
    fun setKeepMyAccent(on: Boolean)

    /** A `BACKGROUND_TILES` id; removes the custom picture. */
    fun setPattern(id: String)

    /** Reads [path] (at most 4 MB) and keeps it; a failure is its English. */
    suspend fun setBackgroundImage(path: String): Result<Unit>
    fun removeBackgroundImage()
    fun setBackgroundDim(percent: Int)
    fun setTextSize(percent: Int)
    fun setEmojiSize(percent: Int)
    fun setReactionSize(percent: Int)

    // The profile editor (`profiles.rs` `ProfileEditor`).
    /** `load_current`; null without a session. */
    suspend fun profileEditing(): ProfileEditing?

    /** Renames, saves locally, publishes kind 0 and sends `SetProfile`; a failure is the rename's English. */
    suspend fun saveProfile(draft: ProfileDraft): Result<Unit>

    /** `ClientSettings::saved_emoji`, with where each came from. */
    val savedEmoji: StateFlow<List<CustomEmoji>>

    /** `image_edit::decode` under [shape]'s input limit; a failure is its English. */
    suspend fun cropSource(path: String, shape: CropShape): Result<CropSource>

    /** `crop_image`, or `crop_padded` for a sticker, to [shape]'s output size; a failure is its English. */
    suspend fun cropImage(path: String, shape: CropShape, rect: CropRect): Result<CroppedImage>

    // Your connection (`topology.rs`): null outside a session.
    val topology: StateFlow<Topology?>

    // Updates (`update_ui.rs`): the core downloads and verifies, then asks `Platform.installUpdate`.
    val updates: StateFlow<UpdateState>
    fun checkForUpdate()
    fun downloadUpdate()
    fun cancelUpdateDownload()

    /** Refused in a call; ends the session first (`Leaving`), then installs. */
    fun installUpdate()
    fun dismissUpdate()
}
