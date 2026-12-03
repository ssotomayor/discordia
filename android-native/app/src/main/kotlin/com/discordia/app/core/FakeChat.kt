package com.discordia.app.core

import android.graphics.BitmapFactory
import com.discordia.app.model.AttachmentDraft
import com.discordia.app.model.CallOutcome
import com.discordia.app.model.CallRecord
import com.discordia.app.model.Channel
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
import com.discordia.app.model.MessageJump
import com.discordia.app.model.MessageRow
import com.discordia.app.model.Node
import com.discordia.app.model.Poll
import com.discordia.app.model.PollAnswer
import com.discordia.app.model.PollDuration
import com.discordia.app.model.PollRules
import com.discordia.app.model.Rank
import com.discordia.app.model.ReactionChip
import com.discordia.app.model.ReplyPreview
import com.discordia.app.model.SavedGroup
import com.discordia.app.model.SavedMessage
import com.discordia.app.model.SavedMessages
import com.discordia.app.model.SearchQuery
import com.discordia.app.model.SearchResults
import com.discordia.app.model.Sticker
import com.discordia.app.model.UnicodeEmoji
import com.discordia.app.model.VoiceInviteCard
import java.io.File
import java.time.LocalDate
import java.time.ZoneOffset
import kotlin.math.abs
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.Job
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext

/** [FakeCore]'s conversations: sample history per channel, and sends, edits and reactions against it. */
internal class FakeChat(
    private val scope: CoroutineScope,
    private val people: List<Pair<String, String>>,
    private val me: () -> Pair<String, String>?,
    private val operator: () -> Boolean,
    private val media: FakeMedia,
    private val guildName: (String) -> String,
    private val origin: () -> String?,
    private val connectedVoice: () -> String?,
) {
    private val flow = MutableStateFlow<ChatWindow?>(null)
    val window: StateFlow<ChatWindow?> = flow.asStateFlow()

    /** Each channel's whole history, oldest first, and where the window starts in it. */
    private class History(val rows: MutableList<Stored>, var from: Int, var unread: Boolean, val firstUnread: String?)

    /** A row as kept: who reacted is a list of keys, as `Reaction::users` is. */
    private data class Stored(val row: MessageRow, val reactors: Map<String, List<String>>)

    private val histories = HashMap<String, History>()
    /** One saved message with the conversation it groups under, newest saved first. */
    private data class Saved(val key: String, val label: String, val origin: String?, val jumpChannelId: String?, val message: SavedMessage)

    private var savedMessages = emptyList<Saved>()
    private val bookmarkFlow = MutableStateFlow(SavedMessages())
    val bookmarks: StateFlow<SavedMessages> = bookmarkFlow.asStateFlow()
    private val jumpFlow = MutableStateFlow<MessageJump?>(null)
    val jump: StateFlow<MessageJump?> = jumpFlow.asStateFlow()
    private val recentFlow = MutableStateFlow<List<String>>(emptyList())
    val recent: StateFlow<List<String>> = recentFlow.asStateFlow()

    /** My saved emoji, by picture: the name I gave each, and the guild each came from. */
    private val saved = LinkedHashMap<String, String>()
    private val savedFrom = HashMap<String, String>()
    private val savedFlow = MutableStateFlow<List<CustomEmoji>>(emptyList())
    val savedEmoji: StateFlow<List<CustomEmoji>> = savedFlow.asStateFlow()
    private var channel: Channel? = null
    private var loadJob: Job? = null
    private var typingJob: Job? = null
    private var typing: List<String> = emptyList()
    private var loadingOlder = false
    private var sent = 0

    fun close() {
        loadJob?.cancel()
        typingJob?.cancel()
        channel = null
        typing = emptyList()
        flow.value = null
    }

    /** A DM's other person, and whether they are in my inbox (the only standing whose pictures load). */
    private class DmPeer(val key: String, val name: String, var accepted: Boolean)

    private val dmPeers = HashMap<String, DmPeer>()

    /** A conversation has no channel: it is drawn as one with no guild. */
    fun openDm(channelId: String, peerKey: String, peerName: String, accepted: Boolean) {
        dmPeers[channelId] = DmPeer(peerKey, peerName, accepted)
        open(Channel(channelId, "", peerName, com.discordia.app.model.ChannelKind.Text, null, 0))
    }

    fun setAccepted(channelId: String, accepted: Boolean) {
        val peer = dmPeers[channelId] ?: return
        peer.accepted = accepted
        histories[channelId]?.rows?.replaceAll { stored ->
            stored.row.dmImage?.let { stored.copy(row = stored.row.copy(dmImage = it.copy(accepted = accepted))) } ?: stored
        }
        publish()
    }

    fun rowOf(messageId: String): MessageRow? =
        histories.values.firstNotNullOfOrNull { history -> history.rows.firstOrNull { it.row.id == messageId }?.row }

    fun updateRow(messageId: String, change: (MessageRow) -> MessageRow) {
        val channelId = histories.entries.firstOrNull { (_, h) -> h.rows.any { it.row.id == messageId } }?.key ?: return
        update(channelId, messageId) { it.copy(row = change(it.row)) }
    }

    fun open(channel: Channel) {
        loadJob?.cancel()
        typingJob?.cancel()
        typing = emptyList()
        loadingOlder = false
        this.channel = channel
        val held = histories[channel.id]
        if (held != null) {
            publish()
            return
        }
        flow.value = windowOf(channel, loading = true, rows = emptyList(), hasOlder = false, firstUnread = null, unread = false)
        loadJob = scope.launch {
            delay(LOAD)
            histories[channel.id] = sample(channel)
            publish()
        }
    }

    fun loadOlder(channelId: String) {
        val history = histories[channelId] ?: return
        if (loadingOlder || history.from == 0) return
        loadingOlder = true
        publish()
        loadJob = scope.launch {
            delay(LOAD)
            history.from = (history.from - PAGE).coerceAtLeast(0)
            loadingOlder = false
            publish()
        }
    }

    fun send(channelId: String, text: String, replyTo: String?): Result<Unit> {
        val history = histories[channelId] ?: return Result.failure(CoreError("The server is reconnecting. Your draft has been kept."))
        val (myKey, myName) = me() ?: return Result.failure(CoreError("The server is reconnecting. Your draft has been kept."))
        val quoted = replyTo?.let { id -> history.rows.firstOrNull { it.row.id == id }?.row }
        val id = "$channelId-sent-${sent++}"
        val row = row(
            id, channelId, myKey, myName, System.currentTimeMillis(), text,
            reply = quoted?.let(::quote),
            delivery = Delivery.Pending,
        )
        history.rows.add(Stored(row, emptyMap()))
        publish()
        scope.launch {
            delay(SETTLE)
            update(channelId, id) { it.copy(row = it.row.copy(delivery = null)) }
            answer(channelId)
        }
        return Result.success(Unit)
    }

    fun edit(channelId: String, messageId: String, text: String) {
        update(channelId, messageId) {
            it.copy(row = it.row.copy(content = text, nodes = listOf(Node.Text(text)), editPending = true, editedAtMillis = System.currentTimeMillis()))
        }
        scope.launch {
            delay(SETTLE)
            update(channelId, messageId) { it.copy(row = it.row.copy(editPending = false)) }
        }
    }

    fun delete(channelId: String, messageId: String) {
        histories[channelId]?.rows?.removeAll { it.row.id == messageId }
        publish()
    }

    /** `protocol::apply_reaction`. */
    fun react(channelId: String, messageId: String, emoji: String) {
        val myKey = me()?.first ?: return
        update(channelId, messageId) { stored ->
            val users = stored.reactors[emoji].orEmpty()
            val next = LinkedHashMap(stored.reactors)
            val toggled = if (myKey in users) users - myKey else users + myKey
            if (toggled.isEmpty()) next.remove(emoji) else next[emoji] = toggled
            stored.copy(reactors = next)
        }
    }

    fun pin(channelId: String, messageId: String, pinned: Boolean) =
        update(channelId, messageId) { it.copy(row = it.row.copy(pinned = pinned)) }

    /** `bookmarks::toggle`: the newest saved goes first. */
    fun toggleBookmark(channelId: String, messageId: String) {
        val row = histories[channelId]?.rows?.firstOrNull { it.row.id == messageId }?.row ?: return
        val open = channel ?: return
        val peer = dmPeers[channelId]
        val key = peer?.let { "dm:${it.key}" } ?: "channel:${origin()}/${open.guildId}/$channelId"
        savedMessages = if (savedMessages.any { it.key == key && it.message.id == messageId }) {
            savedMessages.filterNot { it.key == key && it.message.id == messageId }
        } else {
            val label = peer?.let { "@${it.name}" } ?: "${guildName(open.guildId)} · #${open.name}"
            val message = SavedMessage(row.id, row.authorPubkey, row.authorName, row.content, row.createdAtMillis, row.image?.media, row.attachment?.name)
            listOf(Saved(key, label, origin().takeIf { peer == null }, channelId, message)) + savedMessages
        }
        publishBookmarks()
        publish()
    }

    fun removeBookmark(key: String, messageId: String) {
        savedMessages = savedMessages.filterNot { it.key == key && it.message.id == messageId }
        publishBookmarks()
        publish()
    }

    private fun isSaved(channelId: String, messageId: String): Boolean = savedMessages.any { it.jumpChannelId == channelId && it.message.id == messageId }

    /** `bookmarks::groups`: one per conversation, in the order its newest was saved. */
    private fun publishBookmarks() {
        val groups = savedMessages.groupBy { it.key }.map { (key, items) ->
            val first = items.first()
            SavedGroup(key, first.label, items.size, first.jumpChannelId, first.origin, items.map { it.message })
        }
        bookmarkFlow.value = bookmarkFlow.value.copy(groups = groups)
    }

    /** The sealed store opens a moment after sign-in; rows offer Save only once it has. */
    fun loadBookmarks() {
        bookmarkFlow.value = bookmarkFlow.value.copy(busy = true, error = false)
        publish()
        scope.launch {
            delay(LOAD)
            bookmarkFlow.value = bookmarkFlow.value.copy(loaded = true, busy = false)
            publish()
        }
    }

    /** `chat_view::jump_step` against what this fake holds: older pages come in until the row is held. */
    fun jumpTo(channelId: String, messageId: String, atMillis: Long) {
        val history = histories[channelId]
        val index = history?.rows?.indexOfFirst { it.row.id == messageId } ?: -1
        if (history == null || index < 0 || channel?.id != channelId ||
            (index < history.from && channelId in dmPeers) || history.rows[index].row.createdAtMillis > atMillis
        ) {
            jumpFlow.value = null
            return
        }
        if (index < history.from) history.from = (index / PAGE) * PAGE
        jumpFlow.value = MessageJump(channelId, messageId, history.rows[(index / PAGE) * PAGE].row.id, loading = false)
        publish()
    }

    fun jumpDone() {
        jumpFlow.value = null
    }

    /** The server's `search_messages` over what this fake holds: newest first, a page of 100. */
    suspend fun search(channelId: String, query: SearchQuery, offset: Int): Result<SearchResults> {
        delay(GIF_SEARCH)
        val after = query.after.takeIf { it.isNotEmpty() }?.let { day(it) ?: return Result.failure(CoreError("Invalid start date.")) }
        val before = query.before.takeIf { it.isNotEmpty() }?.let { day(it)?.plus(DAY) ?: return Result.failure(CoreError("Invalid end date.")) }
        if (after != null && before != null && after >= before) return Result.failure(CoreError("The end date must follow the start date."))
        val history = histories[channelId] ?: return Result.success(SearchResults(emptyList(), offset, offset > 0, false))
        val myKey = me()?.first
        val rows = history.rows.asSequence()
            .map { dress(it, myKey) }
            .filter { query.text.isEmpty() || it.content.contains(query.text, ignoreCase = true) }
            .filter { query.author.isEmpty() || it.authorPubkey == query.author }
            .filter { after == null || it.createdAtMillis >= after }
            .filter { before == null || it.createdAtMillis < before }
            .filter { !query.hasAttachment || it.image != null || it.attachment != null }
            .filter { !query.pinnedOnly || it.pinned }
            .sortedWith(compareByDescending<MessageRow> { it.createdAtMillis }.thenByDescending { it.id })
            .drop(offset)
            .take(SEARCH_PAGE)
            .toList()
        return Result.success(SearchResults(rows, offset, offset > 0, rows.size == SEARCH_PAGE))
    }

    private fun day(text: String): Long? =
        runCatching { LocalDate.parse(text).atStartOfDay(ZoneOffset.UTC).toInstant().toEpochMilli() }.getOrNull()

    fun createPoll(channelId: String, question: String, answers: List<String>, anonymous: Boolean, multiple: Boolean, changeable: Boolean, duration: Int): Result<Unit> {
        val rules = POLL_RULES
        val kept = answers.map { it.trim() }.filter { it.isNotEmpty() }
        if (question.isBlank() || kept.size !in rules.minAnswers..rules.maxAnswers) {
            return Result.failure(CoreError("a poll has ${rules.minAnswers} to ${rules.maxAnswers} answers"))
        }
        val seconds = rules.durations.firstOrNull { it.index == duration }?.seconds
        val poll = Poll(
            answers = kept.map { PollAnswer(it, 0, 0, false, "") },
            multiple = multiple,
            anonymous = anonymous,
            changeable = changeable,
            total = 0,
            open = true,
            locked = false,
            canEnd = true,
            status = if (seconds == null) "Open until ended" else "Ends in ${seconds / 3600} h",
            finalNote = !changeable,
            closesAtMillis = seconds?.let { System.currentTimeMillis() + it * 1000L },
        )
        return post(channelId, question.trim(), null) { it.copy(card = MessageCard.Poll, poll = poll, replyExcerpt = excerpt(question, false)) }
    }

    /** `poll_card::vote`: a press toggles one answer, or moves a single choice; shown before the server says so. */
    fun votePoll(messageId: String, option: Int) {
        val myName = me()?.second ?: return
        val channelId = channelOf(messageId) ?: return
        update(channelId, messageId) { stored ->
            val poll = stored.row.poll?.takeIf { !it.locked && option in it.answers.indices } ?: return@update stored
            val next = poll.answers.mapIndexed { i, a ->
                when {
                    i == option -> !a.chosen
                    poll.multiple -> a.chosen
                    else -> false
                }
            }
            val answers = poll.answers.mapIndexed { i, a ->
                val count = (a.count + (if (next[i]) 1 else 0) - (if (a.chosen) 1 else 0)).coerceAtLeast(0)
                val others = a.voters.split(", ").filter { it.isNotEmpty() && it != myName }
                a.copy(count = count, chosen = next[i], voters = if (poll.anonymous) "" else (others + listOfNotNull(myName.takeIf { next[i] })).joinToString(", "))
            }
            val total = answers.sumOf { it.count }
            val cast = next.any { it }
            stored.copy(
                row = stored.row.copy(
                    poll = poll.copy(
                        answers = answers.map { it.copy(percent = if (total == 0) 0 else it.count * 100 / total) },
                        total = total,
                        locked = !poll.changeable && cast,
                        finalNote = !poll.changeable && !cast,
                    ),
                ),
            )
        }
    }

    fun endPoll(messageId: String) {
        val channelId = channelOf(messageId) ?: return
        update(channelId, messageId) { stored ->
            stored.copy(row = stored.row.copy(poll = stored.row.poll?.copy(open = false, locked = true, canEnd = false, finalNote = false, status = "Poll ended")))
        }
    }

    private fun channelOf(messageId: String): String? = histories.entries.firstOrNull { (_, h) -> h.rows.any { it.row.id == messageId } }?.key

    fun retry(messageId: String) {
        val channelId = histories.entries.firstOrNull { (_, h) -> h.rows.any { it.row.id == messageId } }?.key ?: return
        update(channelId, messageId) { it.copy(row = it.row.copy(delivery = Delivery.Pending)) }
        scope.launch {
            delay(SETTLE)
            update(channelId, messageId) { it.copy(row = it.row.copy(delivery = null)) }
        }
    }

    fun markRead(channelId: String) {
        histories[channelId]?.unread = false
        publish()
    }

    /** `ClientSettings::note_emoji_used`. */
    fun noteEmojiUsed(emoji: String) {
        recentFlow.value = (listOf(emoji) + recentFlow.value.filter { it != emoji }).take(RECENT)
        publish()
    }

    /** `AppState::save_emoji`'s checks; the picture is always loaded here. */
    fun saveEmoji(shortcode: String, picture: String, guildName: String): Result<Unit> {
        val code = shortcode.trim().lowercase()
        if (code.length !in 2..32 || !code.all { it in 'a'..'z' || it in '0'..'9' || it == '_' }) {
            return Result.failure(CoreError("A name is 2-32 lowercase letters, digits or _."))
        }
        if (saved.any { (image, name) -> name == code && image != picture }) {
            return Result.failure(CoreError(":$code: is already one of your emoji — pick another name."))
        }
        saved[picture] = code
        savedFrom[picture] = guildName
        publishSaved()
        publish()
        return Result.success(Unit)
    }

    fun removeSavedEmoji(picture: String) {
        saved.remove(picture)
        savedFrom.remove(picture)
        publishSaved()
        publish()
    }

    private fun publishSaved() {
        savedFlow.value = saved.map { (picture, code) -> CustomEmoji(code, picture, guildName = savedFrom[picture].orEmpty(), savedAs = code) }
    }

    fun mentionCandidates(members: List<Pair<String, String>>): List<MentionCandidate> {
        val mine = me()?.let { listOf(it) }.orEmpty()
        return (members + mine).map { (key, name) -> MentionCandidate(key, name, name, FakeMedia.avatarOf(key)) }
    }

    suspend fun searchGifs(query: String): Result<List<Gif>> {
        delay(GIF_SEARCH)
        val q = query.trim().lowercase()
        if (q == "error") return Result.failure(CoreError("GIPHY is busy. Try again in a while."))
        return Result.success(GIFS.filter { q.isEmpty() || q in it.title.lowercase() })
    }

    /** `send_gif`: the link is the message, which the core draws as the GIF. */
    fun sendGif(channelId: String, gifId: String, replyTo: String?): Result<Unit> {
        val gif = GIFS.firstOrNull { it.id == gifId } ?: return Result.failure(CoreError("Couldn't reach GIPHY."))
        return post(channelId, "https://media.giphy.com/media/$gifId/giphy.gif", replyTo) { it.copy(gif = gif.preview) }
    }

    fun sendSticker(channelId: String, sticker: Sticker) {
        post(channelId, "", null) {
            it.copy(image = ImageRef(sticker.media, 160, 160, null, uploadPending = false, sticker = true), replyExcerpt = "[sticker]")
        }
    }

    /** `attach_file`'s limit, as a guild's default file policy sets it. */
    suspend fun prepareAttachment(path: String, name: String?, image: Boolean): Result<AttachmentDraft> {
        val bytes = withContext(Dispatchers.IO) { File(path).length() }
        if (bytes == 0L || bytes > UPLOAD_LIMIT) {
            return Result.failure(CoreError(if (image) "Image too large (max $UPLOAD_LIMIT bytes)." else "Choose a nonempty file up to ${UPLOAD_LIMIT / 1000} KB."))
        }
        delay(if (image) READ else 0L)
        return Result.success(AttachmentDraft(path, name, bytes, image))
    }

    /**
     * A picture's row comes back from the server at once, marked `upload_pending` until the original
     * lands; a file's only once the server took it.
     */
    suspend fun sendAttachment(channelId: String, text: String, replyTo: String?, attachment: AttachmentDraft): Result<Unit> {
        val bytes = withContext(Dispatchers.IO) { File(attachment.path).readBytes() }
        if (attachment.image) {
            delay(READ)
            val bounds = BitmapFactory.Options().apply { inJustDecodeBounds = true }
            BitmapFactory.decodeByteArray(bytes, 0, bytes.size, bounds)
            val sentinel = media.store(bytes, if (bounds.outMimeType == "image/gif") "gif" else "png")
            val size = (bounds.outWidth to bounds.outHeight).takeIf { it.first > 0 && it.second > 0 }
            val image = ImageRef(sentinel, size?.first, size?.second, attachment.name, uploadPending = true, sticker = false)
            val result = post(channelId, text, replyTo) { it.copy(image = image, replyExcerpt = excerpt(text, image = true)) }
            val id = lastPosted ?: return result
            scope.launch {
                delay(UPLOAD)
                update(channelId, id) { stored -> stored.copy(row = stored.row.copy(image = image.copy(uploadPending = false))) }
            }
            return result
        }
        delay(UPLOAD)
        val sentinel = media.store(bytes, "bin")
        val file = FileRef(attachment.name ?: "file", sentinel, bytes.size.toLong(), System.currentTimeMillis() + 7 * DAY)
        return post(channelId, text, replyTo) { it.copy(attachment = file) }
    }

    private var lastPosted: String? = null

    /** A message of mine at the bottom, quoting [replyTo] when it is still here. */
    private fun post(channelId: String, text: String, replyTo: String?, decorate: (MessageRow) -> MessageRow): Result<Unit> {
        val history = histories[channelId] ?: return Result.failure(CoreError("The server is reconnecting. Your draft has been kept."))
        val (myKey, myName) = me() ?: return Result.failure(CoreError("The server is reconnecting. Your draft has been kept."))
        val quoted = replyTo?.let { id -> history.rows.firstOrNull { it.row.id == id }?.row }
        val id = "$channelId-sent-${sent++}"
        val row = row(id, channelId, myKey, myName, System.currentTimeMillis(), text, reply = quoted?.let(::quote))
        history.rows.add(Stored(decorate(row), emptyMap()))
        lastPosted = id
        publish()
        return Result.success(Unit)
    }

    private val arrivals = HashMap<String, MutableList<MessageRow>>()

    /** A voice invite from [authorKey] at the bottom of [channelId], held until that history is first loaded. */
    fun receiveInvite(channelId: String, authorKey: String, authorName: String, invite: VoiceInviteCard) {
        val now = System.currentTimeMillis()
        val row = row("$channelId-invite-${sent++}", channelId, authorKey, authorName, now, inviteText(invite), expires = now + INVITE_LIFETIME)
            .withInvite(invite)
        val history = histories[channelId]
        if (history == null) {
            arrivals.getOrPut(channelId) { mutableListOf() } += row
            return
        }
        history.rows.add(Stored(row, emptyMap()))
        publish()
    }

    private fun quote(row: MessageRow) =
        ReplyPreview(row.id, row.authorPubkey, row.authorName, row.nameColor, row.replyExcerpt, row.authorAvatar)

    /** Someone answers a send a moment later, typing first, so the indicator and the follow show. */
    private fun answer(channelId: String) {
        typingJob?.cancel()
        val (key, name) = dmPeers[channelId]?.let { it.key to it.name } ?: people[(sent * 3) % people.size]
        if (key == me()?.first) return
        typingJob = scope.launch {
            typing = listOf(name)
            publish()
            delay(TYPING)
            typing = emptyList()
            val history = histories[channelId] ?: return@launch
            val text = LINES[(sent * 5) % LINES.size]
            history.rows.add(Stored(row("$channelId-answer-$sent", channelId, key, name, System.currentTimeMillis(), text), emptyMap()))
            publish()
        }
    }

    private fun update(channelId: String, messageId: String, change: (Stored) -> Stored) {
        val rows = histories[channelId]?.rows ?: return
        val index = rows.indexOfFirst { it.row.id == messageId }
        if (index < 0) return
        rows[index] = change(rows[index])
        publish()
    }

    /** Again with the same rows: a card's Connected follows my call. */
    fun refresh() = publish()

    private fun publish() {
        val open = channel ?: return
        val history = histories[open.id] ?: return
        val myKey = me()?.first
        val rows = history.rows.drop(history.from).map { stored -> dress(stored, myKey) }
        flow.value = windowOf(open, loading = false, rows, history.from > 0, history.firstUnread, history.unread)
    }

    /** What the real core computes per viewer: reactions as mine and names, permissions, bookmarks. */
    private fun dress(stored: Stored, myKey: String?): MessageRow {
        val row = stored.row
        val mine = row.authorPubkey == myKey
        val names = people.toMap()
        return row.copy(
            reactions = stored.reactors.map { (emoji, users) ->
                ReactionChip(emoji, users.size, myKey in users, users.filter { it != myKey }.take(12).map { names[it] ?: it.take(8) })
            },
            canEdit = mine && row.card != MessageCard.Poll,
            canDelete = mine || operator(),
            canPin = operator(),
            canBookmark = bookmarkFlow.value.loaded && !bookmarkFlow.value.busy,
            bookmarked = isSaved(row.channelId, row.id),
            poll = row.poll?.copy(canEnd = mine || operator()),
            voiceInviteCard = row.voiceInviteCard?.let { it.copy(connected = connectedVoice() == it.channelId) },
        )
    }

    private fun windowOf(
        channel: Channel,
        loading: Boolean,
        rows: List<MessageRow>,
        hasOlder: Boolean,
        firstUnread: String?,
        unread: Boolean,
    ) = ChatWindow(
        channelId = channel.id,
        name = channel.name,
        topic = channel.topic,
        isDm = channel.id in dmPeers,
        loading = loading,
        rows = rows,
        hasOlder = hasOlder,
        loadingOlder = loadingOlder,
        firstUnreadId = firstUnread,
        unread = unread,
        typing = typing,
        canSend = !(channel.name == READ_ONLY && !operator()),
        quickReactions = quickReactions(),
        customEmoji = if (channel.id in dmPeers) {
            EMOJI.filter { it.media in saved }.map { it.copy(savedAs = saved[it.media]) }
        } else {
            EMOJI.map { it.copy(guildId = channel.guildId, guildName = guildName(channel.guildId), savedAs = saved[it.media]) }
        },
        gifs = true,
        stickers = channel.id !in dmPeers,
        dmPeer = dmPeers[channel.id]?.key,
        polls = channel.id !in dmPeers,
    )

    /** `quick_reactions`: the latest usable here, topped up from the defaults. */
    private fun quickReactions(): List<String> {
        val out = ArrayList<String>(4)
        for (emoji in recentFlow.value) {
            val code = emoji.removeSurrounding(":").takeIf { emoji.startsWith(":") && emoji.endsWith(":") }
            val usable = if (code != null) EMOJI.any { it.shortcode == code } else UNICODE.any { it.glyph == emoji }
            if (usable) out.add(emoji)
            if (out.size == 4) return out
        }
        for (emoji in QUICK) {
            if (out.size == 4) break
            if (emoji !in out) out.add(emoji)
        }
        return out
    }

    private fun sample(channel: Channel): History {
        dmPeers[channel.id]?.let { return dmSample(channel.id, it) }
        val now = System.currentTimeMillis()
        val seed = abs(channel.id.hashCode())
        val (myKey, myName) = me() ?: (people[0].first to people[0].second)
        val rows = ArrayList<Stored>()
        var author = seed % people.size
        var at = now - HISTORY * 9 * MINUTE
        for (i in 0 until HISTORY) {
            if ((seed + i * 7) % 3 == 0) author = (author + 1 + i % 4) % people.size
            at += if ((seed + i) % 5 == 0) 47 * MINUTE else (1 + (seed + i) % 4) * MINUTE
            val (key, name) = people[author]
            rows.add(Stored(row("${channel.id}-$i", channel.id, key, name, at, LINES[(seed + i) % LINES.size]), emptyMap()))
        }
        val earlier = rows[rows.size - 30].row
        fun add(row: MessageRow, reactors: Map<String, List<String>> = emptyMap()) {
            at += 2 * MINUTE
            rows.add(Stored(row.copy(createdAtMillis = at), reactors))
        }
        val (ana, bruno, chiara) = Triple(people[0], people[1], people[2])
        add(
            row(
                "${channel.id}-marks", channel.id, ana.first, ana.second, 0,
                "**bold** *italic* __underline__ ~~strike~~ and ||a spoiler||",
                nodes = listOf(
                    Node.Bold(listOf(Node.Text("bold"))), Node.Text(" "),
                    Node.Italic(listOf(Node.Text("italic"))), Node.Text(" "),
                    Node.Underline(listOf(Node.Text("underline"))), Node.Text(" "),
                    Node.Strike(listOf(Node.Text("strike"))), Node.Text(" and "),
                    Node.Spoiler(listOf(Node.Text("a spoiler"))),
                ),
            ),
            mapOf("👍" to listOf(bruno.first, chiara.first), "😂" to listOf(myKey)),
        )
        add(
            row(
                "${channel.id}-markdown", channel.id, bruno.first, bruno.second, 0,
                "## Release notes\nSee [the site](https://discordia.world) and run `dx serve`.\n\n- one\n- two\n\n3. three\n4. four\n\n> quoted\n\n```\nfn main() {}\n```\n\n---",
                markdown = true,
                nodes = listOf(
                    Node.Heading(2, listOf(Node.Text("Release notes"))),
                    Node.Paragraph(
                        listOf(
                            Node.Text("See "),
                            Node.Link("https://discordia.world", listOf(Node.Text("the site"))),
                            Node.Text(" and run "),
                            Node.Code("dx serve"),
                            Node.Text("."),
                        ),
                    ),
                    Node.ListBlock(null, listOf(Node.Item(listOf(Node.Text("one"))), Node.Item(listOf(Node.Text("two"))))),
                    Node.ListBlock(3, listOf(Node.Item(listOf(Node.Text("three"))), Node.Item(listOf(Node.Text("four"))))),
                    Node.Quote(listOf(Node.Paragraph(listOf(Node.Text("quoted"))))),
                    Node.CodeBlock("fn main() {}"),
                    Node.Rule,
                ),
            ),
        )
        add(row("${channel.id}-rich", channel.id, chiara.first, chiara.second, 0, "@${ana.second} have you seen https://discordia.world :party: 🔥"))
        add(
            row("${channel.id}-reply", channel.id, ana.first, ana.second, 0, "yes, that one",
                reply = quote(earlier)),
            mapOf(":party:" to listOf(bruno.first)),
        )
        add(row("${channel.id}-jumbo", channel.id, bruno.first, bruno.second, 0, "🔥🎉", jumbo = true))
        add(row("${channel.id}-jumbo-custom", channel.id, bruno.first, bruno.second, 0, ":party: :party:", jumbo = true))
        add(row("${channel.id}-edited", channel.id, chiara.first, chiara.second, 0, "the meetup moved to Saturday", edited = at))
        add(
            row("${channel.id}-image", channel.id, ana.first, ana.second, 0, "golden hour from the roof",
                image = ImageRef(SUNSET, 1600, 900, "sunset.jpg", uploadPending = false, sticker = false)),
        )
        add(row("${channel.id}-square", channel.id, chiara.first, chiara.second, 0, "",
            image = ImageRef("media:${"a2".repeat(32)}.png", null, null, null, uploadPending = false, sticker = false)))
        add(row("${channel.id}-missing", channel.id, bruno.first, bruno.second, 0, "this one never loads",
            image = ImageRef(FakeMedia.MISSING + "0".repeat(56) + ".jpg", 800, 600, null, uploadPending = false, sticker = false)))
        add(row("${channel.id}-gif", channel.id, ana.first, ana.second, 0, "https://media.giphy.com/media/${GIFS[0].id}/giphy.gif").copy(gif = GIFS[0].preview))
        add(row("${channel.id}-sticker", channel.id, chiara.first, chiara.second, 0, "",
            image = ImageRef(STICKERS[0].media, 160, 160, null, uploadPending = false, sticker = true)))
        add(row("${channel.id}-file", channel.id, bruno.first, bruno.second, 0, "",
            attachment = FileRef("notes.pdf", NOTES, 245_000, now + 6 * DAY)))
        add(
            row("${channel.id}-poll", channel.id, chiara.first, chiara.second, 0, "Saturday or Sunday?", card = MessageCard.Poll).copy(
                poll = Poll(
                    answers = listOf(
                        PollAnswer("Saturday", 2, 66, false, "${ana.second}, ${bruno.second}"),
                        PollAnswer("Sunday", 1, 33, false, chiara.second),
                        PollAnswer("Either", 0, 0, false, ""),
                    ),
                    multiple = false,
                    anonymous = false,
                    changeable = true,
                    total = 3,
                    open = true,
                    locked = false,
                    canEnd = false,
                    status = "Ends in 26 h",
                    finalNote = false,
                    closesAtMillis = now + 26 * 60 * MINUTE,
                ),
            ),
        )
        add(
            row("${channel.id}-poll-closed", channel.id, ana.first, ana.second, 0, "Pizza toppings?", card = MessageCard.Poll).copy(
                poll = Poll(
                    answers = listOf(
                        PollAnswer("Mushroom", 3, 50, true, ""),
                        PollAnswer("Pineapple", 1, 16, false, ""),
                        PollAnswer("Olives", 2, 33, true, ""),
                    ),
                    multiple = true,
                    anonymous = true,
                    changeable = false,
                    total = 6,
                    open = false,
                    locked = true,
                    canEnd = false,
                    status = "Poll ended",
                    finalNote = false,
                    closesAtMillis = null,
                ),
            ),
        )
        add(row("${channel.id}-event", channel.id, BOT_KEY, "dice", 0, "Catan night", card = MessageCard.EventNotice, bot = true).copy(eventHost = "🔊 Hangout"))
        add(row("${channel.id}-pinned", channel.id, ana.first, ana.second, 0, "house rules: be kind, no spoilers without bars", pinned = true))
        add(row("${channel.id}-bot", channel.id, BOT_KEY, "dice", 0, "rolled a 17", bot = true))
        add(row("${channel.id}-me", channel.id, bruno.first, bruno.second, 0, "@$myName you're up next", mentionsMe = true, rank = Rank("Regular", "⭐")))
        add(row("${channel.id}-failed", channel.id, myKey, myName, 0, "did this go through?", delivery = Delivery.Failed))
        val hangout = VoiceInviteCard(channel.guildId, "${channel.guildId}/voice", guildName(channel.guildId), "Hangout")
        add(row("${channel.id}-invite", channel.id, chiara.first, chiara.second, 0, inviteText(hangout), expires = now + 90_000).withInvite(hangout))
        val general = channel.name == "general"
        return History(
            rows,
            from = (rows.size - PAGE).coerceAtLeast(0),
            unread = general,
            firstUnread = if (general) rows[rows.size - 8].row.id else null,
        )
    }

    /** Every row kind a conversation draws: delivery marks, pictures, view-once both ways, call history. */
    private fun dmSample(channelId: String, peer: DmPeer): History {
        val now = System.currentTimeMillis()
        val (myKey, myName) = me() ?: (people[0].first to people[0].second)
        val rows = ArrayList<Stored>()
        var at = now - 40 * DM_LINES.size * MINUTE
        DM_LINES.forEachIndexed { i, line ->
            at += 40 * MINUTE
            val mine = i % 3 == 1
            val (key, name) = if (mine) myKey to myName else peer.key to peer.name
            rows.add(Stored(row("$channelId-$i", channelId, key, name, at, line), emptyMap()))
        }
        fun add(row: MessageRow, reactors: Map<String, List<String>> = emptyMap()) {
            at += 3 * MINUTE
            rows.add(Stored(row.copy(createdAtMillis = at), reactors))
        }
        fun picture(viewOnce: Boolean, status: DmImageStatus, mine: Boolean, upload: Boolean = false, error: String? = null) =
            DmImage(viewOnce, status, mine, peer.accepted, upload, error, if (viewOnce) null else 1200, if (viewOnce) null else 900, if (viewOnce) null else "harbour.jpg")
        val earlier = rows[rows.size - 2].row
        add(row("$channelId-missed", channelId, peer.key, peer.name, 0, "").copy(call = CallRecord(CallOutcome.Missed, outgoing = false)))
        add(row("$channelId-answered", channelId, myKey, myName, 0, "").copy(call = CallRecord(CallOutcome.Answered, outgoing = true)))
        add(row("$channelId-reply", channelId, peer.key, peer.name, 0, "sorry, was on the train", reply = quote(earlier)), mapOf("👍" to listOf(myKey)))
        add(row("$channelId-caption", channelId, peer.key, peer.name, 0, "the harbour this morning"))
        add(row("$channelId-picture", channelId, peer.key, peer.name, 0, "").copy(dmImage = picture(false, DmImageStatus.Ready, mine = false)))
        add(row("$channelId-evicted", channelId, peer.key, peer.name, 0, "").copy(dmImage = picture(false, DmImageStatus.Evicted, mine = false)))
        add(row("$channelId-broken", channelId, peer.key, peer.name, 0, "").copy(dmImage = picture(false, DmImageStatus.Failed, mine = false, error = "Couldn't decrypt this image.")))
        add(row("$channelId-once", channelId, peer.key, peer.name, 0, "").copy(dmImage = picture(true, DmImageStatus.Waiting, mine = false)))
        add(row("$channelId-once-mine", channelId, myKey, myName, 0, "").copy(dmImage = picture(true, DmImageStatus.Ready, mine = true)))
        add(row("$channelId-accepted", channelId, myKey, myName, 0, "see you at eight"))
        add(row("$channelId-failed", channelId, myKey, myName, 0, "did this go through?", delivery = Delivery.Failed))
        add(row("$channelId-pending", channelId, myKey, myName, 0, "bringing snacks", delivery = Delivery.Pending))
        val makers = VoiceInviteCard("g-makers", "g-makers/voice", "Makers", "Hangout")
        add(row("$channelId-invite", channelId, peer.key, peer.name, 0, inviteText(makers), expires = now + INVITE_LIFETIME / 2).withInvite(makers))
        arrivals.remove(channelId)?.forEach { rows.add(Stored(it, emptyMap())) }
        return History(rows, from = (rows.size - PAGE).coerceAtLeast(0), unread = false, firstUnread = null)
    }

    private fun row(
        id: String,
        channelId: String,
        authorKey: String,
        authorName: String,
        createdAt: Long,
        content: String,
        nodes: List<Node> = listOf(Node.Text(content)),
        markdown: Boolean = false,
        jumbo: Boolean = false,
        mentionsMe: Boolean = false,
        reply: ReplyPreview? = null,
        image: ImageRef? = null,
        attachment: FileRef? = null,
        card: MessageCard? = null,
        pinned: Boolean = false,
        delivery: Delivery? = null,
        edited: Long? = null,
        expires: Long? = null,
        bot: Boolean = false,
        rank: Rank? = null,
    ) = MessageRow(
        id = id,
        channelId = channelId,
        authorPubkey = authorKey,
        authorName = authorName,
        nameColor = signatureAccent(authorKey),
        rank = rank,
        bot = bot,
        createdAtMillis = createdAt,
        editedAtMillis = edited,
        content = content,
        nodes = if (content.isEmpty()) emptyList() else nodes,
        markdown = markdown,
        jumbo = jumbo,
        spacedMentions = emptyList(),
        mentionsMe = mentionsMe,
        replyExcerpt = excerpt(content, image != null),
        reply = reply,
        reactions = emptyList(),
        authorAvatar = FakeMedia.avatarOf(authorKey),
        image = image,
        attachment = attachment,
        card = card,
        pinned = pinned,
        delivery = delivery,
        editPending = false,
        expiresAtMillis = expires,
        canEdit = false,
        canDelete = false,
        canPin = false,
        canBookmark = false,
        bookmarked = false,
    )

    companion object {
        const val PAGE = 50
        const val SEARCH_PAGE = 100

        /** `poll_card`'s rules and `DURATIONS`, the default a day. */
        val POLL_RULES = PollRules(
            questionChars = 300,
            answerChars = 80,
            minAnswers = 2,
            maxAnswers = 10,
            durations = listOf(
                PollDuration(0, "1 hour", 3_600, false),
                PollDuration(1, "4 hours", 14_400, false),
                PollDuration(2, "1 day", 86_400, true),
                PollDuration(3, "3 days", 259_200, false),
                PollDuration(4, "1 week", 604_800, false),
                PollDuration(5, "Until I end it", null, false),
            ),
        )
        const val HISTORY = 160
        const val LOAD = 600L
        const val SETTLE = 700L
        const val TYPING = 2_500L
        const val RECENT = 16
        const val GIF_SEARCH = 400L
        const val READ = 300L
        const val UPLOAD = 1_500L
        const val UPLOAD_LIMIT = 10_000_000L
        const val MINUTE = 60_000L
        const val DAY = 86_400_000L
        const val READ_ONLY = "clips"
        val BOT_KEY = "0b07" + "00".repeat(30)

        val DM_LINES = listOf(
            "are you around tonight?",
            "yes, after seven",
            "great, the usual place?",
            "sure",
            "I'll bring the board",
            "and I'll bring the bad jokes",
        )

        /** `QUICK_REACTIONS`. */
        val QUICK = listOf("👍", "❤️", "😂", "🎉", "🔥", "👀", "🙏", "✅")

        val EMOJI = listOf(
            CustomEmoji("party", "media:${"c3".repeat(32)}.png"),
            CustomEmoji("milk", "media:${"d4".repeat(32)}.png"),
            CustomEmoji("catjam", "media:${"e5".repeat(32)}.gif"),
        )

        /** A few from every group, in the `emojis` crate's order, so the picker's rail has each. */
        val UNICODE: List<UnicodeEmoji> = listOf(
            EmojiGroup.SmileysAndEmotion to listOf(
                "😀" to "grinning", "😃" to "smiley", "😄" to "smile", "😁" to "grin", "😅" to "sweat_smile",
                "🤣" to "rofl", "😂" to "joy", "🙂" to "slightly_smiling_face", "😉" to "wink", "😊" to "blush",
                "😇" to "innocent", "😍" to "heart_eyes", "😘" to "kissing_heart", "🤔" to "thinking", "😎" to "sunglasses",
                "🥳" to "partying_face", "😴" to "sleeping", "🤯" to "exploding_head", "😢" to "cry", "😭" to "sob",
                "😡" to "rage", "💯" to "100", "❤️" to "heart",
            ),
            EmojiGroup.PeopleAndBody to listOf(
                "👋" to "wave", "👍" to "thumbsup", "👎" to "thumbsdown", "✊" to "fist_raised", "👏" to "clap",
                "🙏" to "pray", "💪" to "muscle", "👀" to "eyes",
            ),
            EmojiGroup.AnimalsAndNature to listOf(
                "🐶" to "dog", "🐱" to "cat", "🦊" to "fox_face", "🐻" to "bear", "🐼" to "panda_face", "🌵" to "cactus",
                "🌸" to "cherry_blossom",
            ),
            EmojiGroup.FoodAndDrink to listOf(
                "🍔" to "hamburger", "🍕" to "pizza", "🍣" to "sushi", "🍩" to "doughnut", "☕" to "coffee", "🍵" to "tea",
                "🍺" to "beer",
            ),
            EmojiGroup.TravelAndPlaces to listOf(
                "🏠" to "house", "🚗" to "car", "🚀" to "rocket", "🌙" to "crescent_moon", "⭐" to "star", "🌈" to "rainbow",
                "🔥" to "fire",
            ),
            EmojiGroup.Activities to listOf(
                "🎉" to "tada", "🏆" to "trophy", "⚽" to "soccer", "🎮" to "video_game", "🎲" to "game_die", "🎨" to "art",
            ),
            EmojiGroup.Objects to listOf(
                "🎧" to "headphones", "💻" to "computer", "💡" to "bulb", "📚" to "books", "📌" to "pushpin", "🔑" to "key",
            ),
            EmojiGroup.Symbols to listOf(
                "♻️" to "recycle", "✅" to "white_check_mark", "❌" to "x", "❓" to "question", "⚠️" to "warning",
            ),
            EmojiGroup.Flags to listOf(
                "🏁" to "checkered_flag", "🚩" to "triangular_flag_on_post", "🏳️" to "white_flag", "🏴" to "black_flag",
            ),
        ).flatMap { (group, list) -> list.map { (glyph, name) -> UnicodeEmoji(glyph, name, group) } }

        val SUNSET = "media:${"a1".repeat(32)}.jpg"
        val NOTES = "media:${"b2".repeat(32)}.bin"

        /** Every GIF here is the one animated fixture, at the shape GIPHY reported for its rendition. */
        val GIFS: List<Gif> = listOf(
            Triple("tea", "Tea time", 178 to 100),
            Triple("wave", "Hello wave", 100 to 100),
            Triple("party", "Party cat", 133 to 100),
            Triple("sleepy", "Sleepy", 100 to 140),
            Triple("victory", "Victory dance", 200 to 100),
            Triple("facepalm", "Facepalm", 120 to 100),
        ).map { (id, title, size) -> Gif(id, title, FakeMedia.sentinel("gif:$id", "gif"), size.first, size.second) }

        val STICKERS: List<Sticker> = listOf("blob_wave", "thumbs", "coffee_cup", "sparkles").mapIndexed { index, code ->
            Sticker("sticker-$index", code, FakeMedia.sentinel("sticker:$code", if (index == 3) "gif" else "png"))
        }

        val LINES = listOf(
            "anyone up for a round tonight?",
            "I can join after nine",
            "pushed the new map, tell me if the spawn feels unfair",
            "the spawn feels unfair",
            "fair",
            "who has the link to last week's notes?",
            "pinned it in the other channel",
            "voice is back, the router was the problem all along",
            "brb, making tea",
            "that patch fixed the echo for me",
            "can we move the meetup to Saturday?",
            "Saturday works",
            "same",
            "I'll bring the projector",
            "good night everyone",
        )

        /** `REPLY_EXCERPT_CHARS`, over the text with its whitespace folded. */
        const val INVITE_LIFETIME = 24 * 60 * 60 * 1000L

        /** The card `voice_invite_card` reads from the link, ending when the row does. */
        fun MessageRow.withInvite(invite: VoiceInviteCard): MessageRow =
            copy(voiceInvite = true, voiceInviteCard = invite.copy(expiresAtMillis = expiresAtMillis))

        /** `invitation`'s text for a member, which is what remains once the link is stripped. */
        fun inviteText(invite: VoiceInviteCard): String =
            "You're invited to voice channel ${invite.channelName} in ${invite.guildName} on Discordia.\n" +
                "Open ${invite.guildName}, then select voice channel ${invite.channelName}."

        fun excerpt(content: String, image: Boolean): String {
            val flat = content.split(Regex("\\s+")).filter { it.isNotEmpty() }.joinToString(" ")
            return when {
                flat.isEmpty() && image -> "[image]"
                flat.length > 120 -> flat.take(120) + "…"
                else -> flat
            }
        }

        /** `identity::color_signature`'s first colour, as ARGB. */
        fun signatureAccent(pubkey: String): Long {
            var h = 0
            for (b in pubkey.encodeToByteArray()) h = h * 31 + (b.toInt() and 0xFF)
            h = h * 1_664_525 + 1_013_904_223
            val u = h.toLong() and 0xFFFF_FFFFL
            val hue = (u % 360).toFloat()
            val sat = (62 + (u shr 9) % 24) / 100f
            val light = (56 + (u shr 17) % 12) / 100f
            return hsl(hue, sat, light)
        }

        private fun hsl(hue: Float, sat: Float, light: Float): Long {
            val c = (1 - abs(2 * light - 1)) * sat
            val x = c * (1 - abs((hue / 60f) % 2 - 1))
            val m = light - c / 2
            val (r, g, b) = when ((hue / 60f).toInt()) {
                0 -> Triple(c, x, 0f)
                1 -> Triple(x, c, 0f)
                2 -> Triple(0f, c, x)
                3 -> Triple(0f, x, c)
                4 -> Triple(x, 0f, c)
                else -> Triple(c, 0f, x)
            }
            fun channel(v: Float) = ((v + m) * 255f).toInt().coerceIn(0, 255).toLong()
            return (0xFFL shl 24) or (channel(r) shl 16) or (channel(g) shl 8) or channel(b)
        }
    }
}
