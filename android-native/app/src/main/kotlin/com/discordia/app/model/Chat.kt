package com.discordia.app.model

import androidx.compose.runtime.Immutable

/**
 * The open conversation, as `ChatView` reads it from `AppState`. [rows] are oldest first.
 * Everything that needs state the UI does not hold (names, permissions, emoji) is resolved by the core.
 */
@Immutable
data class ChatWindow(
    val channelId: String,
    /** The channel's name, or the DM peer's resolved name (trap 8). */
    val name: String,
    val topic: String?,
    val isDm: Boolean,
    /** History not yet in and not given up on (`HISTORY_PATIENCE`): the skeleton shows. */
    val loading: Boolean,
    val rows: List<MessageRow>,
    /** A page before [rows] can be fetched: the "Load earlier messages" button shows. */
    val hasOlder: Boolean,
    val loadingOlder: Boolean,
    /** The first message after the read mark taken when the conversation opened, not someone of ours. */
    val firstUnreadId: String?,
    /** `channel_unread` holds it, so viewing it should mark it read. */
    val unread: Boolean,
    /** Resolved names of who is typing here now. */
    val typing: List<String>,
    /** False when `composer_locked`: read-only and I cannot manage messages or channels. */
    val canSend: Boolean,
    /** `quick_reactions`: four emoji, a custom one as `:code:`. */
    val quickReactions: List<String>,
    /** The emoji this conversation can draw and offer: the guild's, or my saved ones in a DM. */
    val customEmoji: List<CustomEmoji>,
    /** `giphy::available()`. */
    val gifs: Boolean,
    /** `!is_dm && server_chat_tools`. */
    val stickers: Boolean,
)

@Immutable
data class MessageRow(
    val id: String,
    val channelId: String,
    val authorPubkey: String,
    /** `display_name_or`, resolved now (trap 8). */
    val authorName: String,
    /** ARGB: the rank's colour, else `signature_accent`. */
    val nameColor: Long,
    val rank: Rank?,
    val bot: Boolean,
    val createdAtMillis: Long,
    val editedAtMillis: Long?,
    /** As sent: what Copy message copies and an edit starts from. */
    val content: String,
    val nodes: List<Node>,
    /** The channel renders markdown (`.dxf-md`). */
    val markdown: Boolean,
    /** `emoji::jumbo`: only emoji, few enough to draw large. */
    val jumbo: Boolean,
    /** `spaced_mentions`: names here with a space that this message mentions. */
    val spacedMentions: List<String>,
    val mentionsMe: Boolean,
    /** `markup::plain` of the reply excerpt a reply to this row would quote. */
    val replyExcerpt: String,
    /** Null when the quote is still waiting for its original (`shown_quote`). */
    val reply: ReplyPreview?,
    val reactions: List<ReactionChip>,
    val image: ImageRef?,
    val attachment: FileRef?,
    val card: MessageCard?,
    val pinned: Boolean,
    /** An outgoing DM's relay state (`dm_delivery`); null when there is none to show. */
    val delivery: Delivery?,
    /** An edit sent and not yet confirmed (`pending_edits`). */
    val editPending: Boolean,
    /** A voice invite's end: the row disappears then. */
    val expiresAtMillis: Long?,
    // Hide dead-end UI only: the server re-checks every one (trap 5).
    val canEdit: Boolean,
    val canDelete: Boolean,
    val canPin: Boolean,
    /** A bookmark store is loaded and idle for this conversation. */
    val canBookmark: Boolean,
    val bookmarked: Boolean,
)

/** `LevelTier`: drawn as its emoji beside the name. */
@Immutable
data class Rank(val name: String, val emoji: String)

@Immutable
data class ReplyPreview(
    val messageId: String,
    val authorPubkey: String,
    val authorName: String,
    val nameColor: Long,
    /** Already `markup::plain`. */
    val excerpt: String,
)

/** One emoji's pill. [others] are the other reactors' resolved names, at most 12, for the label. */
@Immutable
data class ReactionChip(val emoji: String, val count: Int, val mine: Boolean, val others: List<String>)

/** `Message::image` with its `ImageMetadata`; [media] is the `media:` sentinel (trap 3). */
@Immutable
data class ImageRef(
    val media: String,
    val width: Int?,
    val height: Int?,
    val name: String?,
    val uploadPending: Boolean,
    val sticker: Boolean,
)

/** `protocol::Attachment`. */
@Immutable
data class FileRef(val name: String, val media: String, val bytes: Long, val expiresAtMillis: Long?)

/** What a row draws in place of its text: the question or event name is the row's content. */
enum class MessageCard { Poll, EventNotice }

/** `nostr::delivery::Delivery`. */
enum class Delivery { Pending, Accepted, Failed }

/** A guild's emoji, or a saved one in a DM: [media] is the picture's sentinel. */
@Immutable
data class CustomEmoji(val shortcode: String, val media: String)

/** One of the built-in set, with its shortcode name. */
@Immutable
data class UnicodeEmoji(val glyph: String, val name: String)

/** Someone `@` can complete to: [username] is what the mention spells, [displayName] what the list shows. */
@Immutable
data class MentionCandidate(val pubkey: String, val username: String, val displayName: String)
