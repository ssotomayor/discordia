package com.discordia.app.core

import android.graphics.Bitmap
import android.graphics.Canvas
import android.graphics.Color
import android.graphics.Paint
import com.discordia.app.model.BroadcasterRates
import com.discordia.app.model.CameraPreview
import com.discordia.app.model.ChannelKind
import com.discordia.app.model.InviteCandidate
import com.discordia.app.model.MyShare
import com.discordia.app.model.SoundboardSound
import com.discordia.app.model.StreamAudio
import com.discordia.app.model.VideoKind
import com.discordia.app.model.VideoState
import com.discordia.app.model.VideoTile
import com.discordia.app.model.VoiceInviteDialog
import com.discordia.app.model.VoiceOccupant
import com.discordia.app.model.VoicePhase
import com.discordia.app.ui.voice.invitePeers
import java.io.ByteArrayOutputStream
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.Job
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.SharingStarted
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.flow.combine
import kotlinx.coroutines.flow.stateIn
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext

/**
 * [FakeCore]'s calls beyond the voice state: video, the soundboard, the camera preview and voice
 * invites, with a script that moves the call along while it is up.
 */
internal class FakeVoice(
    private val scope: CoroutineScope,
    private val workspace: FakeWorkspace,
    private val myName: () -> String?,
    private val contacts: () -> List<String>,
    private val toast: (String) -> Unit,
) {
    private class Track(var requested: Boolean = false, var ready: Boolean = false, var stalled: Boolean = false, var health: String = "", var quality: String = "")

    private val tracks = HashMap<String, Track>()
    private val streamVolumes = HashMap<String, Int>()
    private val streamMuted = HashSet<String>()
    private val favorites = HashSet<String>()
    private var loaded = false
    private var slowReady = false
    private var share: MyShare? = null
    private var selfFrames = 0L
    private var selfHealth = ""

    private val videoFlow = MutableStateFlow(VideoState())
    val video: StateFlow<VideoState> = videoFlow.asStateFlow()
    private val previewFlow = MutableStateFlow<CameraPreview?>(null)
    val preview: StateFlow<CameraPreview?> = previewFlow.asStateFlow()
    private val streamAudioFlow = MutableStateFlow<List<StreamAudio>>(emptyList())
    val streamAudio: StateFlow<List<StreamAudio>> = streamAudioFlow.asStateFlow()
    private val soundsFlow = MutableStateFlow<List<SoundboardSound>>(emptyList())
    val sounds: StateFlow<List<SoundboardSound>> = soundsFlow.asStateFlow()
    /** The open invitation dialog's channel, who it queued, and whether the last send was refused. */
    private data class Inviting(val channelId: String?, val queued: Set<String>, val error: Boolean, val codeKnown: Boolean)

    private val inviting = MutableStateFlow(Inviting(null, emptySet(), error = false, codeKnown = false))

    private var script: Job? = null
    private var previewJob: Job? = null
    private var cameraJob: Job? = null
    private var shareJob: Job? = null
    private var inviteJob: Job? = null

    init {
        scope.launch { workspace.occupants.collect { publish() } }
        scope.launch { workspace.voice.collect { publish() } }
    }

    /** The call connected: people talk, someone starts a stream, a camera comes on, a stream stalls and recovers. */
    fun connected() {
        script?.cancel()
        script = scope.launch {
            var tick = 0
            while (true) {
                delay(SPEAK)
                tick++
                val others = workspace.othersInCall()
                others.forEachIndexed { i, pubkey -> workspace.setSpeaking(pubkey, (tick + i) % 3 == 0) }
                when (tick) {
                    4 -> others.firstOrNull { !workspace.isSharing(it) }?.let { workspace.setSharing(it, true) }
                    6 -> others.getOrNull(1)?.let { pubkey -> chip(pubkey, "applause") }
                    8 -> others.lastOrNull { !workspace.hasCamera(it) }?.let { workspace.setCamera(it, true) }
                    12 -> firstWatchedScreen()?.apply {
                        stalled = true
                        health = "waiting-video"
                    }
                    16 -> firstWatchedScreen()?.apply {
                        stalled = false
                        health = ""
                    }
                    20 -> firstWatchedScreen()?.quality = "receiver"
                    26 -> firstWatchedScreen()?.quality = ""
                }
                publish()
            }
        }
    }

    fun left() {
        script?.cancel()
        cameraJob?.cancel()
        shareJob?.cancel()
        tracks.clear()
        share = null
        loaded = false
        slowReady = false
        publish()
    }

    fun toggleCamera() {
        val voice = workspace.voice.value
        cameraJob?.cancel()
        if (voice.cameraOn || voice.cameraStarting) {
            workspace.updateVoice { it.copy(cameraOn = false, cameraStarting = false) }
            return
        }
        if (voice.channelId == null) return
        workspace.updateVoice { it.copy(cameraStarting = true) }
        cameraJob = scope.launch {
            delay(CAMERA_START)
            workspace.updateVoice { it.copy(cameraOn = true, cameraStarting = false) }
        }
    }

    fun toggleShare(preset: String) {
        shareJob?.cancel()
        if (workspace.voice.value.sharing) {
            share = null
            workspace.updateVoice { it.copy(sharing = false) }
            return
        }
        if (workspace.voice.value.channelId == null) return
        val (width, height, fps) = when (preset) {
            "720" -> Triple(1280, 720, 30)
            "crisp" -> Triple(1920, 1080, 15)
            else -> Triple(1920, 1080, 30)
        }
        share = MyShare(width, height, fps, captureFps = null, codec = null, encoder = null)
        selfFrames = 0
        selfHealth = ""
        workspace.updateVoice { it.copy(sharing = true) }
        shareJob = scope.launch {
            delay(FIRST_FRAME)
            share = share?.copy(captureFps = fps, codec = "H264", encoder = "MediaCodec")
            selfFrames = 1
            publish()
            delay(SHARE_STEADY)
            selfHealth = "local-encoder"
            publish()
            delay(SHARE_STEADY)
            selfHealth = ""
            publish()
        }
    }

    fun setStreamVolume(pubkey: String, percent: Int) {
        streamVolumes[pubkey] = percent.coerceIn(0, 200)
        publish()
    }

    fun setStreamMuted(pubkey: String, muted: Boolean) {
        if (muted) streamMuted += pubkey else streamMuted -= pubkey
        publish()
    }

    fun startPreview(deviceId: String?, height: Int) {
        previewJob?.cancel()
        previewFlow.value = CameraPreview(null, null, null, null)
        val width = when (height) {
            480 -> 854
            1080 -> 1920
            else -> 1280
        }
        previewJob = scope.launch {
            delay(PREVIEW_OPEN)
            var frame = 0
            while (true) {
                val bytes = withContext(Dispatchers.Default) { previewFrame(frame, deviceId == "1") }
                previewFlow.value = CameraPreview(bytes, width, height, null)
                frame++
                delay(PREVIEW_FRAME)
            }
        }
    }

    fun stopPreview() {
        previewJob?.cancel()
        previewFlow.value = null
    }

    fun playSound(soundId: String) {
        val voice = workspace.voice.value
        if (voice.phase != VoicePhase.Connected || voice.deafened) return
        val sound = soundsFlow.value.firstOrNull { it.id == soundId && it.ready } ?: return
        if (sound.name == BROKEN) {
            toast("Couldn't play ${sound.name}: unsupported audio format")
            return
        }
        workspace.occupants.value.firstOrNull { it.isSelf }?.let { chip(it.pubkey, sound.name) }
    }

    fun setFavorite(soundId: String, favorite: Boolean) {
        if (favorite) favorites += soundId else favorites -= soundId
        publish()
    }

    fun openInvite(channelId: String) {
        inviteJob?.cancel()
        inviting.value = Inviting(channelId, emptySet(), error = false, codeKnown = false)
        inviteJob = scope.launch {
            delay(INVITE_CODE)
            inviting.value = inviting.value.copy(codeKnown = true)
        }
    }

    fun inviteDialog(channelId: String, query: String): StateFlow<VoiceInviteDialog> =
        combine(inviting, workspace.voice, workspace.channels) { state, _, _ -> inviteDialogOf(channelId, query, state) }
            .stateIn(scope, SharingStarted.WhileSubscribed(), inviteDialogOf(channelId, query, inviting.value))

    /** Jun's relays never take an invitation here, so the dialog's refusal can be seen. */
    fun sendInvite(channelId: String, pubkey: String): Result<Unit> {
        val state = inviting.value.takeIf { it.channelId == channelId } ?: Inviting(channelId, emptySet(), error = false, codeKnown = true)
        if (pubkey in state.queued) return Result.success(Unit)
        val person = inviteDialogOf(channelId, "", state).people.firstOrNull { it.pubkey == pubkey && it.canSend }
            ?: return Result.success(Unit)
        if (person.name == UNREACHABLE_PEER) {
            inviting.value = state.copy(error = true)
            return Result.failure(CoreError("Could not queue the invitation. Try again."))
        }
        inviting.value = state.copy(queued = state.queued + pubkey, error = false)
        return Result.success(Unit)
    }

    /** `voice_invite_dialog`: contacts, DMs and members who may enter, never me or a bot. */
    private fun inviteDialogOf(channelId: String, query: String, state: Inviting): VoiceInviteDialog {
        val mine = state.takeIf { it.channelId == channelId } ?: Inviting(channelId, emptySet(), error = false, codeKnown = false)
        val channel = workspace.channel(channelId)
        val members = channel?.let { workspace.membersOf(it.guildId) }.orEmpty()
        val self = members.firstOrNull { it.isSelf }
        val available = channel != null && channel.kind == ChannelKind.Voice &&
            workspace.voice.value.channelId == channelId && self != null && !self.bot
        if (channel == null || !available) return VoiceInviteDialog(anyQueued = mine.queued.isNotEmpty(), error = mine.error)
        val access = channel.access
        val guild = workspace.guilds.value.firstOrNull { it.id == channel.guildId }
        val code = INVITE_CODE_TEXT.takeIf { mine.codeKnown }
        val keys = (contacts() + workspace.dms.value.map { it.peerPubkey } + members.filter { !it.bot }.map { it.pubkey })
            .distinct()
            .filter { it != self?.pubkey }
        val candidates = keys.mapNotNull { key ->
            val member = members.firstOrNull { it.pubkey == key }
            val allowed = when {
                member == null -> access == null && guild?.can?.invite == true
                access == null -> true
                else -> key in access.users || member.roles.any { it in access.roles } || key == guild?.ownerPubkey
            }
            if (!allowed) return@mapNotNull null
            InviteCandidate(
                pubkey = key,
                name = workspace.nameOf(key),
                discriminator = key.takeLast(4),
                avatar = FakeMedia.avatarOf(key),
                canSend = member != null || code != null,
                queued = key in mine.queued,
            )
        }
        return VoiceInviteDialog(
            available = true,
            channelName = channel.name,
            restricted = access != null,
            people = invitePeers(candidates, query),
            address = INVITE_ADDRESS,
            code = code,
            needsAddress = false,
            fetchingCode = code == null && guild?.can?.invite == true,
            anyQueued = mine.queued.isNotEmpty(),
            error = mine.error,
        )
    }

    private fun firstWatchedScreen(): Track? =
        workspace.occupants.value.firstOrNull { !it.isSelf && it.sharing && it.watchingScreen }?.let { tracks["screen:${it.pubkey}"] }

    private fun chip(pubkey: String, sound: String) {
        workspace.setSound(pubkey, sound)
        scope.launch {
            delay(CHIP_SHOWN_FOR)
            if (workspace.occupants.value.firstOrNull { it.pubkey == pubkey }?.recentSound == sound) workspace.setSound(pubkey, null)
        }
    }

    private fun publish() {
        val voice = workspace.voice.value
        val inCall = voice.phase == VoicePhase.Connected && voice.channelId != null
        val here = workspace.occupants.value.filter { it.channelId == voice.channelId }
        val me = here.firstOrNull { it.isSelf }
        val tiles = mutableListOf<VideoTile>()
        if (inCall) {
            for (o in here) {
                if (o.isSelf) continue
                if (o.sharing) tiles += remote(o, VideoKind.Screen, o.watchingScreen, here)
                if (o.camera) tiles += remote(o, VideoKind.Camera, o.watchingCamera, here)
            }
            if (me != null && voice.sharing) {
                tiles += VideoTile(
                    me.pubkey, me.name, VideoKind.Screen, isSelf = true, watching = false,
                    hasTrack = selfFrames > 0, stalled = false,
                    width = if (selfFrames > 0) share?.selectedWidth ?: 0 else 0,
                    height = if (selfFrames > 0) share?.selectedHeight ?: 0 else 0,
                    fps = if (selfFrames > 0) share?.selectedFps ?: 0 else 0,
                    frames = selfFrames,
                    health = selfHealth,
                    viewers = viewersOf(me.pubkey, here),
                )
            }
            if (me != null && voice.cameraOn) {
                tiles += VideoTile(me.pubkey, me.name, VideoKind.Camera, isSelf = true, watching = false, hasTrack = true, stalled = false, width = 1280, height = 720, fps = 30, frames = 1)
            }
        }
        videoFlow.value = VideoState(tiles, share.takeIf { voice.sharing })
        streamAudioFlow.value = if (!inCall) emptyList() else here.filter { !it.isSelf && it.sharing }.map { o ->
            val volume = streamVolumes[o.pubkey] ?: 100
            val muted = o.pubkey in streamMuted
            val gain = if (o.watchingScreen && !muted && !voice.deafened) volume / 100f else 0f
            StreamAudio(o.pubkey, o.name, volume, muted, gain)
        }
        publishSounds(inCall)
    }

    private fun remote(o: VoiceOccupant, kind: VideoKind, watching: Boolean, here: List<VoiceOccupant>): VideoTile {
        val key = (if (kind == VideoKind.Screen) "screen:" else "camera:") + o.pubkey
        val track = tracks.getOrPut(key) { Track() }
        if (!watching) {
            track.requested = false
            track.ready = false
        } else if (!track.requested) {
            track.requested = true
            scope.launch {
                delay(FIRST_FRAME)
                if (track.requested) {
                    track.ready = true
                    publish()
                }
            }
        }
        val screen = kind == VideoKind.Screen
        val live = track.ready && !track.stalled
        return VideoTile(
            pubkey = o.pubkey,
            name = o.name,
            kind = kind,
            isSelf = false,
            watching = watching,
            hasTrack = track.ready,
            stalled = track.stalled,
            width = if (live) (if (screen) 1920 else 640) else 0,
            height = if (live) (if (screen) 1080 else 360) else 0,
            fps = if (live) 30 else 0,
            frames = if (track.ready) 1 else 0,
            health = track.health,
            quality = track.quality,
            viewers = if (screen) viewersOf(o.pubkey, here) else emptyList(),
            hasAudio = screen && o.pubkey.hashCode() % 2 == 0,
            broadcaster = if (track.health.isNotEmpty()) BroadcasterRates(2_400, 6_000, 8_000) else null,
        )
    }

    /** Me when I watch, and everyone whose key happens to be odd, as `screen_viewer_names` lists them. */
    private fun viewersOf(sharer: String, here: List<VoiceOccupant>): List<String> = here
        .filter { it.pubkey != sharer && ((it.isSelf && it.watchingScreen) || (!it.isSelf && it.pubkey.last().code % 2 == 1)) }
        .map { if (it.isSelf) myName() ?: it.name else it.name }
        .sorted()

    private fun publishSounds(inCall: Boolean) {
        if (!inCall) {
            soundsFlow.value = emptyList()
            return
        }
        if (!loaded) {
            loaded = true
            scope.launch {
                delay(SOUND_LOAD)
                slowReady = true
                publish()
            }
        }
        soundsFlow.value = SOUNDS.mapIndexed { i, (name, emoji) ->
            SoundboardSound("sound-$i", name, emoji, ready = name != SLOW || slowReady, favorite = "sound-$i" in favorites)
        }
    }

    /** A moving gradient, as a phone camera's preview would move. */
    private fun previewFrame(frame: Int, front: Boolean): ByteArray {
        val bitmap = Bitmap.createBitmap(PREVIEW_W, PREVIEW_H, Bitmap.Config.ARGB_8888)
        val canvas = Canvas(bitmap)
        val hue = ((frame * 6) % 360).toFloat()
        canvas.drawColor(Color.HSVToColor(floatArrayOf(hue, 0.5f, if (front) 0.5f else 0.35f)))
        val paint = Paint(Paint.ANTI_ALIAS_FLAG).apply { color = 0x66FFFFFF }
        canvas.drawCircle(PREVIEW_W * (0.3f + 0.4f * ((frame % 20) / 20f)), PREVIEW_H / 2f, PREVIEW_H / 4f, paint)
        val out = ByteArrayOutputStream()
        bitmap.compress(Bitmap.CompressFormat.JPEG, 70, out)
        bitmap.recycle()
        return out.toByteArray()
    }

    private companion object {
        const val SPEAK = 1_600L
        const val CAMERA_START = 800L
        const val FIRST_FRAME = 1_200L
        const val SHARE_STEADY = 12_000L
        const val PREVIEW_OPEN = 600L
        const val PREVIEW_FRAME = 200L
        const val PREVIEW_W = 160
        const val PREVIEW_H = 90
        const val SOUND_LOAD = 1_500L
        const val CHIP_SHOWN_FOR = 3_000L
        const val INVITE_CODE = 900L
        const val INVITE_CODE_TEXT = "amber-otter-17"
        const val INVITE_ADDRESS = "purple-fox-42"
        const val UNREACHABLE_PEER = "jun"
        const val SLOW = "drumroll"
        const val BROKEN = "dial-up"

        val SOUNDS = listOf(
            "airhorn" to "📯",
            "applause" to "👏",
            SLOW to "🥁",
            "sad trombone" to "🎺",
            "crickets" to "🦗",
            "tada" to ":party:",
            BROKEN to null,
        )
    }
}
