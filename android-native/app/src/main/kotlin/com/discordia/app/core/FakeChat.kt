package com.discordia.app.core

import com.discordia.app.model.Channel
import com.discordia.app.model.ChatWindow
import com.discordia.app.model.CustomEmoji
import com.discordia.app.model.Delivery
import com.discordia.app.model.FileRef
import com.discordia.app.model.ImageRef
import com.discordia.app.model.MentionCandidate
import com.discordia.app.model.MessageCard
import com.discordia.app.model.MessageRow
import com.discordia.app.model.Node
import com.discordia.app.model.Rank
import com.discordia.app.model.ReactionChip
import com.discordia.app.model.ReplyPreview
import com.discordia.app.model.UnicodeEmoji
import kotlin.math.abs
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Job
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.launch

/** [FakeCore]'s conversations: sample history per channel, and sends, edits and reactions against it. */
internal class FakeChat(
    private val scope: CoroutineScope,
    private val people: List<Pair<String, String>>,
    private val me: () -> Pair<String, String>?,
    private val operator: () -> Boolean,
) {
    private val flow = MutableStateFlow<ChatWindow?>(null)
    val window: StateFlow<ChatWindow?> = flow.asStateFlow()

    /** Each channel's whole history, oldest first, and where the window starts in it. */
    private class History(val rows: MutableList<Stored>, var from: Int, var unread: Boolean, val firstUnread: String?)

    /** A row as kept: who reacted is a list of keys, as `Reaction::users` is. */
    private data class Stored(val row: MessageRow, val reactors: Map<String, List<String>>)

    private val histories = HashMap<String, History>()
    private val bookmarks = HashSet<String>()
    private val recent = ArrayList<String>()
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
            reply = quoted?.let { ReplyPreview(it.id, it.authorPubkey, it.authorName, it.nameColor, it.replyExcerpt) },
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

    fun toggleBookmark(channelId: String, messageId: String) {
        if (!bookmarks.add(messageId)) bookmarks.remove(messageId)
        publish()
    }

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
        recent.remove(emoji)
        recent.add(0, emoji)
        while (recent.size > RECENT) recent.removeAt(recent.lastIndex)
        publish()
    }

    fun mentionCandidates(members: List<Pair<String, String>>): List<MentionCandidate> {
        val mine = me()?.let { listOf(it) }.orEmpty()
        return (members + mine).map { (key, name) -> MentionCandidate(key, name, name) }
    }

    /** Someone answers a send a moment later, typing first, so the indicator and the follow show. */
    private fun answer(channelId: String) {
        typingJob?.cancel()
        val (key, name) = people[(sent * 3) % people.size]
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
            canBookmark = true,
            bookmarked = row.id in bookmarks,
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
        isDm = false,
        loading = loading,
        rows = rows,
        hasOlder = hasOlder,
        loadingOlder = loadingOlder,
        firstUnreadId = firstUnread,
        unread = unread,
        typing = typing,
        canSend = !(channel.name == READ_ONLY && !operator()),
        quickReactions = quickReactions(),
        customEmoji = EMOJI,
        gifs = true,
        stickers = true,
    )

    /** `quick_reactions`: the latest usable here, topped up from the defaults. */
    private fun quickReactions(): List<String> {
        val out = ArrayList<String>(4)
        for (emoji in recent) {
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
                reply = ReplyPreview(earlier.id, earlier.authorPubkey, earlier.authorName, earlier.nameColor, earlier.replyExcerpt)),
            mapOf(":party:" to listOf(bruno.first)),
        )
        add(row("${channel.id}-jumbo", channel.id, bruno.first, bruno.second, 0, "🔥🎉", jumbo = true))
        add(row("${channel.id}-jumbo-custom", channel.id, bruno.first, bruno.second, 0, ":party: :party:", jumbo = true))
        add(row("${channel.id}-edited", channel.id, chiara.first, chiara.second, 0, "the meetup moved to Saturday", edited = at))
        add(
            row("${channel.id}-image", channel.id, ana.first, ana.second, 0, "golden hour from the roof",
                image = ImageRef("media:${"a1".repeat(32)}.jpg", 1600, 900, "sunset.jpg", uploadPending = false, sticker = false)),
        )
        add(row("${channel.id}-file", channel.id, bruno.first, bruno.second, 0, "",
            attachment = FileRef("notes.pdf", "media:${"b2".repeat(32)}.bin", 245_000, now + 6 * DAY)))
        add(row("${channel.id}-poll", channel.id, chiara.first, chiara.second, 0, "Saturday or Sunday?", card = MessageCard.Poll))
        add(row("${channel.id}-pinned", channel.id, ana.first, ana.second, 0, "house rules: be kind, no spoilers without bars", pinned = true))
        add(row("${channel.id}-bot", channel.id, BOT_KEY, "dice", 0, "rolled a 17", bot = true))
        add(row("${channel.id}-me", channel.id, bruno.first, bruno.second, 0, "@$myName you're up next", mentionsMe = true, rank = Rank("Regular", "⭐")))
        add(row("${channel.id}-failed", channel.id, myKey, myName, 0, "did this go through?", delivery = Delivery.Failed))
        add(row("${channel.id}-invite", channel.id, chiara.first, chiara.second, 0, "join me in Hangout", expires = now + 90_000))
        val general = channel.name == "general"
        return History(
            rows,
            from = (rows.size - PAGE).coerceAtLeast(0),
            unread = general,
            firstUnread = if (general) rows[rows.size - 8].row.id else null,
        )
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
        const val HISTORY = 160
        const val LOAD = 600L
        const val SETTLE = 700L
        const val TYPING = 2_500L
        const val RECENT = 24
        const val MINUTE = 60_000L
        const val DAY = 86_400_000L
        const val READ_ONLY = "clips"
        const val BOT_KEY = "0b07" + "00".repeat(30)

        /** `QUICK_REACTIONS`. */
        val QUICK = listOf("👍", "❤️", "😂", "🎉", "🔥", "👀", "🙏", "✅")

        val EMOJI = listOf(
            CustomEmoji("party", "media:${"c3".repeat(32)}.png"),
            CustomEmoji("milk", "media:${"d4".repeat(32)}.png"),
            CustomEmoji("catjam", "media:${"e5".repeat(32)}.gif"),
        )

        val UNICODE = listOf(
            "👍" to "thumbsup", "👎" to "thumbsdown", "❤️" to "heart", "😂" to "joy", "🎉" to "tada",
            "🔥" to "fire", "👀" to "eyes", "🙏" to "pray", "✅" to "white_check_mark", "✊" to "fist_raised",
            "😀" to "grinning", "😃" to "smiley", "😄" to "smile", "😁" to "grin", "😅" to "sweat_smile",
            "🤣" to "rofl", "😊" to "blush", "😇" to "innocent", "🙂" to "slightly_smiling_face", "😉" to "wink",
            "😍" to "heart_eyes", "😘" to "kissing_heart", "😎" to "sunglasses", "🤔" to "thinking", "😴" to "sleeping",
            "😢" to "cry", "😭" to "sob", "😡" to "rage", "🤯" to "exploding_head", "🥳" to "partying_face",
            "👋" to "wave", "👏" to "clap", "💪" to "muscle", "🍕" to "pizza", "☕" to "coffee",
            "🌙" to "crescent_moon", "⭐" to "star", "🎮" to "video_game", "🎲" to "game_die", "🚀" to "rocket",
        ).map { (glyph, name) -> UnicodeEmoji(glyph, name) }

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
