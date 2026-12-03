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
    /** A DM's other person, whom the header's call button rings. */
    val dmPeer: String? = null,
    /** `!is_dm && server_polls`: the attach menu's Poll item. */
    val polls: Boolean = false,
    /** `ManageGuild` here: the File limits tool. */
    val manageGuild: Boolean = false,
) {
    /** `file_guild`: the attach menu's File item has the stickers' condition. */
    val files: Boolean get() = stickers
}

/**
 * A jump to a message (search, pins, a reply's quote) in this channel: [loading] while older pages
 * are fetched, then the row is held: scroll to it and highlight it, then `jumpDone`.
 */
@Immutable
data class MessageJump(
    val channelId: String,
    val messageId: String,
    /** The first row of its page of 50. */
    val pageFirstId: String,
    val loading: Boolean,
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
    /** The author's picture as `Avatar` resolves it; null draws the initial. */
    val authorAvatar: String? = null,
    /** `giphy::embed_url` when the whole text is one GIPHY link (`message_gif`): drawn instead of the text. */
    val gif: String? = null,
    /** An encrypted DM picture: drawn in place of [content], which is not shown. */
    val dmImage: DmImage? = null,
    /** A call-history entry (`CallHistoryRow`): the row draws only this. */
    val call: CallRecord? = null,
    /** A voice invitation: [voiceInviteCard] is drawn under the text, which no longer carries the link. */
    val voiceInvite: Boolean = false,
    val voiceInviteCard: VoiceInviteCard? = null,
    /** With [card] `Poll`: the question is [content]. */
    val poll: Poll? = null,
    /** With [card] `EventNotice`: `EventNotice::channel_id`, the event's host. */
    val eventChannelId: String? = null,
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
    val authorAvatar: String? = null,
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

/**
 * A guild's emoji, or a saved one in a DM: [media] is the picture's sentinel. [guildId] and
 * [guildName] are where it came from, [savedAs] my name for it when saved (`saved_emoji_of`).
 */
@Immutable
data class CustomEmoji(
    val shortcode: String,
    val media: String,
    val guildId: String? = null,
    val guildName: String = "",
    val savedAs: String? = null,
)

/** `emojis::Group`, in the crate's order. */
enum class EmojiGroup { SmileysAndEmotion, PeopleAndBody, AnimalsAndNature, FoodAndDrink, TravelAndPlaces, Activities, Objects, Symbols, Flags }

/** One of the built-in set, with its shortcode name and CLDR group. */
@Immutable
data class UnicodeEmoji(val glyph: String, val name: String, val group: EmojiGroup)

/** Someone `@` can complete to: [username] is what the mention spells, [displayName] what the list shows. */
@Immutable
data class MentionCandidate(val pubkey: String, val username: String, val displayName: String, val avatar: String? = null)

/** `giphy::Gif`: [preview] is the small rendition the core built from [id], never an address a message wrote. */
@Immutable
data class Gif(val id: String, val title: String, val preview: String, val width: Int, val height: Int)

/** `protocol::GuildSticker`. */
@Immutable
data class Sticker(val id: String, val shortcode: String, val media: String)

/** The selected guild's stickers; [canManage] is `ManageEmojis`, [maxBytes] the file policy's `max_sticker_bytes`. */
@Immutable
data class StickerShelf(
    val guildId: String? = null,
    val stickers: List<Sticker> = emptyList(),
    val canManage: Boolean = false,
    val maxBytes: Long = 2L * 1024 * 1024,
)

/** A picked or pasted file the composer holds until sent: [path] is this app's private copy, [name] null for a paste. */
@Immutable
data class AttachmentDraft(val path: String, val name: String?, val bytes: Long, val image: Boolean)
