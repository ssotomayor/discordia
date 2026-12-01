package com.discordia.app.core

import android.util.Log
import com.discordia.app.i18n.Language
import com.discordia.app.model.Channel
import com.discordia.app.model.ChannelKind
import com.discordia.app.model.ChatWindow
import com.discordia.app.model.ConnectionStatus
import com.discordia.app.model.CustomEmoji
import com.discordia.app.model.Delivery
import com.discordia.app.model.FileRef
import com.discordia.app.model.FoundIdentity
import com.discordia.app.model.Guild
import com.discordia.app.model.Identity
import com.discordia.app.model.IdentityDraft
import com.discordia.app.model.ImageRef
import com.discordia.app.model.KnownGuild
import com.discordia.app.model.KnownServer
import com.discordia.app.model.Member
import com.discordia.app.model.MentionCandidate
import com.discordia.app.model.MessageCard
import com.discordia.app.model.MessageRow
import com.discordia.app.model.Rank
import com.discordia.app.model.ReactionChip
import com.discordia.app.model.RelayCount
import com.discordia.app.model.ReplyPreview
import com.discordia.app.model.Selection
import com.discordia.app.model.Session
import com.discordia.app.model.UnicodeEmoji
import com.discordia.app.ffi.Core as Ffi
import com.discordia.app.ffi.CoreException
import com.discordia.app.ffi.Listener
import com.discordia.app.ffi.Platform as FfiPlatform
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Deferred
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.async
import kotlinx.coroutines.channels.Channel as Mailbox
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.launch
import com.discordia.app.ffi.ChannelKind as FfiChannelKind
import com.discordia.app.ffi.ChatWindow as FfiChatWindow
import com.discordia.app.ffi.ConnectionStatus as FfiConnectionStatus
import com.discordia.app.ffi.Delivery as FfiDelivery
import com.discordia.app.ffi.FlatNode as FfiFlatNode
import com.discordia.app.ffi.KnownServer as FfiKnownServer
import com.discordia.app.ffi.MessageRow as FfiMessageRow
import com.discordia.app.ffi.NodeKind as FfiNodeKind
import com.discordia.app.ffi.RowKind as FfiRowKind

/**
 * The [Core] the app runs: the UniFFI core (#566), re-pulled whenever it says something changed.
 * One per process (trap 44), created off the main thread because loading the library takes a while.
 */
class RealCore(private val scope: CoroutineScope, platform: FfiPlatform) : Core {
    private val pulls = Mailbox<Unit>(Mailbox.CONFLATED)
    private val listener = object : Listener {
        override fun changed() {
            pulls.trySend(Unit)
        }
    }
    private val ffi: Deferred<Ffi> = scope.async(Dispatchers.IO) { Ffi(platform, listener) }
    @Volatile private var ready: Ffi? = null

    private val languageFlow = MutableStateFlow(Language.System)
    override val language: StateFlow<Language> = languageFlow.asStateFlow()
    private val identitiesFlow = MutableStateFlow<List<FoundIdentity>>(emptyList())
    override val identities: StateFlow<List<FoundIdentity>> = identitiesFlow.asStateFlow()
    private val activeFlow = MutableStateFlow<Identity?>(null)
    override val activeIdentity: StateFlow<Identity?> = activeFlow.asStateFlow()
    private val relaysFlow = MutableStateFlow(RelayCount(0, 0))
    override val relays: StateFlow<RelayCount> = relaysFlow.asStateFlow()
    private val knownFlow = MutableStateFlow<List<KnownServer>>(emptyList())
    override val knownServers: StateFlow<List<KnownServer>> = knownFlow.asStateFlow()
    private val sessionFlow = MutableStateFlow<Session?>(null)
    override val session: StateFlow<Session?> = sessionFlow.asStateFlow()
    private val connectionFlow = MutableStateFlow(ConnectionStatus.Disconnected)
    override val connection: StateFlow<ConnectionStatus> = connectionFlow.asStateFlow()
    private val errorFlow = MutableStateFlow<String?>(null)
    override val error: StateFlow<String?> = errorFlow.asStateFlow()
    private val guildsFlow = MutableStateFlow<List<Guild>>(emptyList())
    override val guilds: StateFlow<List<Guild>> = guildsFlow.asStateFlow()
    private val channelsFlow = MutableStateFlow<List<Channel>>(emptyList())
    override val channels: StateFlow<List<Channel>> = channelsFlow.asStateFlow()
    private val membersFlow = MutableStateFlow<List<Member>>(emptyList())
    override val members: StateFlow<List<Member>> = membersFlow.asStateFlow()
    private val selectionFlow = MutableStateFlow(NO_SELECTION)
    override val selection: StateFlow<Selection> = selectionFlow.asStateFlow()
    private val chatFlow = MutableStateFlow<ChatWindow?>(null)
    override val chat: StateFlow<ChatWindow?> = chatFlow.asStateFlow()

    @Volatile private var mentions: Pair<String, List<MentionCandidate>>? = null
    @Volatile private var emoji: List<UnicodeEmoji> = emptyList()

    /** A command's own failure, shown until the core's toast or a dismissal replaces it. */
    @Volatile private var commandError: String? = null

    init {
        scope.launch(Dispatchers.Default) {
            val core = try {
                ffi.await().also { ready = it }
            } catch (error: Throwable) {
                Log.e(TAG, "The core did not start", error)
                errorFlow.value = described(error)
                return@launch
            }
            runCatching { emoji = core.unicodeEmoji().map { UnicodeEmoji(it.glyph, it.name) } }
            pulls.trySend(Unit)
            while (true) {
                pulls.receive()
                pull(core)
            }
        }
    }

    /** Pulls only what the current screen shows; equal values do not re-emit, so unchanged slices do not recompose. */
    private suspend fun pull(core: Ffi) {
        try {
            languageFlow.value = Language.fromValue(core.language())
            identitiesFlow.value = core.foundIdentities().map { FoundIdentity(it.pubkey, it.npub, it.displayName) }
            activeFlow.value = core.activeIdentity()?.let { Identity(it.pubkey, it.npub, it.displayName, it.hasPhrase) }
            relaysFlow.value = core.relays().let { RelayCount(it.up.toInt(), it.total.toInt()) }
            knownFlow.value = core.knownServers().map(::known)
            connectionFlow.value = status(core.connection())
            errorFlow.value = core.error() ?: commandError
            val session = core.session()?.let { Session(known(it.server), it.isOperator) }
            sessionFlow.value = session
            if (session == null) {
                guildsFlow.value = emptyList()
                channelsFlow.value = emptyList()
                membersFlow.value = emptyList()
                selectionFlow.value = NO_SELECTION
                chatFlow.value = null
                mentions = null
                return
            }
            guildsFlow.value = core.guilds().map { Guild(it.id, it.name, it.icon, it.ownerPubkey) }
            val picked = core.selection().let { Selection(it.dmMode, it.guildId, it.channelId) }
            selectionFlow.value = picked
            val guild = picked.guildId.takeUnless { picked.dmMode }
            channelsFlow.value = guild?.let { id -> core.channels(id).map(::channel) }.orEmpty()
            membersFlow.value = guild?.let { id ->
                core.members(id).map { Member(it.pubkey, it.name, it.online, it.mobile, it.bot) }
            }.orEmpty()
            val open = picked.channelId
            if (open == null) {
                chatFlow.value = null
                mentions = null
            } else {
                chatFlow.value = chatWindow(core.chatWindow(open))
                mentions = open to core.mentionCandidates(open).map { MentionCandidate(it.pubkey, it.username, it.displayName) }
            }
        } catch (error: CancellationException) {
            throw error
        } catch (error: Exception) {
            Log.w(TAG, "Pull failed: ${described(error)}")
        }
    }

    /** Runs [work] on the started core; a failure becomes [CoreError] with the core's English message. */
    private suspend fun <T> call(work: suspend (Ffi) -> T): Result<T> = try {
        Result.success(work(ffi.await())).also { pulls.trySend(Unit) }
    } catch (error: CancellationException) {
        throw error
    } catch (error: Throwable) {
        Log.w(TAG, "Core call failed", error)
        Result.failure(CoreError(described(error)))
    }

    /** A command the UI does not wait for: a failure is shown as the error. */
    private fun command(work: suspend (Ffi) -> Unit) {
        scope.launch {
            call(work).onFailure {
                commandError = it.message
                errorFlow.value = it.message
            }
        }
    }

    override fun setLanguage(language: Language) = command { it.setLanguage(language.value) }

    override suspend fun draftIdentity(): Result<IdentityDraft> =
        call { it.draftIdentity() }.map { IdentityDraft(it.pubkey, it.phrase, it.suggestedName) }

    override suspend fun confirmIdentity(draft: IdentityDraft, displayName: String): Result<Unit> = call {
        it.confirmIdentity(com.discordia.app.ffi.IdentityDraft(draft.pubkey, draft.phrase, draft.suggestedName), displayName)
    }

    override suspend fun restoreFromPhrase(phrase: String, displayName: String): Result<Unit> =
        call { it.restoreFromPhrase(phrase, displayName) }

    override suspend fun importPrivateKey(key: String, displayName: String): Result<Unit> =
        call { it.importPrivateKey(key, displayName) }

    override suspend fun signIn(pubkey: String): Result<Unit> = call { it.signIn(pubkey) }

    override suspend fun forget(pubkey: String): Result<Unit> = call { it.forget(pubkey) }

    override fun connect(serverKey: String) = command { it.connect(serverKey) }
    override fun joinByCode(code: String) = command { it.joinByCode(code) }
    override fun connectAddress(address: String) = command { it.connectAddress(address) }
    override fun disconnect() = command { it.disconnect() }

    override fun dismissError() {
        commandError = null
        errorFlow.value = null
        command { it.dismissError() }
    }

    override suspend fun selectGuild(guildId: String): String? = call { it.selectGuild(guildId) }.getOrNull()
    override fun selectChannel(channelId: String) = command { it.selectChannel(channelId) }
    override fun loadOlder(channelId: String) = command { it.loadOlder(channelId) }

    override suspend fun send(channelId: String, text: String, replyTo: String?): Result<Unit> =
        call { it.sendMessage(channelId, text, replyTo) }

    override fun edit(channelId: String, messageId: String, text: String) = command { it.editMessage(messageId, text) }
    override fun delete(channelId: String, messageId: String) = command { it.deleteMessage(messageId) }
    override fun react(channelId: String, messageId: String, emoji: String) = command { it.react(messageId, emoji) }
    override fun pin(channelId: String, messageId: String, pinned: Boolean) = command { it.pin(messageId, pinned) }

    // Bookmarks live behind a Dioxus hook (`use_bookmarks`) the core does not run yet.
    override fun toggleBookmark(channelId: String, messageId: String) = Unit

    override fun retry(messageId: String) = command { it.retry(messageId) }
    override fun setTyping(channelId: String) = command { it.setTyping(channelId) }
    override fun markRead(channelId: String) = command { it.markRead(channelId) }
    override fun noteEmojiUsed(emoji: String) = command { it.noteEmojiUsed(emoji) }

    override fun mentionCandidates(channelId: String): List<MentionCandidate> =
        mentions?.takeIf { it.first == channelId }?.second.orEmpty()

    override fun unicodeEmoji(): List<UnicodeEmoji> = emoji

    override fun onNetworkChanged() {
        ready?.onNetworkChanged()
    }

    override fun onAppVisibility(resumed: Boolean) {
        ready?.onAppVisibility(resumed)
    }

    private companion object {
        const val TAG = "Discordia"
        const val MUTED = 0xFF9A9A9AL
        val NO_SELECTION = Selection(dmMode = false, guildId = null, channelId = null)

        /** The core's English message; anything else is the core not running. */
        fun described(error: Throwable): String = when (error) {
            is CoreException.Failed -> error.detail
            else -> "The core has stopped."
        }

        fun known(server: FfiKnownServer) = KnownServer(
            server.key,
            server.label,
            server.route,
            server.guilds.map { KnownGuild(it.id, it.name, it.icon) },
        )

        fun status(status: FfiConnectionStatus) = when (status) {
            FfiConnectionStatus.CONNECTING -> ConnectionStatus.Connecting
            FfiConnectionStatus.RECONNECTING -> ConnectionStatus.Reconnecting
            FfiConnectionStatus.READY -> ConnectionStatus.Ready
            FfiConnectionStatus.DISCONNECTED -> ConnectionStatus.Disconnected
        }

        fun channel(c: com.discordia.app.ffi.Channel) = Channel(
            c.id,
            c.guildId,
            c.name,
            when (c.kind) {
                FfiChannelKind.TEXT -> ChannelKind.Text
                FfiChannelKind.VOICE -> ChannelKind.Voice
                FfiChannelKind.CATEGORY -> ChannelKind.Category
                FfiChannelKind.DIVIDER -> ChannelKind.Divider
            },
            c.topic,
            c.position.toInt(),
        )

        fun arena(node: FfiFlatNode) = ArenaNode(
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

        fun row(r: FfiMessageRow): MessageRow {
            val image = r.media.firstOrNull { it.image }
            val file = r.media.firstOrNull { !it.image }
            return MessageRow(
                id = r.id,
                channelId = r.channelId,
                authorPubkey = r.authorPubkey,
                authorName = r.authorName,
                nameColor = cssColor(r.authorColor, MUTED),
                rank = r.rank?.let { Rank(it.name, it.emoji) },
                bot = r.bot,
                createdAtMillis = r.createdAtMs,
                editedAtMillis = r.editedAtMs,
                content = r.text,
                nodes = markupTree(r.content.map(::arena), r.roots.toInt()),
                markdown = r.markdown,
                jumbo = r.jumbo,
                spacedMentions = r.spacedMentions,
                mentionsMe = r.mentionsMe,
                replyExcerpt = r.replyExcerpt,
                reply = r.reply?.let {
                    ReplyPreview(it.messageId, it.authorPubkey, it.authorName, cssColor(it.authorColor, MUTED), it.excerpt)
                },
                reactions = r.reactions.map { ReactionChip(it.emoji, it.count.toInt(), it.mine, it.others) },
                image = image?.let {
                    ImageRef(it.sentinel, it.width?.toInt(), it.height?.toInt(), it.name, it.uploadPending, it.sticker)
                },
                attachment = file?.let { FileRef(it.name.orEmpty(), it.sentinel, it.size?.toLong() ?: 0L, it.expiresAtMs) },
                card = when (r.kind) {
                    FfiRowKind.POLL -> MessageCard.Poll
                    FfiRowKind.EVENT_NOTICE -> MessageCard.EventNotice
                    FfiRowKind.MESSAGE, FfiRowKind.VOICE_INVITE -> null
                },
                pinned = r.pinned,
                delivery = when (r.delivery) {
                    FfiDelivery.PENDING -> Delivery.Pending
                    FfiDelivery.ACCEPTED -> Delivery.Accepted
                    FfiDelivery.FAILED -> Delivery.Failed
                    null -> null
                },
                editPending = r.editPending,
                expiresAtMillis = r.expiresAtMs,
                canEdit = r.canEdit,
                canDelete = r.canDelete,
                canPin = r.canPin,
                canBookmark = false,
                bookmarked = false,
            )
        }

        fun chatWindow(w: FfiChatWindow) = ChatWindow(
            channelId = w.channelId,
            name = w.channelName,
            topic = w.topic,
            isDm = w.isDm,
            loading = w.loading,
            rows = w.rows.map(::row),
            hasOlder = w.hasOlder,
            loadingOlder = false,
            firstUnreadId = w.unreadFrom,
            unread = w.unread,
            typing = w.typing,
            canSend = w.canSend,
            quickReactions = w.quickReactions,
            customEmoji = w.customEmoji.map { CustomEmoji(it.shortcode, it.media) },
            gifs = w.gifs,
            stickers = w.stickers,
        )
    }
}
