package com.discordia.app.model

import androidx.compose.runtime.Immutable

/** `server_rail::Probe` for a server this client is not on; absent means not checked yet. */
enum class ServerReach { Checking, Up, Down, Local }

/** What the rail needs beyond the guilds: `dm_unread_total`, the switch underway, each other server's probe. */
@Immutable
data class RailState(
    val dmUnread: Int = 0,
    val switchingTo: String? = null,
    val reach: Map<String, ServerReach> = emptyMap(),
    /** `Reach::Down`'s reason, for the dot's description. */
    val downReason: Map<String, String> = emptyMap(),
)

/** `server_rail::Stage::Confirm` with `cost_of`: what switching would end. */
@Immutable
data class SwitchPrompt(
    val label: String,
    /** The call's channel name, or "voice" when it is not known. */
    val callChannel: String?,
    /** Set when this machine hosts the server: how many others would be dropped. */
    val hostingOthers: Int?,
)

/** `state::RulesPrompt`: [guildName] null means the server's own rules. */
@Immutable
data class RulesPrompt(val guildName: String?, val rules: String)

/** A DM in the list (`dms_by_recency(Inbox)`); [name] resolved at read (trap 8). */
@Immutable
data class DmRow(
    val channelId: String,
    val peerPubkey: String,
    val name: String,
    val unread: Int,
    /** `channel_muted`, the effective state. */
    val muted: Boolean,
    val avatar: String? = null,
    /** Null until a message is held: such a row sorts last. */
    val last: DmLast? = null,
)

/** `state::ConnectionHealth`, or [Unknown] when the server reports none. */
enum class VoiceSignal { Excellent, Good, Poor, Lost, Unknown }

/** Someone in a voice channel, as `VoiceOccupant` draws them. */
@Immutable
data class VoiceOccupant(
    val channelId: String,
    val pubkey: String,
    val name: String,
    val isSelf: Boolean,
    /** `talk_ring`: speaking, in my call, and not muted by me. */
    val speaking: Boolean,
    val muted: Boolean,
    val deafened: Boolean,
    val camera: Boolean,
    val sharing: Boolean,
    val watchingScreen: Boolean,
    val watchingCamera: Boolean,
    val locallyMuted: Boolean,
    /** My volume for them, in percent; 100 draws nothing. */
    val volume: Int,
    /** `SoundChip`: the sound they just played. */
    val recentSound: String?,
    /** Null unless they are in my call. */
    val signal: VoiceSignal?,
    val avatar: String? = null,
    /** `voice_menu.rs`'s `disconnect_in`: DisconnectMembers in their guild, and they do not own it. */
    val canDisconnect: Boolean = false,
    /** `voice_stats` for them, in my call only: my own outbound audio when [isSelf]. */
    val stats: TrackStats? = null,
)

/** `state::TrackStats`; `Unavailable` is a null [VoiceOccupant.stats]. */
sealed interface TrackStats {
    data class Inbound(
        val lossPct: Float,
        val recentLossPct: Float?,
        val jitterMs: Float,
        val bufferMs: Float,
        val concealedPct: Float?,
    ) : TrackStats

    data class Outbound(
        val bitrateKbps: Int?,
        val packetsPerSec: Int?,
        val targetKbps: Int,
        val lossPct: Float?,
    ) : TrackStats
}

/** `state::VoicePhase`. */
enum class VoicePhase { Idle, Connecting, Connected, Error }

/** The bottom panel's call strip and audio buttons. */
@Immutable
data class MyVoice(
    val phase: VoicePhase = VoicePhase.Idle,
    val channelId: String? = null,
    /** The call's channel name; null draws "Voice". */
    val channelName: String? = null,
    val guildName: String = "",
    val connected: Int = 0,
    val pingMs: Int? = null,
    val bitrateKbps: Int = 0,
    val muted: Boolean = false,
    val deafened: Boolean = false,
    val cameraOn: Boolean = false,
    val cameraStarting: Boolean = false,
    val cameraAvailable: Boolean = false,
    val sharing: Boolean = false,
    val screenAvailable: Boolean = false,
    /** `soundboard_open`: the popover, closed by the core when the call ends. */
    val soundboardOpen: Boolean = false,
    /** The core's English message (`I18n.message`). */
    val error: String? = null,
    /** A DM call: the guild call strip and joining are off while one runs. */
    val dmCall: Boolean = false,
)

/** The account row under the panel: my server name, key, and where I stand in the selected guild. */
@Immutable
data class MyAccount(val pubkey: String, val name: String, val npub: String, val progress: LevelProgress, val avatar: String? = null)

/** `protocol::ActivityKind`; [verb] is the catalog key. */
enum class ActivityKind(val verb: String) {
    Playing("Playing"),
    Listening("Listening to"),
    Watching("Watching"),
    Competing("Competing in"),
}

@Immutable
data class ActivityInfo(
    val kind: ActivityKind,
    val name: String,
    val details: String?,
    val state: String?,
    val startedMillis: Long?,
)

/** `nostr::xp::GlobalXp`: self-asserted (trap 20), drawn "self-reported", gating nothing. */
@Immutable
data class GlobalXp(val xp: Long, val servers: Int)

/** `ProfileCard`'s memo. [progress] and [roles] are the selected guild's, absent in the DM panel. */
@Immutable
data class ProfileCard(
    val pubkey: String,
    val name: String,
    val presence: Presence,
    val customStatus: String?,
    val activity: ActivityInfo?,
    val bio: String?,
    val roles: List<Role>,
    val progress: LevelProgress?,
    val global: GlobalXp?,
    val isSelf: Boolean,
    val isContact: Boolean,
    val avatar: String? = null,
    val banner: String? = null,
)
