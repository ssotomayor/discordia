package com.discordia.app.core.mapping

import com.discordia.app.model.CallPhase
import com.discordia.app.model.ConnectionStatus
import com.discordia.app.model.DmCall
import com.discordia.app.model.DmLast
import com.discordia.app.model.DmRow
import com.discordia.app.model.FoundIdentity
import com.discordia.app.model.Identity
import com.discordia.app.model.KnownGuild
import com.discordia.app.model.KnownServer
import com.discordia.app.model.MyVoice
import com.discordia.app.model.RelayCount
import com.discordia.app.model.Selection
import com.discordia.app.model.Session
import com.discordia.app.model.VideoKind
import com.discordia.app.model.VideoTile
import com.discordia.app.model.VoiceOccupant
import com.discordia.app.model.VoicePhase
import com.discordia.app.model.VoiceSignal
import com.discordia.app.ffi.CallPhase as FfiCallPhase
import com.discordia.app.ffi.ConnectionStatus as FfiConnectionStatus
import com.discordia.app.ffi.DmCall as FfiDmCall
import com.discordia.app.ffi.DmRow as FfiDmRow
import com.discordia.app.ffi.FoundIdentity as FfiFoundIdentity
import com.discordia.app.ffi.Health as FfiHealth
import com.discordia.app.ffi.Identity as FfiIdentity
import com.discordia.app.ffi.KnownServer as FfiKnownServer
import com.discordia.app.ffi.RelayCount as FfiRelayCount
import com.discordia.app.ffi.Selection as FfiSelection
import com.discordia.app.ffi.Session as FfiSession
import com.discordia.app.ffi.Video as FfiVideo
import com.discordia.app.ffi.VideoKind as FfiVideoKind
import com.discordia.app.ffi.VideoTile as FfiVideoTile
import com.discordia.app.ffi.Voice as FfiVoice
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

/** A call-history entry is not told apart yet (gap(#566)): its preview is the plain text. */
fun dmRow(r: FfiDmRow) = DmRow(
    channelId = r.channelId,
    peerPubkey = r.peerPubkey,
    name = r.name,
    unread = r.unread.toInt(),
    muted = r.muted,
    avatar = r.avatar,
    last = r.lastAtMillis?.let { at ->
        val plain = r.preview.orEmpty()
        DmLast(atMillis = at, mine = r.lastMine, content = plain, plain = plain, image = r.lastImage)
    },
)

fun callPhase(p: FfiCallPhase) = when (p) {
    FfiCallPhase.INCOMING -> CallPhase.Incoming
    FfiCallPhase.SWITCHING -> CallPhase.Switching
    FfiCallPhase.RINGING -> CallPhase.Ringing
    FfiCallPhase.CONNECTING -> CallPhase.Connecting
    FfiCallPhase.CONNECTED -> CallPhase.Connected
    FfiCallPhase.RECONNECTING -> CallPhase.Reconnecting
}

/** The peer's volume and mute in a DM call are not exported yet (gap(#566)): the defaults draw. */
fun dmCall(c: FfiDmCall) = DmCall(
    callId = c.callId,
    peer = c.peer,
    peerName = c.peerName,
    phase = callPhase(c.phase),
    sinceMillis = c.since,
    microphoneError = c.microphoneError,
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

fun videoTile(t: FfiVideoTile) = VideoTile(
    pubkey = t.pubkey,
    name = t.name,
    kind = when (t.kind) {
        FfiVideoKind.CAMERA -> VideoKind.Camera
        FfiVideoKind.SCREEN -> VideoKind.Screen
    },
    isSelf = t.isSelf,
    watching = t.watching,
    hasTrack = t.hasTrack,
    stalled = t.stalled,
    width = t.width?.toInt(),
    height = t.height?.toInt(),
)
