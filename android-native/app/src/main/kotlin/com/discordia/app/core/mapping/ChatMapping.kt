package com.discordia.app.core.mapping

import com.discordia.app.core.ArenaKind
import com.discordia.app.core.ArenaNode
import com.discordia.app.core.markupTree
import com.discordia.app.model.AttachmentDraft
import com.discordia.app.model.ChatWindow
import com.discordia.app.model.CustomEmoji
import com.discordia.app.model.Delivery
import com.discordia.app.model.DmImage
import com.discordia.app.model.DmImageStatus
import com.discordia.app.model.EmojiGroup
import com.discordia.app.model.FileRef
import com.discordia.app.model.Gif
import com.discordia.app.model.ImageRef
import com.discordia.app.model.MentionCandidate
import com.discordia.app.model.MessageCard
import com.discordia.app.model.MessageRow
import com.discordia.app.model.Rank
import com.discordia.app.model.ReactionChip
import com.discordia.app.model.ReplyPreview
import com.discordia.app.model.Sticker
import com.discordia.app.model.StickerShelf
import com.discordia.app.model.UnicodeEmoji
import com.discordia.app.model.VoiceInviteCard
import com.discordia.app.ffi.AttachmentDraft as FfiAttachmentDraft
import com.discordia.app.ffi.ChatWindow as FfiChatWindow
import com.discordia.app.ffi.CustomEmoji as FfiCustomEmoji
import com.discordia.app.ffi.Delivery as FfiDelivery
import com.discordia.app.ffi.DmImage as FfiDmImage
import com.discordia.app.ffi.DmImageStatus as FfiDmImageStatus
import com.discordia.app.ffi.EmojiGroup as FfiEmojiGroup
import com.discordia.app.ffi.FlatNode as FfiFlatNode
import com.discordia.app.ffi.Gif as FfiGif
import com.discordia.app.ffi.MentionCandidate as FfiMentionCandidate
import com.discordia.app.ffi.MessageCard as FfiMessageCard
import com.discordia.app.ffi.MessageRow as FfiMessageRow
import com.discordia.app.ffi.NodeKind as FfiNodeKind
import com.discordia.app.ffi.StickerShelf as FfiStickerShelf
import com.discordia.app.ffi.UnicodeEmoji as FfiUnicodeEmoji
import com.discordia.app.ffi.VoiceInviteCard as FfiVoiceInviteCard

fun arenaNode(node: FfiFlatNode) = ArenaNode(
    kind = when (node.kind) {
        FfiNodeKind.TEXT -> ArenaKind.Text
        FfiNodeKind.BOLD -> ArenaKind.Bold
        FfiNodeKind.ITALIC -> ArenaKind.Italic
        FfiNodeKind.UNDERLINE -> ArenaKind.Underline
        FfiNodeKind.STRIKE -> ArenaKind.Strike
        FfiNodeKind.SPOILER -> ArenaKind.Spoiler
        FfiNodeKind.CODE -> ArenaKind.Code
        FfiNodeKind.LINK -> ArenaKind.Link
        FfiNodeKind.PARAGRAPH -> ArenaKind.Paragraph
        FfiNodeKind.HEADING -> ArenaKind.Heading
        FfiNodeKind.QUOTE -> ArenaKind.Quote
        FfiNodeKind.LIST -> ArenaKind.List
        FfiNodeKind.ITEM -> ArenaKind.Item
        FfiNodeKind.CODE_BLOCK -> ArenaKind.CodeBlock
        FfiNodeKind.RULE -> ArenaKind.Rule
    },
    text = node.text,
    href = node.href,
    level = node.level?.toInt(),
    start = node.start?.toLong(),
    firstChild = node.firstChild.toInt(),
    childCount = node.childCount.toInt(),
)

fun delivery(d: FfiDelivery): Delivery = when (d) {
    FfiDelivery.PENDING -> Delivery.Pending
    FfiDelivery.ACCEPTED -> Delivery.Accepted
    FfiDelivery.FAILED -> Delivery.Failed
}

fun dmImageStatus(s: FfiDmImageStatus) = when (s) {
    FfiDmImageStatus.UPLOADING -> DmImageStatus.Uploading
    FfiDmImageStatus.LOADING -> DmImageStatus.Loading
    FfiDmImageStatus.WAITING -> DmImageStatus.Waiting
    FfiDmImageStatus.EVICTED -> DmImageStatus.Evicted
    FfiDmImageStatus.FAILED -> DmImageStatus.Failed
    FfiDmImageStatus.UPLOAD_FAILED -> DmImageStatus.UploadFailed
    FfiDmImageStatus.READY -> DmImageStatus.Ready
}

fun dmImage(image: FfiDmImage) = DmImage(
    viewOnce = image.viewOnce,
    status = dmImageStatus(image.status),
    mine = image.mine,
    accepted = image.accepted,
    upload = image.uploading,
    error = image.failed,
    width = image.width?.toInt(),
    height = image.height?.toInt(),
    name = image.name,
    pendingCaption = image.pendingCaption,
    fileBytes = image.fileBytes?.toLong(),
)

fun messageRow(r: FfiMessageRow, avatars: Map<String, String>): MessageRow = MessageRow(
    id = r.id,
    channelId = r.channelId,
    authorPubkey = r.authorPubkey,
    authorName = r.authorName,
    nameColor = r.nameColor,
    rank = r.rank?.let { Rank(it.name, it.emoji, it.emojiMedia) },
    bot = r.bot,
    createdAtMillis = r.createdAtMillis,
    editedAtMillis = r.editedAtMillis,
    content = r.content,
    nodes = markupTree(r.nodes.map(::arenaNode), r.roots.toInt()),
    markdown = r.markdown,
    jumbo = r.jumbo,
    spacedMentions = r.spacedMentions,
    mentionsMe = r.mentionsMe,
    replyExcerpt = r.replyExcerpt,
    reply = r.reply?.let { ReplyPreview(it.messageId, it.authorPubkey, it.authorName, it.nameColor, it.excerpt, avatars[it.authorPubkey]) },
    reactions = r.reactions.map { ReactionChip(it.emoji, it.count.toInt(), it.mine, it.others) },
    image = r.image?.let { ImageRef(it.media, it.width?.toInt(), it.height?.toInt(), it.name, it.uploadPending, it.sticker) },
    attachment = r.attachment?.let { FileRef(it.name, it.media, it.bytes.toLong(), it.expiresAtMillis) },
    card = when (r.card) {
        FfiMessageCard.POLL -> MessageCard.Poll
        FfiMessageCard.EVENT_NOTICE -> MessageCard.EventNotice
        FfiMessageCard.LEVEL_UP -> MessageCard.LevelUp
        null -> null
    },
    pinned = r.pinned,
    delivery = r.delivery?.let(::delivery),
    editPending = r.editPending,
    expiresAtMillis = r.expiresAtMillis,
    canEdit = r.canEdit,
    canDelete = r.canDelete,
    canPin = r.canPin,
    canBookmark = r.canBookmark,
    bookmarked = r.bookmarked,
    authorAvatar = avatars[r.authorPubkey],
    gif = r.gif,
    dmImage = r.dmImage?.let(::dmImage),
    directFileName = r.directFileName,
    directFileCanAccept = r.directFileCanAccept,
    call = r.call?.let(::callRecord),
    voiceInvite = r.voiceInvite,
    voiceInviteCard = r.voiceInviteCard?.let(::voiceInviteCard),
    poll = r.poll?.let(::poll),
    eventHost = r.eventHost,
)

fun voiceInviteCard(c: FfiVoiceInviteCard) = VoiceInviteCard(
    guildId = c.guildId,
    channelId = c.channelId,
    guildName = c.guildName,
    channelName = c.channelName,
    server = c.server,
    expiresAtMillis = c.expiresAtMillis,
    connected = c.connected,
)

fun customEmoji(e: FfiCustomEmoji) = CustomEmoji(e.shortcode, e.media, e.guildId, e.guildName, e.savedAs)

fun chatWindow(w: FfiChatWindow) = ChatWindow(
    channelId = w.channelId,
    name = w.name,
    topic = w.topic,
    isDm = w.isDm,
    loading = w.loading,
    syncing = w.syncing,
    rows = w.rows.map { messageRow(it, w.avatars) },
    hasOlder = w.hasOlder,
    loadingOlder = w.loadingOlder,
    firstUnreadId = w.firstUnreadId,
    unread = w.unread,
    typing = w.typing,
    canSend = w.canSend,
    quickReactions = w.quickReactions,
    customEmoji = w.customEmoji.map(::customEmoji),
    gifs = w.gifs,
    stickers = w.stickers,
    dmPeer = w.dmPeer,
    polls = w.polls,
)

fun mentionCandidate(c: FfiMentionCandidate) = MentionCandidate(c.pubkey, c.username, c.displayName, c.avatar)

fun unicodeEmoji(e: FfiUnicodeEmoji) = UnicodeEmoji(
    e.glyph,
    e.name,
    when (e.group) {
        FfiEmojiGroup.SMILEYS_AND_EMOTION -> EmojiGroup.SmileysAndEmotion
        FfiEmojiGroup.PEOPLE_AND_BODY -> EmojiGroup.PeopleAndBody
        FfiEmojiGroup.ANIMALS_AND_NATURE -> EmojiGroup.AnimalsAndNature
        FfiEmojiGroup.FOOD_AND_DRINK -> EmojiGroup.FoodAndDrink
        FfiEmojiGroup.TRAVEL_AND_PLACES -> EmojiGroup.TravelAndPlaces
        FfiEmojiGroup.ACTIVITIES -> EmojiGroup.Activities
        FfiEmojiGroup.OBJECTS -> EmojiGroup.Objects
        FfiEmojiGroup.SYMBOLS -> EmojiGroup.Symbols
        FfiEmojiGroup.FLAGS -> EmojiGroup.Flags
    },
)

fun gif(g: FfiGif) = Gif(g.id, g.title, g.preview, g.width.toInt(), g.height.toInt())

fun stickerShelf(s: FfiStickerShelf) = StickerShelf(
    guildId = s.guildId,
    stickers = s.stickers.map { Sticker(it.id, it.shortcode, it.media) },
    canManage = s.canManage,
    maxBytes = s.maxBytes.toLong(),
)

fun attachmentDraft(d: FfiAttachmentDraft) = AttachmentDraft(d.path, d.name, d.bytes.toLong(), d.image)

fun ffiAttachmentDraft(d: AttachmentDraft) = FfiAttachmentDraft(d.path, d.name, d.bytes.coerceAtLeast(0).toULong(), d.image)
