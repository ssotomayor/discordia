package com.discordia.app.core.mapping

import com.discordia.app.model.AppSettings
import com.discordia.app.model.Appearance
import com.discordia.app.model.AudioState
import com.discordia.app.model.CameraDevice
import com.discordia.app.model.CropRect
import com.discordia.app.model.CropShape
import com.discordia.app.model.CropSource
import com.discordia.app.model.Leg
import com.discordia.app.model.MediaStats
import com.discordia.app.model.MicConfig
import com.discordia.app.model.MicProfile
import com.discordia.app.model.MicRecommendation
import com.discordia.app.model.MicStatus
import com.discordia.app.model.MicTest
import com.discordia.app.model.MicTestMode
import com.discordia.app.model.ProfileDraft
import com.discordia.app.model.ProfileEditing
import com.discordia.app.model.PushPreferences
import com.discordia.app.model.ScreenReception
import com.discordia.app.model.ScreenStats
import com.discordia.app.model.Seal
import com.discordia.app.model.Topology
import com.discordia.app.model.TrackStats
import com.discordia.app.model.UpdateCheck
import com.discordia.app.model.UpdatePhase
import com.discordia.app.model.UpdateState
import java.util.Base64
import com.discordia.app.ffi.Appearance as FfiAppearance
import com.discordia.app.ffi.AudioSettings as FfiAudioSettings
import com.discordia.app.ffi.CameraDevice as FfiCameraDevice
import com.discordia.app.ffi.CropRect as FfiCropRect
import com.discordia.app.ffi.CropShape as FfiCropShape
import com.discordia.app.ffi.CropSource as FfiCropSource
import com.discordia.app.ffi.GeneralSettings as FfiGeneralSettings
import com.discordia.app.ffi.MediaStats as FfiMediaStats
import com.discordia.app.ffi.MicConfig as FfiMicConfig
import com.discordia.app.ffi.MicProfile as FfiMicProfile
import com.discordia.app.ffi.MicStatus as FfiMicStatus
import com.discordia.app.ffi.MicTest as FfiMicTest
import com.discordia.app.ffi.MicTestMode as FfiMicTestMode
import com.discordia.app.ffi.ProfileDraft as FfiProfileDraft
import com.discordia.app.ffi.ProfileEditing as FfiProfileEditing
import com.discordia.app.ffi.ScreenReception as FfiScreenReception
import com.discordia.app.ffi.ScreenStats as FfiScreenStats
import com.discordia.app.ffi.Seal as FfiSeal
import com.discordia.app.ffi.TrackStats as FfiTrackStats
import com.discordia.app.ffi.UpdateCheck as FfiUpdateCheck
import com.discordia.app.ffi.UpdatePhase as FfiUpdatePhase
import com.discordia.app.ffi.UpdateState as FfiUpdateState
import com.discordia.app.ffi.Video as FfiVideo
import com.discordia.app.ffi.YourConnection as FfiYourConnection

/** The settings tabs' values, which the core keeps in three records. */
fun appSettings(general: FfiGeneralSettings, audio: FfiAudioSettings, video: FfiVideo, adaptive: Boolean) = AppSettings(
    showMobilePresence = general.showMobilePresence,
    publishGlobalLevel = general.publishGlobalLevel,
    dmNotificationText = general.notificationText,
    selectedInputDevice = audio.selectedInput,
    selectedOutputDevice = audio.selectedOutput,
    voiceBitrateKbps = audio.voiceBitrateKbps.toInt(),
    sfxVolume = audio.sfxVolume.toInt(),
    soundboardVolume = audio.soundboardVolume.toInt(),
    cameraDeviceId = video.cameraDevice,
    cameraHeight = video.cameraHeight.toInt(),
    cameraFps = video.cameraFps.toInt(),
    screenshareQuality = video.shareQuality,
    screenshareAudio = video.shareAudio,
    screenshareAdaptiveQuality = adaptive,
    mobilePresenceOnReconnect = general.mobilePresenceNextConnect,
)

fun pushPreferences(general: FfiGeneralSettings) = PushPreferences(dms = general.notifyDms, mentions = general.notifyMentions)

/** [background] is the file the adapter keeps the core's picture in, as the sheet draws one. */
fun appearance(a: FfiAppearance, background: String?) = Appearance(
    theme = a.theme,
    accent = a.accent,
    keepMyAccent = a.keepMyAccent,
    pattern = a.pattern,
    background = background,
    backgroundDim = a.backgroundDim.toInt(),
    textSizePercent = a.textSize.toInt(),
    emojiSizePercent = a.emojiSize.toInt(),
    reactionSizePercent = a.reactionSize.toInt(),
)

fun micProfile(p: FfiMicProfile) = when (p) {
    FfiMicProfile.NATURAL -> MicProfile.Natural
    FfiMicProfile.BALANCED -> MicProfile.Balanced
    FfiMicProfile.NOISY -> MicProfile.Noisy
    FfiMicProfile.CUSTOM -> MicProfile.Custom
}

fun ffiMicProfile(p: MicProfile) = when (p) {
    MicProfile.Natural -> FfiMicProfile.NATURAL
    MicProfile.Balanced -> FfiMicProfile.BALANCED
    MicProfile.Noisy -> FfiMicProfile.NOISY
    MicProfile.Custom -> FfiMicProfile.CUSTOM
}

fun micConfig(c: FfiMicConfig) = MicConfig(
    profile = micProfile(c.profile),
    echo = c.echo,
    highPass = c.highPass,
    gate = c.gate,
    voiceDetection = c.voiceDetection,
    headphones = c.headphones,
    threshold = c.threshold.toInt(),
    volume = c.volume.toInt(),
    agc = c.agc,
    denoise = c.denoise,
    suppression = c.suppression.toInt(),
)

fun ffiMicConfig(c: MicConfig) = FfiMicConfig(
    profile = ffiMicProfile(c.profile),
    echo = c.echo,
    highPass = c.highPass,
    gate = c.gate,
    voiceDetection = c.voiceDetection,
    headphones = c.headphones,
    threshold = c.threshold.coerceAtLeast(0).toUInt(),
    volume = c.volume.coerceAtLeast(0).toUInt(),
    agc = c.agc,
    denoise = c.denoise,
    suppression = c.suppression.coerceAtLeast(0).toUInt(),
)

fun audioState(a: FfiAudioSettings) = AudioState(
    inputs = a.inputs,
    outputs = a.outputs,
    inUse = a.active,
    activeInput = a.inputInUse,
    activeOutput = a.outputInUse,
    reconnecting = a.disabled,
    denoisePaused = a.denoisePaused,
)

fun micTestMode(m: FfiMicTestMode) = when (m) {
    FfiMicTestMode.IDLE -> MicTestMode.Idle
    FfiMicTestMode.MONITOR -> MicTestMode.Monitor
    FfiMicTestMode.RECORD -> MicTestMode.Record
    FfiMicTestMode.ANALYZE -> MicTestMode.Analyze
    FfiMicTestMode.READY -> MicTestMode.Ready
    FfiMicTestMode.BEFORE -> MicTestMode.Before
    FfiMicTestMode.AFTER -> MicTestMode.After
}

fun ffiMicTestMode(m: MicTestMode) = when (m) {
    MicTestMode.Idle -> FfiMicTestMode.IDLE
    MicTestMode.Monitor -> FfiMicTestMode.MONITOR
    MicTestMode.Record -> FfiMicTestMode.RECORD
    MicTestMode.Analyze -> FfiMicTestMode.ANALYZE
    MicTestMode.Ready -> FfiMicTestMode.READY
    MicTestMode.Before -> FfiMicTestMode.BEFORE
    MicTestMode.After -> FfiMicTestMode.AFTER
}

fun micStatus(s: FfiMicStatus) = when (s) {
    FfiMicStatus.IDLE -> MicStatus.Idle
    FfiMicStatus.LISTENING -> MicStatus.Listening
    FfiMicStatus.GOOD -> MicStatus.Good
    FfiMicStatus.INPUT_HIGH -> MicStatus.InputHigh
    FfiMicStatus.OUTPUT_HIGH -> MicStatus.OutputHigh
    FfiMicStatus.MUTED -> MicStatus.Muted
    FfiMicStatus.DEAFENED -> MicStatus.Deafened
    FfiMicStatus.ZERO_VOLUME -> MicStatus.ZeroVolume
    FfiMicStatus.UNAVAILABLE -> MicStatus.Unavailable
    FfiMicStatus.ADJUSTMENT_FAILED -> MicStatus.AdjustmentFailed
}

fun micTest(t: FfiMicTest) = MicTest(
    mode = micTestMode(t.mode),
    status = micStatus(t.status),
    monitorPeak = t.monitorPeak.toInt(),
    recordingPeak = t.recordingPeak.toInt(),
    callPeak = t.callPeak.toInt(),
    elapsedMs = t.elapsedMs.toLong(),
    recommendation = t.recommendation?.let {
        MicRecommendation(
            profile = micProfile(it.profile),
            volume = it.volume.toInt(),
            threshold = it.threshold.toInt(),
            keepCurrent = it.keepCurrent,
            limitedGain = it.limitedGain,
            backgroundNoise = it.backgroundNoise,
        )
    },
    error = t.error,
    inCall = t.inCall,
)

fun cameraDevice(d: FfiCameraDevice) = CameraDevice(d.id, d.label)

fun updateCheck(c: FfiUpdateCheck) = when (c) {
    FfiUpdateCheck.IDLE -> UpdateCheck.Idle
    FfiUpdateCheck.SEARCHING -> UpdateCheck.Searching
    FfiUpdateCheck.CURRENT -> UpdateCheck.Current
    FfiUpdateCheck.LOCAL -> UpdateCheck.Local
    FfiUpdateCheck.FAILED -> UpdateCheck.Failed
}

/** `Opened` is the desktop's installer window; Android never reaches it, so it reads as done. */
fun updatePhase(p: FfiUpdatePhase) = when (p) {
    FfiUpdatePhase.OFFERED -> UpdatePhase.Offered
    FfiUpdatePhase.DOWNLOADING -> UpdatePhase.Downloading
    FfiUpdatePhase.READY -> UpdatePhase.Ready
    FfiUpdatePhase.LEAVING -> UpdatePhase.Leaving
    FfiUpdatePhase.INSTALLING -> UpdatePhase.Installing
    FfiUpdatePhase.FINISHED, FfiUpdatePhase.OPENED -> UpdatePhase.Finished
    FfiUpdatePhase.FAILED -> UpdatePhase.Failed
}

fun updateState(u: FfiUpdateState) = UpdateState(
    installedVersion = u.installedVersion,
    availableVersion = u.availableVersion,
    releaseUrl = u.releaseUrl,
    downloadable = u.downloadable,
    check = updateCheck(u.check),
    checkError = u.checkError,
    phase = updatePhase(u.phase),
    phaseError = u.phaseError,
    installError = u.installError,
    downloaded = u.downloaded.toLong(),
    total = u.total?.toLong(),
    lastChecked = u.lastCheckedMillis,
    dismissed = u.dismissed,
    inCall = u.inCall,
)

/** `version::release_number`, held under Android's version code limit as `update_android::install` does. */
fun releaseNumber(tag: String): Long? {
    val number = tag.substringAfterLast("-pre.", "").takeIf { tag.contains("-pre.") }?.toLongOrNull() ?: return null
    return number.takeIf { it in 0..2_100_000_000L }
}

fun seal(s: FfiSeal) = when (s) {
    FfiSeal.END_TO_END -> Seal.EndToEnd
    FfiSeal.IN_TRANSIT -> Seal.InTransit
    FfiSeal.LOCAL -> Seal.Local
}

fun topology(c: FfiYourConnection) = Topology(
    you = c.you,
    database = c.database,
    legs = c.legs.map { Leg(it.what, it.node, it.whereTo, seal(it.seal), it.note, it.holdsDb, it.travels, it.via) },
)

fun trackStats(t: FfiTrackStats): TrackStats = when (t) {
    is FfiTrackStats.Unavailable -> TrackStats.Unavailable(t.name)
    is FfiTrackStats.Inbound -> TrackStats.Inbound(
        name = t.name,
        lossPct = t.lossPct,
        recentLossPct = t.recentLossPct,
        discardedPackets = t.discardedPackets?.toLong(),
        concealedPct = t.concealedPct,
        jitterMs = t.jitterMs,
        bufferMs = t.bufferMs,
        concealmentEvents = t.concealmentEvents.toLong(),
    )
    is FfiTrackStats.Outbound -> TrackStats.Outbound(
        name = t.name,
        bitrateKbps = t.bitrateKbps?.toInt(),
        packetsPerSec = t.packetsPerSec?.toInt(),
        targetKbps = t.targetKbps.toInt(),
        lossPct = t.lossPct,
    )
}

fun screenReception(r: FfiScreenReception) = ScreenReception(
    decodeMs = r.decodeMs,
    droppedPct = r.droppedPct,
    renderDroppedPct = r.renderDroppedPct,
    lossPct = r.lossPct,
    freezes = r.freezes,
    frozenMs = r.frozenMs,
    bufferMs = r.bufferMs,
    assemblyMs = r.assemblyMs,
)

fun screenStats(s: FfiScreenStats) = ScreenStats(
    outbound = s.outbound,
    captureWidth = s.captureWidth?.toInt(),
    captureHeight = s.captureHeight?.toInt(),
    captureFps = s.captureFps,
    encodedWidth = s.encodedWidth?.toInt(),
    encodedHeight = s.encodedHeight?.toInt(),
    encodedFps = s.encodedFps,
    codec = s.codec,
    codecImplementation = s.codecImplementation,
    powerEfficient = s.powerEfficient,
    qualityLimitationReason = s.qualityLimitationReason,
    frames = s.frames?.toLong(),
    packets = s.packets?.toLong(),
    packetsLost = s.packetsLost,
    bitrateKbps = s.bitrateKbps?.toInt(),
    targetBitrateKbps = s.targetBitrateKbps?.toInt(),
    jitterMs = s.jitterMs,
    captureProcessingMs = s.captureProcessingMs,
    captureConversionMs = s.captureConversionMs,
    captureCopyMs = s.captureCopyMs,
    encodeMs = s.encodeMs,
    captureCallbacksFps = s.captureCallbacksFps,
    capturePacedOut = s.capturePacedOut?.toLong(),
    adapterDroppedFrames = s.adapterDroppedFrames?.toLong(),
    reception = s.reception?.let(::screenReception),
    error = s.error,
)

fun mediaStats(m: FfiMediaStats) = MediaStats(
    voice = m.voice.map(::trackStats),
    screenOut = m.screenOut?.let(::screenStats),
    screenIn = m.screenIn?.let(::screenStats),
    nativeScreenShare = m.nativeScreenShare,
)

fun profileDraft(d: FfiProfileDraft) = ProfileDraft(
    name = d.name,
    avatar = d.avatar,
    banner = d.banner,
    bio = d.bio,
    status = d.status,
    customStatus = d.customStatus,
    showCrown = d.showCrown,
    showOperator = d.showOperator,
)

fun ffiProfileDraft(d: ProfileDraft) = FfiProfileDraft(
    name = d.name,
    avatar = d.avatar,
    banner = d.banner,
    bio = d.bio,
    status = d.status,
    customStatus = d.customStatus,
    showCrown = d.showCrown,
    showOperator = d.showOperator,
)

fun profileEditing(e: FfiProfileEditing) = ProfileEditing(profileDraft(e.draft), e.canRename, e.ownsGuild, e.operator)

fun ffiCropShape(s: CropShape) = when (s) {
    CropShape.Square -> FfiCropShape.SQUARE
    CropShape.Banner -> FfiCropShape.BANNER
    CropShape.Sticker -> FfiCropShape.STICKER
}

fun cropSource(s: FfiCropSource) = CropSource(s.width.toInt(), s.height.toInt(), s.animated)

fun ffiCropRect(r: CropRect) = FfiCropRect(r.x, r.y, r.width, r.height)

/** A `data:` URL's type and bytes, as `profile_picture` answers; null for anything else. */
fun dataUrl(value: String): Pair<String, ByteArray>? {
    if (!value.startsWith("data:")) return null
    val comma = value.indexOf(',').takeIf { it > 0 } ?: return null
    val head = value.substring(5, comma)
    if (!head.endsWith(";base64")) return null
    val bytes = try {
        Base64.getDecoder().decode(value.substring(comma + 1))
    } catch (_: IllegalArgumentException) {
        return null
    }
    return head.removeSuffix(";base64") to bytes
}

fun dataUrlOf(mime: String, bytes: ByteArray): String = "data:$mime;base64," + Base64.getEncoder().encodeToString(bytes)

/** The picture types a crop comes out as, and the extension its file keeps so the type comes back. */
private val CROP_TYPES = listOf("image/png" to "png", "image/jpeg" to "jpg", "image/gif" to "gif", "image/webp" to "webp")

fun cropExtension(mime: String): String = CROP_TYPES.firstOrNull { it.first == mime }?.second ?: "png"

fun cropMime(path: String): String? = CROP_TYPES.firstOrNull { path.endsWith(".${it.second}") }?.first

/** What a cropped sticker's bytes are, by their signature: a sticker that moves comes back a GIF. */
fun pictureMime(bytes: ByteArray): String {
    fun starts(vararg head: Int) = bytes.size >= head.size && head.indices.all { bytes[it] == head[it].toByte() }
    return when {
        starts(0x47, 0x49, 0x46, 0x38) -> "image/gif"
        starts(0xFF, 0xD8, 0xFF) -> "image/jpeg"
        bytes.size >= 12 && starts(0x52, 0x49, 0x46, 0x46) && String(bytes, 8, 4, Charsets.US_ASCII) == "WEBP" -> "image/webp"
        else -> "image/png"
    }
}
