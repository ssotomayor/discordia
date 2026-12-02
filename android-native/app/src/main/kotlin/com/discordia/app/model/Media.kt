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
    /** `stream_has_audio`, `stream_volumes` and `stream_muted` for a screen. */
    val hasAudio: Boolean = false,
    val audioVolume: Int = 100,
    val audioMuted: Boolean = false,
    /** `sender_evidence`, in kbit/s; null when the broadcaster reports nothing. */
    val broadcaster: BroadcasterRates? = null,
)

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
)

/** One frame of the setup dialog's preview (`PreviewFrame`): a JPEG, about five a second. */
class CameraPreview(val image: ByteArray?, val width: Int?, val height: Int?, val error: String?)

/** `VoiceInviteInfo` on a chat row, whose text is already `strip_voice_invite`d. */
@Immutable
data class VoiceInviteCard(
    val guildId: String,
    val channelId: String,
    val guildName: String,
    val channelName: String,
)

/** Someone `recipients` lists: [member] of the channel's guild needs no address or code. */
@Immutable
data class InvitePeer(val pubkey: String, val name: String, val member: Boolean, val avatar: String? = null)

/** `VoiceInviteDialog`'s inputs; [available] false is "no longer available". */
@Immutable
data class VoiceInviteTarget(
    val channelId: String,
    val channelName: String,
    val available: Boolean,
    /** The channel has `access`: only people who may enter are listed. */
    val restricted: Boolean,
    /** Every `eligible` peer, unfiltered and unsorted. */
    val peers: List<InvitePeer>,
    val addressKnown: Boolean,
    val codeKnown: Boolean,
    /** `invite::can_invite`: the code is being fetched rather than unavailable. */
    val canCreateInvite: Boolean,
)
