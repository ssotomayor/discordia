package com.discordia.app.core.mapping

import com.discordia.app.model.BackupSummary
import com.discordia.app.model.BlobServers
import com.discordia.app.model.CameraPreview
import com.discordia.app.model.CallOutcome
import com.discordia.app.model.CallPhase
import com.discordia.app.model.CallRecord
import com.discordia.app.model.ConnectionStatus
import com.discordia.app.model.Contact
import com.discordia.app.model.DirectoryAnswer
import com.discordia.app.model.DmCall
import com.discordia.app.model.DmLast
import com.discordia.app.model.DmRow
import com.discordia.app.model.FoundIdentity
import com.discordia.app.model.GeoPoint
import com.discordia.app.model.Identity
import com.discordia.app.model.InviteCandidate
import com.discordia.app.model.KnownGuild
import com.discordia.app.model.KnownServer
import com.discordia.app.model.LastSession
import com.discordia.app.model.MyShare
import com.discordia.app.model.MyVoice
import com.discordia.app.model.PublicHost
import com.discordia.app.model.RelayCount
import com.discordia.app.model.Selection
import com.discordia.app.model.Session
import com.discordia.app.model.SoundboardSound
import com.discordia.app.model.StreamAudio
import com.discordia.app.model.VideoKind
import com.discordia.app.model.VideoState
import com.discordia.app.model.VideoTile
import com.discordia.app.model.VoiceInviteDialog
import com.discordia.app.model.VoiceOccupant
import com.discordia.app.model.VoicePhase
import com.discordia.app.model.VoiceSignal
import com.discordia.app.ffi.BackupSummary as FfiBackupSummary
import com.discordia.app.ffi.BlobServers as FfiBlobServers
import com.discordia.app.ffi.CameraPreview as FfiCameraPreview
import com.discordia.app.ffi.CallOutcome as FfiCallOutcome
import com.discordia.app.ffi.CallPhase as FfiCallPhase
import com.discordia.app.ffi.CallRecord as FfiCallRecord
import com.discordia.app.ffi.ConnectionStatus as FfiConnectionStatus
import com.discordia.app.ffi.Contact as FfiContact
import com.discordia.app.ffi.DirectoryAnswer as FfiDirectoryAnswer
import com.discordia.app.ffi.DmCall as FfiDmCall
import com.discordia.app.ffi.DmLast as FfiDmLast
import com.discordia.app.ffi.DmRow as FfiDmRow
import com.discordia.app.ffi.FoundIdentity as FfiFoundIdentity
import com.discordia.app.ffi.Health as FfiHealth
import com.discordia.app.ffi.Identity as FfiIdentity
import com.discordia.app.ffi.InviteCandidate as FfiInviteCandidate
import com.discordia.app.ffi.KnownServer as FfiKnownServer
import com.discordia.app.ffi.LastSession as FfiLastSession
import com.discordia.app.ffi.PublicHost as FfiPublicHost
import com.discordia.app.ffi.RelayCount as FfiRelayCount
import com.discordia.app.ffi.ScreenStats as FfiScreenStats
import com.discordia.app.ffi.Selection as FfiSelection
import com.discordia.app.ffi.Session as FfiSession
import com.discordia.app.ffi.SoundboardSound as FfiSoundboardSound
import com.discordia.app.ffi.StreamAudio as FfiStreamAudio
import com.discordia.app.ffi.Video as FfiVideo
import com.discordia.app.ffi.VideoKind as FfiVideoKind
import com.discordia.app.ffi.VideoTile as FfiVideoTile
import com.discordia.app.ffi.Voice as FfiVoice
import com.discordia.app.ffi.VoiceInviteDialog as FfiVoiceInviteDialog
import com.discordia.app.ffi.VoiceOccupant as FfiVoiceOccupant
import com.discordia.app.ffi.VoicePhase as FfiVoicePhase

/** What a command the core has no export for yet answers with, in the client's English. */
const val NOT_YET = "Not available in this build yet."

fun foundIdentity(f: FfiFoundIdentity) = FoundIdentity(f.pubkey, f.npub, f.displayName)

fun identity(i: FfiIdentity) = Identity(i.pubkey, i.npub, i.displayName, i.hasPhrase, i.avatar)

fun relayCount(r: FfiRelayCount) = RelayCount(r.up.toInt(), r.total.toInt())

fun knownServer(s: FfiKnownServer) = KnownServer(
    s.key,
    s.label,
    s.route,
    s.guilds.map { KnownGuild(it.id, it.name, it.icon, it.iconImage) },
)

fun session(s: FfiSession) = Session(knownServer(s.server), s.isOperator)

fun connectionStatus(s: FfiConnectionStatus) = when (s) {
    FfiConnectionStatus.CONNECTING -> ConnectionStatus.Connecting
    FfiConnectionStatus.RECONNECTING -> ConnectionStatus.Reconnecting
    FfiConnectionStatus.READY -> ConnectionStatus.Ready
    FfiConnectionStatus.DISCONNECTED -> ConnectionStatus.Disconnected
}

fun selection(s: FfiSelection) = Selection(s.dmMode, s.guildId, s.channelId)

fun callOutcome(o: FfiCallOutcome) = when (o) {
    FfiCallOutcome.STARTED -> CallOutcome.Started
    FfiCallOutcome.MISSED -> CallOutcome.Missed
    FfiCallOutcome.FAILED -> CallOutcome.Failed
    FfiCallOutcome.BUSY -> CallOutcome.Busy
    FfiCallOutcome.DECLINED -> CallOutcome.Declined
    FfiCallOutcome.ANSWERED -> CallOutcome.Answered
}

fun callRecord(c: FfiCallRecord) = CallRecord(callOutcome(c.outcome), c.outgoing)

fun dmLast(l: FfiDmLast) = DmLast(
    atMillis = l.atMillis,
    mine = l.mine,
    content = l.content,
    plain = l.plain,
    image = l.image,
    call = l.call?.let(::callRecord),
)

fun dmRow(r: FfiDmRow) = DmRow(
    channelId = r.channelId,
    peerPubkey = r.peerPubkey,
    name = r.name,
    unread = r.unread.toInt(),
    muted = r.muted,
    avatar = r.avatar,
    last = r.last?.let(::dmLast),
)

fun contact(c: FfiContact) = Contact(c.pubkey, c.name, c.avatar)

fun lastSession(l: FfiLastSession) = LastSession(l.label)

fun publicHost(h: FfiPublicHost) = PublicHost(
    shortcode = h.shortcode,
    name = h.name,
    description = h.description,
    idleSecs = h.idleSecs.toLong(),
    direct = h.direct,
    location = h.location?.let { GeoPoint(it.lat, it.lon) },
)

fun directoryAnswer(a: FfiDirectoryAnswer) = DirectoryAnswer(a.rendezvous, a.hosts?.map(::publicHost), a.error)

fun blobServers(b: FfiBlobServers) = BlobServers(b.emoji, b.dmFiles, b.choices, b.added)

fun backupSummary(b: FfiBackupSummary) = BackupSummary(b.pubkey, b.displayName, b.protected)

fun callPhase(p: FfiCallPhase) = when (p) {
    FfiCallPhase.INCOMING -> CallPhase.Incoming
    FfiCallPhase.SWITCHING -> CallPhase.Switching
    FfiCallPhase.RINGING -> CallPhase.Ringing
    FfiCallPhase.CONNECTING -> CallPhase.Connecting
    FfiCallPhase.CONNECTED -> CallPhase.Connected
    FfiCallPhase.RECONNECTING -> CallPhase.Reconnecting
}

fun dmCall(c: FfiDmCall) = DmCall(
    callId = c.callId,
    peer = c.peer,
    peerName = c.peerName,
    phase = callPhase(c.phase),
    sinceMillis = c.since,
    microphoneError = c.microphoneError,
    peerVolume = c.peerVolume.toInt(),
    peerMuted = c.peerMuted,
    peerAvatar = c.peerAvatar,
)

fun signal(h: FfiHealth) = when (h) {
    FfiHealth.EXCELLENT -> VoiceSignal.Excellent
    FfiHealth.GOOD -> VoiceSignal.Good
    FfiHealth.POOR -> VoiceSignal.Poor
    FfiHealth.LOST -> VoiceSignal.Lost
}

fun voiceOccupant(o: FfiVoiceOccupant) = VoiceOccupant(
    channelId = o.channelId,
    pubkey = o.pubkey,
    name = o.name,
    isSelf = o.isSelf,
    speaking = o.speaking,
    muted = o.muted,
    deafened = o.deafened,
    camera = o.camera,
    sharing = o.streaming,
    watchingScreen = o.watchingScreen,
    watchingCamera = o.watchingCamera,
    locallyMuted = o.locallyMuted,
    volume = o.volume.toInt(),
    recentSound = o.recentSound,
    signal = o.health?.let(::signal),
    avatar = o.avatar,
    canDisconnect = o.canDisconnect,
    stats = o.stats?.let(::trackStats),
)

/** The call bar: [video] says whether a camera or a share could start here at all. */
fun myVoice(v: FfiVoice, video: FfiVideo?) = MyVoice(
    phase = when (v.phase) {
        FfiVoicePhase.IDLE -> VoicePhase.Idle
        FfiVoicePhase.CONNECTING -> VoicePhase.Connecting
        FfiVoicePhase.CONNECTED -> VoicePhase.Connected
        FfiVoicePhase.ERROR -> VoicePhase.Error
    },
    channelId = v.channelId ?: v.joiningChannelId,
    channelName = v.channelName,
    guildName = v.guildName.orEmpty(),
    connected = v.occupants.toInt(),
    pingMs = v.pingMs?.toInt(),
    bitrateKbps = v.bitrateKbps.toInt(),
    muted = v.muted,
    deafened = v.deafened,
    cameraOn = v.cameraOn,
    cameraStarting = v.cameraStarting,
    cameraAvailable = video?.cameraAvailable ?: false,
    sharing = v.sharing,
    screenAvailable = video?.shareAvailable ?: false,
    soundboardOpen = v.soundboardOpen,
    error = v.error ?: video?.error,
    dmCall = v.dmCall,
)

fun videoKind(k: FfiVideoKind) = when (k) {
    FfiVideoKind.CAMERA -> VideoKind.Camera
    FfiVideoKind.SCREEN -> VideoKind.Screen
}

/** [audio] says whether a screen carries sound; the broadcaster's rates are not exported (gap(#566)): none drawn. */
fun videoTile(t: FfiVideoTile, audio: FfiStreamAudio? = null) = VideoTile(
    pubkey = t.pubkey,
    name = t.name,
    kind = videoKind(t.kind),
    isSelf = t.isSelf,
    watching = t.watching,
    hasTrack = t.hasTrack,
    stalled = t.stalled,
    width = t.width?.toInt() ?: 0,
    height = t.height?.toInt() ?: 0,
    fps = t.fps?.let { Math.round(it).toInt() } ?: 0,
    frames = t.frames.toLong(),
    health = t.health.orEmpty(),
    quality = t.quality.orEmpty(),
    viewers = t.viewers,
    hasAudio = audio?.hasAudio ?: false,
)

/** Its level and mute are drawn from here; whether it carries audio rides on its tile. */
fun streamAudio(a: FfiStreamAudio) = StreamAudio(a.pubkey, a.name, a.volume.toInt(), a.muted, a.gain)

/**
 * A screen's audio is the stream bar's ([streams]); my share's measured numbers come with
 * [screenOut], which the core holds only while stats are polled.
 */
fun videoState(v: FfiVideo, streams: List<FfiStreamAudio> = emptyList(), screenOut: FfiScreenStats? = null) = VideoState(
    tiles = v.tiles.map { tile ->
        videoTile(tile, streams.firstOrNull { it.pubkey == tile.pubkey }.takeIf { tile.kind == FfiVideoKind.SCREEN })
    },
    share = if (v.sharing) {
        MyShare(
            selectedWidth = v.shareWidth.toInt(),
            selectedHeight = v.shareHeight.toInt(),
            selectedFps = v.shareFps.toInt(),
            captureFps = screenOut?.takeIf { it.outbound }?.captureFps?.let { Math.round(it).toInt() },
            codec = screenOut?.takeIf { it.outbound }?.codec,
            encoder = screenOut?.takeIf { it.outbound }?.codecImplementation,
        )
    } else {
        null
    },
)

fun inviteCandidate(c: FfiInviteCandidate) = InviteCandidate(c.pubkey, c.name, c.discriminator, c.avatar, c.canSend, c.queued)

fun voiceInviteDialog(d: FfiVoiceInviteDialog) = VoiceInviteDialog(
    available = d.available,
    channelName = d.channelName,
    restricted = d.restricted,
    people = d.people.map(::inviteCandidate),
    address = d.address,
    code = d.code,
    needsAddress = d.needsAddress,
    fetchingCode = d.fetchingCode,
    anyQueued = d.anyQueued,
    error = d.error,
)

fun cameraPreview(p: FfiCameraPreview) = CameraPreview(p.image, p.width?.toInt(), p.height?.toInt(), p.error)

fun soundboardSound(s: FfiSoundboardSound) = SoundboardSound(s.id, s.name, s.emoji, s.ready, s.favorite, s.emojiMedia)
