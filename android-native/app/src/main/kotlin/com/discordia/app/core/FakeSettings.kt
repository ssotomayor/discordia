package com.discordia.app.core

import android.graphics.Bitmap
import android.graphics.BitmapFactory
import android.graphics.Canvas
import android.graphics.Matrix
import android.graphics.Paint
import android.graphics.Rect
import android.graphics.RectF
import android.media.ExifInterface
import com.discordia.app.BuildConfig
import com.discordia.app.model.AppSettings
import com.discordia.app.model.Appearance
import com.discordia.app.model.AudioState
import com.discordia.app.model.CallPhase
import com.discordia.app.model.CameraDevice
import com.discordia.app.model.CropRect
import com.discordia.app.model.CropShape
import com.discordia.app.model.CropSource
import com.discordia.app.model.CroppedImage
import com.discordia.app.model.CustomEmoji
import com.discordia.app.model.DmCall
import com.discordia.app.model.Identity
import com.discordia.app.model.Leg
import com.discordia.app.model.MediaStats
import com.discordia.app.model.MicConfig
import com.discordia.app.model.MicProfile
import com.discordia.app.model.MicRecommendation
import com.discordia.app.model.MicStatus
import com.discordia.app.model.MicTest
import com.discordia.app.model.MicTestMode
import com.discordia.app.model.MyVoice
import com.discordia.app.model.ProfileDraft
import com.discordia.app.model.ProfileEditing
import com.discordia.app.model.PushPreferences
import com.discordia.app.model.ScreenReception
import com.discordia.app.model.ScreenStats
import com.discordia.app.model.Seal
import com.discordia.app.model.Session
import com.discordia.app.model.Topology
import com.discordia.app.model.TrackStats
import com.discordia.app.model.UpdateCheck
import com.discordia.app.model.UpdatePhase
import com.discordia.app.model.UpdateState
import com.discordia.app.model.VoicePhase
import com.discordia.app.model.truncateUsername
import java.io.File
import java.util.Locale
import kotlin.math.PI
import kotlin.math.max
import kotlin.math.min
import kotlin.math.roundToInt
import kotlin.math.sin
import kotlin.random.Random
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.Job
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.flow.update
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext

/**
 * [FakeCore]'s settings: saved in memory, with a scripted microphone test and calibration, an update
 * that walks through its phases, and a cropper that really crops. Main thread only.
 */
internal class FakeSettings(private val scope: CoroutineScope) : SettingsCore {

    /** What the settings read of the rest of the fake. */
    interface Host {
        val session: StateFlow<Session?>
        val voice: StateFlow<MyVoice>
        val dmCall: StateFlow<DmCall?>
        val savedEmoji: StateFlow<List<CustomEmoji>>
        fun me(): Identity?
        fun rename(name: String)
        fun ownsGuild(): Boolean
        fun leaveSession()
    }

    private lateinit var host: Host

    fun start(host: Host) {
        this.host = host
        scope.launch {
            while (true) {
                tick()
                delay(if (micFlow.value.mode == MicTestMode.Idle && !inCall()) IDLE_TICK else TICK)
            }
        }
        scope.launch {
            host.session.collect { session ->
                settingsFlow.update { it.copy(mobilePresenceOnReconnect = session?.server?.key?.startsWith("remote:") == true) }
            }
        }
        scope.launch {
            delay(CHECK_AFTER)
            checkForUpdate()
        }
    }

    // General.

    private val settingsFlow = MutableStateFlow(AppSettings())
    override val settings: StateFlow<AppSettings> = settingsFlow.asStateFlow()

    override fun setShowMobilePresence(on: Boolean) = settingsFlow.update { it.copy(showMobilePresence = on) }
    override fun setPublishGlobalLevel(on: Boolean) = settingsFlow.update { it.copy(publishGlobalLevel = on) }
    override fun setDmNotificationText(on: Boolean) = settingsFlow.update { it.copy(dmNotificationText = on) }

    private var push = PushPreferences()
    override suspend fun pushPreferences(): PushPreferences = push

    override suspend fun setDmAlerts(on: Boolean): Result<Unit> {
        delay(SHORT)
        push = push.copy(dms = on)
        return Result.success(Unit)
    }

    /** Fails every third time, so the panel's "Could not save" path can be seen. */
    override suspend fun setMentionAlerts(on: Boolean): Result<Unit> {
        delay(SHORT)
        if (++mentionWrites % 3 == 0) return Result.failure(CoreError("push relay unavailable"))
        push = push.copy(mentions = on)
        return Result.success(Unit)
    }

    private var mentionWrites = 0

    // Audio.

    private val audioFlow = MutableStateFlow(AudioState(inputs = INPUTS, outputs = OUTPUTS))
    override val audio: StateFlow<AudioState> = audioFlow.asStateFlow()

    private val configFlow = MutableStateFlow(MicConfig())
    override val micConfig: StateFlow<MicConfig> = configFlow.asStateFlow()

    /** `mic_custom_config`: the hand-made config a preset replaced. */
    private var customConfig: MicConfig? = null
    private val calibrations = mutableMapOf<MicProfile, MicConfig>()

    override fun applyMicrophone(config: MicConfig, persist: Boolean) = store(normalized(config))

    private fun store(next: MicConfig) {
        val current = configFlow.value
        if (current.profile == MicProfile.Custom && next.profile != MicProfile.Custom) customConfig = current
        configFlow.value = next
    }

    override fun selectMicProfile(profile: MicProfile) {
        val current = configFlow.value
        val next = if (profile != MicProfile.Custom || current.profile == MicProfile.Custom) {
            preset(current, profile)
        } else {
            preset(customConfig ?: MicConfig(), MicProfile.Custom)
        }
        store(calibrations[profile]?.takeIf { profile != MicProfile.Custom } ?: next)
    }

    override fun setInputDevice(name: String?) {
        settingsFlow.update { it.copy(selectedInputDevice = name) }
        store(configFlow.value.copy(profile = MicProfile.Custom))
    }

    override fun setOutputDevice(name: String?) {
        if (name != settingsFlow.value.selectedOutputDevice) {
            store(configFlow.value.copy(profile = MicProfile.Custom, headphones = false, echo = true))
        }
        settingsFlow.update { it.copy(selectedOutputDevice = name) }
    }

    override fun retryNoiseCancellation() = audioFlow.update { it.copy(denoisePaused = false) }

    override fun setVoiceBitrate(kbps: Int) = settingsFlow.update { it.copy(voiceBitrateKbps = if (kbps == 24 || kbps == 64) kbps else 48) }
    override fun setSfxVolume(percent: Int) = settingsFlow.update { it.copy(sfxVolume = percent.coerceIn(0, 100)) }
    override fun setSoundboardVolume(percent: Int) = settingsFlow.update { it.copy(soundboardVolume = percent.coerceIn(0, 100)) }
    override fun previewAppSound() = Unit

    // The microphone test.

    private val micFlow = MutableStateFlow(MicTest())
    override val micTest: StateFlow<MicTest> = micFlow.asStateFlow()
    override fun setMicTestOpen(open: Boolean) = Unit
    private var stepJob: Job? = null
    private var recordStarted = 0L
    private var lastVoice = 0L

    override fun setMicTestMode(mode: MicTestMode, clearError: Boolean) {
        if (inCall() && mode != MicTestMode.Idle) return
        stepJob?.cancel()
        micFlow.update { test ->
            test.copy(
                mode = mode,
                error = if (clearError) null else test.error,
                recommendation = if (mode == MicTestMode.Idle || mode == MicTestMode.Record) null else test.recommendation,
                elapsedMs = if (mode == MicTestMode.Record) 0L else test.elapsedMs,
            )
        }
        when (mode) {
            MicTestMode.Record -> recordStarted = System.currentTimeMillis()
            MicTestMode.Before, MicTestMode.After -> stepJob = scope.launch {
                delay(SAMPLE)
                micFlow.update { if (it.mode == mode) it.copy(mode = MicTestMode.Ready) else it }
            }
            else -> Unit
        }
    }

    override fun applyMicRecommendation() {
        val found = micFlow.value.recommendation?.takeUnless { it.keepCurrent } ?: return
        val next = preset(configFlow.value, found.profile).copy(volume = found.volume, threshold = found.threshold)
        calibrations[found.profile] = next
        store(next)
        setMicTestMode(MicTestMode.Idle, clearError = false)
    }

    private fun inCall(): Boolean = host.voice.value.phase.let { it == VoicePhase.Connecting || it == VoicePhase.Connected } || host.dmCall.value != null

    private fun tick() {
        val now = System.currentTimeMillis()
        val voice = host.voice.value
        val call = host.dmCall.value
        val busy = inCall()
        val connected = voice.phase == VoicePhase.Connected || call?.phase == CallPhase.Connected
        if (busy && micFlow.value.mode != MicTestMode.Idle) {
            stepJob?.cancel()
            micFlow.update { it.copy(mode = MicTestMode.Idle, recommendation = null) }
        }
        val test = micFlow.value
        val speech = speech(now)
        var next = test.copy(inCall = busy)
        when (test.mode) {
            MicTestMode.Monitor -> next = next.copy(monitorPeak = speech)
            MicTestMode.Record -> {
                val elapsed = now - recordStarted
                next = next.copy(elapsedMs = elapsed, recordingPeak = calibrationPeak(elapsed, speech))
                if (elapsed >= RECORD) {
                    next = next.copy(mode = MicTestMode.Analyze)
                    stepJob = scope.launch {
                        delay(ANALYZE)
                        micFlow.update { if (it.mode == MicTestMode.Analyze) it.copy(mode = MicTestMode.Ready, recommendation = RECOMMENDATION) else it }
                    }
                }
            }
            else -> Unit
        }
        if (connected) next = next.copy(callPeak = if (voice.muted || voice.deafened) 0 else speech)
        val config = configFlow.value
        val heard = when {
            test.mode == MicTestMode.Monitor -> next.monitorPeak
            connected -> next.callPeak
            else -> 0
        }
        if (heard * config.volume / 100 >= 10) lastVoice = now
        val monitoring = next.mode == MicTestMode.Monitor
        val status = when {
            (monitoring || connected) && config.volume == 0 -> MicStatus.ZeroVolume
            connected && voice.deafened -> MicStatus.Deafened
            connected && voice.muted -> MicStatus.Muted
            connected && call?.microphoneError != null -> MicStatus.Unavailable
            next.error != null -> MicStatus.AdjustmentFailed
            monitoring || connected -> if (now - lastVoice < VOICE_HOLD) MicStatus.Good else MicStatus.Listening
            else -> MicStatus.Idle
        }
        micFlow.value = next.copy(status = status)
        val selected = settingsFlow.value
        val inUse = monitoring || next.mode == MicTestMode.Record || connected
        audioFlow.update {
            it.copy(
                inUse = inUse,
                activeInput = if (inUse) selected.selectedInputDevice?.takeIf { name -> name in INPUTS } ?: INPUTS[0] else null,
                activeOutput = if (inUse) selected.selectedOutputDevice?.takeIf { name -> name in OUTPUTS } ?: OUTPUTS[0] else null,
                reconnecting = voice.phase == VoicePhase.Connecting || call?.phase == CallPhase.Connecting || call?.phase == CallPhase.Reconnecting,
            )
        }
        if (polling && now - lastStats >= STATS_EVERY) {
            lastStats = now
            statsFlow.value = sampleStats(voice)
        }
    }

    /** Someone talking: a sentence's envelope with silence between. */
    private fun speech(now: Long): Int {
        val phase = (now % SENTENCE).toDouble() / SENTENCE
        if (phase > 0.7) return Random.nextInt(0, 6)
        val envelope = sin(phase / 0.7 * PI)
        val syllables = (sin(now / 90.0) + 1) / 2
        return (envelope * syllables * 820 + Random.nextInt(0, 40)).roundToInt().coerceIn(0, 1000)
    }

    private fun calibrationPeak(elapsed: Long, speech: Int): Int = when {
        elapsed < 1_500 || elapsed >= 13_500 -> Random.nextInt(3, 18)
        elapsed < 7_500 -> speech
        else -> speech / 3
    }

    // Video.

    private val cameraFlow = MutableStateFlow<List<CameraDevice>>(emptyList())
    override val cameras: StateFlow<List<CameraDevice>> = cameraFlow.asStateFlow()

    override fun refreshCameras() {
        scope.launch {
            delay(SHORT)
            cameraFlow.value = listOf(CameraDevice("0", "Back camera"), CameraDevice("1", "Front camera"))
        }
    }

    override fun setCamera(id: String?) = settingsFlow.update { it.copy(cameraDeviceId = id) }
    override fun setCameraQuality(height: Int, fps: Int) = settingsFlow.update {
        it.copy(cameraHeight = if (height in CAMERA_HEIGHTS) height else 720, cameraFps = if (fps in CAMERA_RATES) fps else 30)
    }
    override fun setScreenshareQuality(id: String) = settingsFlow.update { it.copy(screenshareQuality = id) }
    override fun setScreenshareAudio(on: Boolean) = settingsFlow.update { it.copy(screenshareAudio = on) }
    override fun setScreenshareAdaptiveQuality(on: Boolean) = settingsFlow.update { it.copy(screenshareAdaptiveQuality = on) }

    // Diagnostics.

    private val statsFlow = MutableStateFlow(MediaStats())
    override val mediaStats: StateFlow<MediaStats> = statsFlow.asStateFlow()
    private var polling = false
    private var lastStats = 0L

    override fun setStatsPolling(enabled: Boolean) {
        polling = enabled
        if (!enabled) statsFlow.value = MediaStats()
    }

    private fun sampleStats(voice: MyVoice): MediaStats {
        if (voice.phase != VoicePhase.Connected) return MediaStats()
        val jitter = Random.nextDouble(8.0, 30.0)
        return MediaStats(
            voice = listOf(
                TrackStats.Inbound("ana", 0.4, Random.nextDouble(0.0, 2.0), Random.nextLong(0, 4), Random.nextDouble(0.0, 1.5), jitter, 60.0 + jitter, 3),
                TrackStats.Unavailable("bruno"),
                TrackStats.Outbound("you", Random.nextInt(40, 66), 50, settingsFlow.value.voiceBitrateKbps, if (Random.nextBoolean()) 0.2 else null),
            ).sortedBy { it.name },
            screenOut = if (voice.sharing) SCREEN_OUT else null,
            screenIn = SCREEN_IN,
            nativeScreenShare = voice.sharing,
        )
    }

    private var recording: String? = null

    override fun callRecordingFolder(): String? = recording

    override fun startCallRecording(): Result<String> {
        val stamp = String.format(Locale.ROOT, "%1\$tY%1\$tm%1\$td-%1\$tH%1\$tM%1\$tS", System.currentTimeMillis())
        val folder = "/data/user/0/${BuildConfig.APPLICATION_ID}/no_backup/discordia/voice-recordings/$stamp"
        recording = folder
        return Result.success(folder)
    }

    override fun stopCallRecording() {
        recording = null
    }

    /** `xdg-open` does not exist on Android, so this is what the Dioxus build answers too. */
    override fun openCallRecordingFolder(): Result<Unit> = Result.failure(CoreError("No such file or directory (os error 2)"))

    // Appearance.

    private val appearanceFlow = MutableStateFlow(Appearance())
    override val appearance: StateFlow<Appearance> = appearanceFlow.asStateFlow()

    override fun setTheme(id: String) = appearanceFlow.update { it.copy(theme = id) }
    override fun setAccent(hex: String?) = appearanceFlow.update { it.copy(accent = hex) }
    override fun setKeepMyAccent(on: Boolean) = appearanceFlow.update { it.copy(keepMyAccent = on) }

    override fun setPattern(id: String) {
        dropBackground()
        appearanceFlow.update { it.copy(pattern = id, background = null) }
    }

    override suspend fun setBackgroundImage(path: String): Result<Unit> {
        val kept: Result<String> = withContext(Dispatchers.IO) {
            val source = File(path)
            if (!source.isFile) return@withContext Result.failure(CoreError("Couldn't read that file."))
            if (source.length() > MAX_BACKGROUND_BYTES) return@withContext Result.failure(CoreError("Image too large (max 4 MB)."))
            val target = File(System.getProperty("java.io.tmpdir"), "fake-background-${System.nanoTime()}")
            Result.success(source.copyTo(target, overwrite = true).path)
        }
        return kept.map { file ->
            dropBackground()
            appearanceFlow.update { it.copy(background = file) }
        }
    }

    override fun removeBackgroundImage() {
        dropBackground()
        appearanceFlow.update { it.copy(background = null) }
    }

    private fun dropBackground() {
        appearanceFlow.value.background?.let { File(it).delete() }
    }

    override fun setBackgroundDim(percent: Int) = appearanceFlow.update { it.copy(backgroundDim = percent.coerceIn(0, 90)) }
    override fun setTextSize(percent: Int) = appearanceFlow.update { it.copy(textSizePercent = percent.coerceIn(80, 140)) }
    override fun setEmojiSize(percent: Int) = appearanceFlow.update { it.copy(emojiSizePercent = percent.coerceIn(50, 250)) }
    override fun setReactionSize(percent: Int) = appearanceFlow.update { it.copy(reactionSizePercent = percent.coerceIn(50, 250)) }

    // The profile editor.

    private val profiles = HashMap<String, ProfileDraft>()

    override suspend fun profileEditing(): ProfileEditing? {
        val me = host.me() ?: return null
        if (host.session.value == null) return null
        val draft = profiles[me.pubkey] ?: ProfileDraft(
            name = me.displayName,
            avatar = FakeMedia.avatarOf(me.pubkey),
            banner = FakeMedia.bannerOf(me.pubkey),
            bio = "",
            status = "online",
            customStatus = "",
            showCrown = true,
            showOperator = true,
        )
        return ProfileEditing(
            draft.copy(name = me.displayName),
            canRename = true,
            ownsGuild = host.ownsGuild(),
            operator = host.session.value?.isOperator == true,
        )
    }

    override suspend fun saveProfile(draft: ProfileDraft): Result<Unit> {
        val me = host.me() ?: return Result.failure(CoreError("Sign in first."))
        val name = truncateUsername(draft.name.trim()).trim().ifEmpty { "anonymous" }
        if (name != me.displayName) host.rename(name)
        profiles[me.pubkey] = draft.copy(name = name, bio = draft.bio.trim().take(280), customStatus = draft.customStatus.trim().take(80))
        return Result.success(Unit)
    }

    override val savedEmoji: StateFlow<List<CustomEmoji>> get() = host.savedEmoji

    override suspend fun cropSource(path: String, shape: CropShape): Result<CropSource> = withContext(Dispatchers.IO) {
        val file = File(path)
        val limit = if (shape == CropShape.Square) AVATAR_INPUT else BANNER_INPUT
        if (file.length() > limit) {
            val megabytes = String.format(Locale.ROOT, "%.1f", file.length() / 1_000_000.0)
            return@withContext Result.failure(CoreError("That image is $megabytes MB — too big to upload. $IMAGE_HELP"))
        }
        val bounds = BitmapFactory.Options().apply { inJustDecodeBounds = true }
        BitmapFactory.decodeFile(path, bounds)
        if (bounds.outWidth <= 0 || bounds.outHeight <= 0) return@withContext Result.failure(CoreError("That's not a supported image."))
        val turned = rotation(path) % 180 != 0
        val animated = file.inputStream().use { input -> ByteArray(4).also { input.read(it) }.decodeToString() == "GIF8" }
        Result.success(
            CropSource(
                width = if (turned) bounds.outHeight else bounds.outWidth,
                height = if (turned) bounds.outWidth else bounds.outHeight,
                animated = animated,
            ),
        )
    }

    /** Decoded within 4096 px and turned upright, then the rectangle drawn onto the output; past the edges stays clear. */
    override suspend fun cropImage(path: String, shape: CropShape, rect: CropRect): Result<CroppedImage> = withContext(Dispatchers.IO) {
        val bounds = BitmapFactory.Options().apply { inJustDecodeBounds = true }
        BitmapFactory.decodeFile(path, bounds)
        var sample = 1
        while (max(bounds.outWidth, bounds.outHeight) / sample > DECODE_EDGE) sample *= 2
        val decoded = BitmapFactory.decodeFile(path, BitmapFactory.Options().apply { inSampleSize = sample })
            ?: return@withContext Result.failure(CoreError("Couldn't process that image: unreadable"))
        val degrees = rotation(path)
        val upright = if (degrees == 0) decoded else Bitmap.createBitmap(decoded, 0, 0, decoded.width, decoded.height, Matrix().apply { postRotate(degrees.toFloat()) }, true)
        val (width, height) = when (shape) {
            CropShape.Square -> 512 to 512
            CropShape.Sticker -> 160 to 160
            CropShape.Banner -> 1024 to 341
        }
        val output = Bitmap.createBitmap(width, height, Bitmap.Config.ARGB_8888)
        val scale = width / (rect.width / sample)
        val sx = rect.x / sample
        val sy = rect.y / sample
        val left = max(0.0, sx)
        val top = max(0.0, sy)
        val right = min(upright.width.toDouble(), sx + rect.width / sample)
        val bottom = min(upright.height.toDouble(), sy + rect.height / sample)
        if (right > left && bottom > top) {
            Canvas(output).drawBitmap(
                upright,
                Rect(left.toInt(), top.toInt(), right.toInt(), bottom.toInt()),
                RectF(((left - sx) * scale).toFloat(), ((top - sy) * scale).toFloat(), ((right - sx) * scale).toFloat(), ((bottom - sy) * scale).toFloat()),
                Paint(Paint.FILTER_BITMAP_FLAG),
            )
        }
        val target = File(System.getProperty("java.io.tmpdir"), "fake-crop-${System.nanoTime()}.png")
        target.outputStream().use { output.compress(Bitmap.CompressFormat.PNG, 100, it) }
        Result.success(CroppedImage(target.path, target.length()))
    }

    private fun rotation(path: String): Int = try {
        when (ExifInterface(path).getAttributeInt(ExifInterface.TAG_ORIENTATION, ExifInterface.ORIENTATION_NORMAL)) {
            ExifInterface.ORIENTATION_ROTATE_90 -> 90
            ExifInterface.ORIENTATION_ROTATE_180 -> 180
            ExifInterface.ORIENTATION_ROTATE_270 -> 270
            else -> 0
        }
    } catch (_: Exception) {
        0
    }

    // Your connection.

    private val topologyFlow = MutableStateFlow<Topology?>(null)
    private val topologyView = topologyFlow.asStateFlow()
    override val topology: StateFlow<Topology?>
        get() {
            refreshTopology()
            return topologyView
        }

    /** Read when the dialog opens: the fake's session and voice do not push into it. */
    private fun refreshTopology() {
        val session = host.session.value
        if (session == null) {
            topologyFlow.value = null
            return
        }
        val relayed = session.server.key.startsWith("code:")
        val origin = session.server.route.substringAfter("://")
        val legs = buildList {
            add(
                Leg(
                    what = "channels · members",
                    node = "Server",
                    where = origin,
                    seal = if (relayed) Seal.EndToEnd else Seal.InTransit,
                    note = if (relayed) {
                        "Carried by the rendezvous relay. It forwards ciphertext and sees only the two keys — but it, not the host, learns your address."
                    } else {
                        "TLS to a proxy in front of the gateway. The proxy's operator — usually the server's — can read this leg. Nobody else on the path can."
                    },
                    holdsDb = true,
                    travels = true,
                    via = if (relayed) "via relay" else null,
                ),
            )
            add(
                Leg(
                    what = "direct messages",
                    node = "Nostr relays",
                    where = "${RELAYS[0]} and ${RELAYS.size - 1} more",
                    seal = Seal.EndToEnd,
                    note = "Nostr relays, never the gateway. Sealed to the recipient's key and wrapped again so the relay cannot see who sent it. The relay stores the ciphertext and cannot be made to forget it.",
                    holdsDb = false,
                    travels = true,
                    via = null,
                ),
            )
            if (host.voice.value.channelId != null) {
                add(
                    Leg(
                        what = "voice · screen",
                        node = "SFU",
                        where = "the SFU this server uses",
                        seal = Seal.EndToEnd,
                        note = "Frames are encrypted before they leave. The SFU forwards what it cannot decrypt — including one you run yourself.",
                        holdsDb = false,
                        travels = true,
                        via = null,
                    ),
                )
            }
            add(
                Leg(
                    what = "your key",
                    node = "Stays here",
                    where = "never sent",
                    seal = Seal.Local,
                    note = "The private half never leaves. It signs a login for the exact address you dialled, so a signature for one server is useless to another.",
                    holdsDb = false,
                    travels = false,
                    via = null,
                ),
            )
        }
        topologyFlow.value = Topology(
            you = "this client",
            database = "On the server's disk, not yours. Messages live only in its database (this client holds what it fetched, in memory).",
            legs = legs,
        )
    }

    // Updates.

    private val updateFlow = MutableStateFlow(UpdateState(installedVersion = BuildConfig.VERSION_NAME))
    override val updates: StateFlow<UpdateState> = updateFlow.asStateFlow()
    private var downloadJob: Job? = null

    override fun checkForUpdate() {
        val state = updateFlow.value
        if (state.check == UpdateCheck.Searching || (state.phase != UpdatePhase.Offered && state.phase != UpdatePhase.Failed)) return
        updateFlow.update { it.copy(check = UpdateCheck.Searching) }
        scope.launch {
            delay(CHECKING)
            updateFlow.update {
                val fresh = it.availableVersion != OFFER
                it.copy(
                    availableVersion = OFFER,
                    releaseUrl = "https://github.com/ssotomayor/discordia/releases/tag/$OFFER",
                    downloadable = true,
                    check = UpdateCheck.Idle,
                    checkError = null,
                    lastChecked = System.currentTimeMillis(),
                    dismissed = it.dismissed && !fresh,
                )
            }
        }
    }

    override fun downloadUpdate() {
        val state = updateFlow.value
        if (state.check == UpdateCheck.Searching || !state.downloadable || (state.phase != UpdatePhase.Offered && state.phase != UpdatePhase.Failed)) return
        updateFlow.update { it.copy(phase = UpdatePhase.Downloading, phaseError = null, installError = null, downloaded = 0, total = DOWNLOAD_BYTES, dismissed = false) }
        downloadJob = scope.launch {
            var got = 0L
            while (got < DOWNLOAD_BYTES) {
                delay(DOWNLOAD_STEP)
                got = min(DOWNLOAD_BYTES, got + DOWNLOAD_BYTES / 40)
                updateFlow.update { it.copy(downloaded = got) }
            }
            updateFlow.update { it.copy(phase = UpdatePhase.Ready) }
        }
    }

    override fun cancelUpdateDownload() {
        if (updateFlow.value.phase != UpdatePhase.Downloading) return
        downloadJob?.cancel()
        updateFlow.update { it.copy(phase = UpdatePhase.Offered, downloaded = 0, total = null) }
    }

    /** A debug build may not install, so the platform refuses as `Updater.install` does and the download stays. */
    override fun installUpdate() {
        val state = updateFlow.value
        if (state.inCall || state.phase != UpdatePhase.Ready) return
        updateFlow.update { it.copy(installError = null, phase = UpdatePhase.Leaving) }
        host.leaveSession()
        scope.launch {
            delay(SHORT)
            updateFlow.update { it.copy(phase = UpdatePhase.Installing) }
            delay(CHECKING)
            updateFlow.update { it.copy(phase = UpdatePhase.Ready, installError = "Android update installation is unavailable.") }
        }
    }

    override fun dismissUpdate() = updateFlow.update { it.copy(dismissed = true) }

    init {
        scope.launch {
            while (true) {
                delay(IDLE_TICK)
                if (::host.isInitialized) {
                    val busy = inCall()
                    if (updateFlow.value.inCall != busy) updateFlow.update { it.copy(inCall = busy) }
                }
            }
        }
    }

    private companion object {
        val CAMERA_HEIGHTS = listOf(480, 720, 1080)
        val CAMERA_RATES = listOf(15, 30, 60)
        const val SHORT = 250L
        const val TICK = 30L
        const val IDLE_TICK = 250L
        const val SAMPLE = 3_000L
        const val RECORD = 15_000L
        const val ANALYZE = 1_200L
        const val VOICE_HOLD = 3_000L
        const val SENTENCE = 4_200L
        const val STATS_EVERY = 1_000L
        const val CHECK_AFTER = 1_500L
        const val CHECKING = 1_200L
        const val DOWNLOAD_STEP = 120L
        const val DOWNLOAD_BYTES = 48_234_496L
        const val MAX_BACKGROUND_BYTES = 4_000_000L
        const val AVATAR_INPUT = 8_000_000L
        const val BANNER_INPUT = 10_000_000L
        const val DECODE_EDGE = 4096
        const val OFFER = "v0.1.0-pre.901"
        const val IMAGE_HELP = "PNG, JPEG, GIF or WebP. Originals: avatars up to 8 MB, banners up to 10 MB. Up to 2 MiB once cropped."

        val INPUTS = listOf("Built-in microphone", "USB headset")
        val OUTPUTS = listOf("Phone speaker", "Bluetooth headphones")
        val RELAYS = listOf("wss://relay.damus.io", "wss://nos.lol", "wss://relay.primal.net")

        val RECOMMENDATION = MicRecommendation(
            profile = MicProfile.Balanced,
            volume = 120,
            threshold = 18,
            keepCurrent = false,
            limitedGain = true,
            backgroundNoise = false,
        )

        val SCREEN_OUT = ScreenStats(
            outbound = true,
            captureWidth = 1280, captureHeight = 720, captureFps = 30.0,
            encodedWidth = 1280, encodedHeight = 720, encodedFps = 29.0,
            codec = "H264", codecImplementation = "MediaCodec", powerEfficient = true,
            qualityLimitationReason = "none", frames = 18_204, packets = 40_112, packetsLost = 3,
            bitrateKbps = 1_850, targetBitrateKbps = 2_500, encodeMs = 4.2,
        )

        val SCREEN_IN = ScreenStats(
            outbound = false,
            encodedWidth = 1920, encodedHeight = 1080, encodedFps = 30.0,
            codec = "VP8", codecImplementation = null, powerEfficient = null,
            frames = 9_120, packets = 22_400, packetsLost = 12, bitrateKbps = 2_100, jitterMs = 6.3,
            reception = ScreenReception(decodeMs = 3.1, droppedPct = 0.4, freezes = 0.0, bufferMs = 85.0),
        )

        /** `Config::normalized`. */
        fun normalized(config: MicConfig) = config.copy(
            threshold = config.threshold.coerceIn(1, 1000),
            volume = config.volume.coerceIn(0, 200),
            suppression = config.suppression.coerceIn(6, 60),
        )

        /** `Config::preset`. */
        fun preset(config: MicConfig, profile: MicProfile): MicConfig {
            if (profile == MicProfile.Custom) return config.copy(profile = profile)
            return config.copy(
                profile = profile,
                echo = !config.headphones,
                highPass = profile != MicProfile.Natural,
                gate = profile != MicProfile.Natural,
                threshold = 10,
                agc = false,
                denoise = profile != MicProfile.Natural,
                suppression = if (profile == MicProfile.Noisy) 30 else 15,
            )
        }
    }
}
