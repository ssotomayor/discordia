package com.discordia.app.model

import androidx.compose.runtime.Immutable

enum class VideoKind { Camera, Screen }

/**
 * One video the call carries, as the core's `video()` lists it: watched or not, mine included.
 * The pictures themselves never pass through here; `VideoSurface` draws them.
 */
@Immutable
data class VideoTile(
    val pubkey: String,
    /** Resolved at read (trap 8). */
    val name: String,
    val kind: VideoKind,
    val isSelf: Boolean,
    val watching: Boolean,
    /** A track is subscribed and has delivered a frame (`data-frame-ready`). */
    val hasTrack: Boolean,
    /** No playable frames lately: drawn as connecting again until they return. */
    val stalled: Boolean,
    val width: Int,
    val height: Int,
    val fps: Int,
    val frames: Long,
    /** `healthNotice`'s shown reason, already debounced: "receiver-network", "local-capture", … or empty. */
    val health: String = "",
    /** `screenQualityReason`: "sender", "receiver" or empty. */
    val quality: String = "",
    /** `screen_viewer_names` for a screen. */
    val viewers: List<String> = emptyList(),
    /** `stream_has_audio` for a screen; its level and mute are [StreamAudio]'s. */
    val hasAudio: Boolean = false,
    /** `sender_evidence`, in kbit/s; null when the broadcaster reports nothing. */
    val broadcaster: BroadcasterRates? = null,
)

/** A watched stream's audio on this device only; [gain] is what playback applies, 0 when unwatched, muted or deafened. */
@Immutable
data class StreamAudio(val pubkey: String, val name: String, val volume: Int, val muted: Boolean, val gain: Float)

@Immutable
data class BroadcasterRates(val sentKbps: Int?, val allocatedKbps: Int?, val budgetKbps: Int?)

/** My live screen share: `selected_capture_settings`, and what `screen_share_stats` measures. */
@Immutable
data class MyShare(
    val selectedWidth: Int,
    val selectedHeight: Int,
    val selectedFps: Int,
    val captureFps: Int?,
    val codec: String?,
    /** `screen_encoder_label`'s text. */
    val encoder: String?,
)

@Immutable
data class VideoState(val tiles: List<VideoTile> = emptyList(), val share: MyShare? = null)

/** A guild sound as the soundboard lists it; [ready] once its blob is held (`blob_of`). */
@Immutable
data class SoundboardSound(
    val id: String,
    val name: String,
    /** A glyph or a guild `:code:`. */
    val emoji: String?,
    val ready: Boolean,
    /** `ClientSettings::soundboard_favorites`. */
    val favorite: Boolean,
    /** The picture behind a guild `:code:`. */
    val emojiMedia: String? = null,
)

/** One frame of the setup dialog's preview (`PreviewFrame`): a JPEG, about five a second. */
class CameraPreview(val image: ByteArray?, val width: Int?, val height: Int?, val error: String?)

/** `VoiceInviteCard` on a chat row, whose text has the link taken out; names already fall back. */
@Immutable
data class VoiceInviteCard(
    val guildId: String,
    val channelId: String,
    val guildName: String,
    val channelName: String,
    /** The server address it carries, for someone not on it. */
    val server: String? = null,
    val expiresAtMillis: Long? = null,
    /** My call in that channel is up: "Connected" instead of Join. */
    val connected: Boolean = false,
)

/** `InviteCandidate`: [queued] from this dialog, so the row offers Open DM instead. */
@Immutable
data class InviteCandidate(
    val pubkey: String,
    val name: String,
    val discriminator: String,
    val avatar: String?,
    /** An invitation can be written for them now: access, address and code allowing. */
    val canSend: Boolean,
    val queued: Boolean,
)

/** `VoiceInviteDialog`, searched and sorted by the core; [available] false is "no longer available". */
@Immutable
data class VoiceInviteDialog(
    val available: Boolean = false,
    val channelName: String = "",
    /** The channel has access rules: only people who may enter are listed. */
    val restricted: Boolean = false,
    val people: List<InviteCandidate> = emptyList(),
    val address: String? = null,
    val code: String? = null,
    /** No public address: people outside the guild cannot be invited. */
    val needsAddress: Boolean = false,
    val fetchingCode: Boolean = false,
    val anyQueued: Boolean = false,
    /** The last send was refused. */
    val error: Boolean = false,
)
