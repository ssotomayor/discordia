package com.discordia.app.core

import com.discordia.app.i18n.Language
import com.discordia.app.model.Channel
import com.discordia.app.model.ChannelKind
import com.discordia.app.model.ChatWindow
import com.discordia.app.model.ConnectionStatus
import com.discordia.app.model.FoundIdentity
import com.discordia.app.model.Guild
import com.discordia.app.model.Identity
import com.discordia.app.model.IdentityDraft
import com.discordia.app.model.KnownGuild
import com.discordia.app.model.KnownServer
import com.discordia.app.model.Member
import com.discordia.app.model.MentionCandidate
import com.discordia.app.model.RelayCount
import com.discordia.app.model.Selection
import com.discordia.app.model.Session
import com.discordia.app.model.UnicodeEmoji
import java.security.MessageDigest
import kotlin.random.Random
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Job
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.flow.update
import kotlinx.coroutines.launch

/** Sample data in memory, for building screens before the Rust core exists. Main thread only. */
class FakeCore(private val scope: CoroutineScope) : Core {

    private val languageFlow = MutableStateFlow(Language.System)
    override val language: StateFlow<Language> = languageFlow.asStateFlow()
    override fun setLanguage(language: Language) {
        languageFlow.value = language
    }

    private val identitiesFlow = MutableStateFlow(
        sorted(PEOPLE.take(2).map { FoundIdentity(it.pubkey, it.npub, it.name) }),
    )
    override val identities: StateFlow<List<FoundIdentity>> = identitiesFlow.asStateFlow()

    private val activeFlow = MutableStateFlow<Identity?>(null)
    override val activeIdentity: StateFlow<Identity?> = activeFlow.asStateFlow()

    override suspend fun draftIdentity(): Result<IdentityDraft> {
        delay(SHORT)
        val phrase = List(12) { WORDS.random() }.joinToString(" ")
        val suggested = "user-" + hex(Random.nextBytes(2))
        return Result.success(IdentityDraft(hex(Random.nextBytes(32)), phrase, suggested))
    }

    override suspend fun confirmIdentity(draft: IdentityDraft, displayName: String): Result<Unit> {
        delay(SHORT)
        return save(draft.pubkey, displayName, hasPhrase = true)
    }

    override suspend fun restoreFromPhrase(phrase: String, displayName: String): Result<Unit> {
        delay(SHORT)
        val words = phrase.trim().split(Regex("\\s+")).filter { it.isNotEmpty() }
        if (words.size !in setOf(12, 15, 18, 21, 24)) {
            return failure(
                "invalid recovery phrase: mnemonic has an invalid word count: ${words.size}. " +
                    "Word count must be 12, 15, 18, 21, or 24",
            )
        }
        return save(sha256(words.joinToString(" ")), displayName, hasPhrase = true)
    }

    override suspend fun importPrivateKey(key: String, displayName: String): Result<Unit> {
        delay(SHORT)
        val raw = key.trim()
        if (!raw.startsWith("nsec")) {
            if (raw.any { it !in HEX_DIGITS }) return failure("private key is not hex or nsec: Invalid character")
            if (raw.length != 64) return failure("hex private key must be 32 bytes (64 chars)")
        }
        return save(sha256(raw), displayName, hasPhrase = false)
    }

    override suspend fun signIn(pubkey: String): Result<Unit> {
        delay(SHORT)
        val found = identitiesFlow.value.firstOrNull { it.pubkey == pubkey }
            ?: return failure("that identity is no longer on this machine")
        activeFlow.value = Identity(found.pubkey, found.npub, found.displayName, hasPhrase = true)
        return Result.success(Unit)
    }

    override suspend fun forget(pubkey: String): Result<Unit> {
        identitiesFlow.update { list -> list.filterNot { it.pubkey == pubkey } }
        if (activeFlow.value?.pubkey == pubkey) activeFlow.value = null
        return Result.success(Unit)
    }

    private fun save(pubkey: String, displayName: String, hasPhrase: Boolean): Result<Unit> {
        val npub = "npub1" + pubkey.take(58)
        identitiesFlow.update { list -> sorted(list.filterNot { it.pubkey == pubkey } + FoundIdentity(pubkey, npub, displayName)) }
        activeFlow.value = Identity(pubkey, npub, displayName, hasPhrase)
        return Result.success(Unit)
    }

    override val relays: StateFlow<RelayCount> = MutableStateFlow(RelayCount(up = 3, total = 4)).asStateFlow()

    private val knownFlow = MutableStateFlow(SERVERS.map { it.known })
    override val knownServers: StateFlow<List<KnownServer>> = knownFlow.asStateFlow()

    private val sessionFlow = MutableStateFlow<Session?>(null)
    override val session: StateFlow<Session?> = sessionFlow.asStateFlow()

    private val connectionFlow = MutableStateFlow(ConnectionStatus.Disconnected)
    override val connection: StateFlow<ConnectionStatus> = connectionFlow.asStateFlow()

    private val guildsFlow = MutableStateFlow<List<Guild>>(emptyList())
    override val guilds: StateFlow<List<Guild>> = guildsFlow.asStateFlow()

    private val channelsFlow = MutableStateFlow<List<Channel>>(emptyList())
    override val channels: StateFlow<List<Channel>> = channelsFlow.asStateFlow()

    private val membersFlow = MutableStateFlow<List<Member>>(emptyList())
    override val members: StateFlow<List<Member>> = membersFlow.asStateFlow()

    private val selectionFlow = MutableStateFlow(Selection(dmMode = false, guildId = null, channelId = null))
    override val selection: StateFlow<Selection> = selectionFlow.asStateFlow()

    private val fakeChat = FakeChat(
        scope,
        PEOPLE.map { it.pubkey to it.name },
        me = { activeFlow.value?.let { it.pubkey to it.displayName } },
        operator = { sessionFlow.value?.isOperator == true },
    )
    override val chat: StateFlow<ChatWindow?> = fakeChat.window

    private val remembered = mutableMapOf<String, String>()
    private var sessionJob: Job? = null

    override fun connect(serverKey: String) {
        val server = knownFlow.value.firstOrNull { it.key == serverKey } ?: return
        leave()
        val sample = SERVERS.firstOrNull { it.known.key == serverKey } ?: adHoc(server)
        sessionFlow.value = Session(server, isOperator = sample.operator)
        connectionFlow.value = ConnectionStatus.Connecting
        sessionJob = scope.launch {
            delay(CONNECT)
            guildsFlow.value = sample.guilds
            channelsFlow.value = sample.channels
            connectionFlow.value = ConnectionStatus.Ready
            sample.guilds.firstOrNull()?.let { selectGuild(it.id) }
        }
    }

    override fun joinByCode(code: String) {
        val trimmed = code.trim()
        if (trimmed.isEmpty()) return
        val key = "code:$RENDEZVOUS|$trimmed"
        if (knownFlow.value.none { it.key == key }) {
            knownFlow.update { it + KnownServer(key, trimmed, "Code $trimmed via ${RENDEZVOUS.substringAfter("://")}", emptyList()) }
        }
        connect(key)
    }

    override fun connectAddress(address: String) {
        val typed = address.trim()
        if (typed.isEmpty()) return
        val key = "remote:$typed"
        if (knownFlow.value.none { it.key == key }) {
            knownFlow.update { it + KnownServer(key, typed.substringAfter("://"), typed, emptyList()) }
        }
        connect(key)
    }

    override fun disconnect() = leave()

    override val error: StateFlow<String?> = MutableStateFlow<String?>(null).asStateFlow()
    override fun dismissError() = Unit
    override fun onNetworkChanged() = Unit
    override fun onAppVisibility(resumed: Boolean) = Unit

    private fun leave() {
        sessionJob?.cancel()
        fakeChat.close()
        sessionFlow.value = null
        connectionFlow.value = ConnectionStatus.Disconnected
        guildsFlow.value = emptyList()
        channelsFlow.value = emptyList()
        membersFlow.value = emptyList()
        selectionFlow.value = Selection(dmMode = false, guildId = null, channelId = null)
    }

    override suspend fun selectGuild(guildId: String): String? {
        val channel = remembered[guildId]
            ?: channelsFlow.value.filter { it.guildId == guildId && it.kind == ChannelKind.Text }
                .minWithOrNull(compareBy<Channel> { it.position }.thenBy { it.name })?.id
        membersFlow.value = PEOPLE.mapIndexedNotNull { index, person ->
            if ((index + guildId.length) % 4 == 3) null else Member(person.pubkey, person.name, online = index % 3 != 2, mobile = index % 5 == 1, bot = false)
        }
        selectionFlow.value = Selection(dmMode = false, guildId = guildId, channelId = null)
        channel?.let(this::selectChannel)
        return channel
    }

    override fun selectChannel(channelId: String) {
        val channel = channelsFlow.value.firstOrNull { it.id == channelId } ?: return
        remembered[channel.guildId] = channelId
        selectionFlow.value = Selection(dmMode = false, guildId = channel.guildId, channelId = channelId)
        fakeChat.open(channel)
    }

    override fun loadOlder(channelId: String) = fakeChat.loadOlder(channelId)
    override suspend fun send(channelId: String, text: String, replyTo: String?): Result<Unit> = fakeChat.send(channelId, text, replyTo)
    override fun edit(channelId: String, messageId: String, text: String) = fakeChat.edit(channelId, messageId, text)
    override fun delete(channelId: String, messageId: String) = fakeChat.delete(channelId, messageId)
    override fun react(channelId: String, messageId: String, emoji: String) = fakeChat.react(channelId, messageId, emoji)
    override fun pin(channelId: String, messageId: String, pinned: Boolean) = fakeChat.pin(channelId, messageId, pinned)
    override fun toggleBookmark(channelId: String, messageId: String) = fakeChat.toggleBookmark(channelId, messageId)
    override fun retry(messageId: String) = fakeChat.retry(messageId)
    override fun setTyping(channelId: String) = Unit
    override fun markRead(channelId: String) = fakeChat.markRead(channelId)
    override fun noteEmojiUsed(emoji: String) = fakeChat.noteEmojiUsed(emoji)

    override fun mentionCandidates(channelId: String): List<MentionCandidate> =
        fakeChat.mentionCandidates(membersFlow.value.map { it.pubkey to it.name })

    override fun unicodeEmoji(): List<UnicodeEmoji> = FakeChat.UNICODE

    private class Person(val name: String, val pubkey: String, val npub: String)

    private class SampleServer(
        val known: KnownServer,
        val operator: Boolean,
        val guilds: List<Guild>,
        val channels: List<Channel>,
    )

    private companion object {
        const val SHORT = 250L
        const val CONNECT = 700L
        const val RENDEZVOUS = "wss://rendezvous.discordia.world"
        const val HEX_DIGITS = "0123456789abcdefABCDEF"

        val PEOPLE = listOf(
            Person("ana", "5b6946cdc5a45d9b6c04101c0a5261a275e75379ae5ee91c49f9b6c6ae3a791a", "npub1td55dnw953wekmqyzqwq55np5f67w5me4e0wj8zflxmvdt360ydqrt7val"),
            Person("bruno", "4d09f7d6ccedfb21180ccf8de9a2368a1290bc6e8415c3c1f21e28ba982ddd2b", "npub1f5yl04kvahajzxqve7x7ng3k3gffp0rwss2u8s0jrc5t4xpdm54sj7dugr"),
            Person("chiara", "54e9048f5f00d5c6dccc9246f87c7c145302110d7fb6afa0975748f98786822e", "npub12n5sfr6lqr2udhxvjfr0slruz3fsyygd07m2lgyh2ay0npuxsghqux6qr9"),
            Person("dmitri", "5a7ee135e9146706d015e5112e227bc2f2374c39b7a699d74baa2dcde4a62f81", "npub1tflwzd0fz3nsd5q4u5gjugnmcterwnpek7nfn46t4gkume9x97qskmnep2"),
            Person("emeka", "bf7b5138d9b93ae5497191e443aa225634cb705470a57c6d757647ac969c7caf", "npub1haa4zwxehyaw2jt3j8jy823z2c6vkuz5wzjhcmt4wer6e95u0jhs0qu73h"),
            Person("fumiko", "b4ab0d03e0a22ae45da3e5766f6729c3c3cdfab330043018aa078ad353fd0325", "npub1kj4s6qlq5g4wghdru4mx7eefc0pum74nxqzrqx92q79dx5laqvjsn0gnjc"),
            Person("gael", "9217052325a7ccf7b196c8b536364f90f42a712a89b35ede76b9ba9a9dc9d8bc", "npub1jgts2ge95lx00vvkez6nvdj0jr6z5uf23xe4ahnkhxaf48wfmz7ql7cxt4"),
            Person("hana", "7d8bd56a85793c057682d29b0df11faf5c7996150fc1ba3d17bfe2aaf3607611", "npub10k9a26590y7q2a5z62dsmugl4aw8n9s4plqm50ghhl324umqwcgs2ldx9j"),
            Person("ines", "fd713cb6c75a5a4f7273067832936dd8c2446b6bcb892e13ae9f057e98d95c4f", "npub1l4cnedk8tfdy7unnqeur9ymdmrpyg6mtewyjuyawnuzhaxxet38sq4gvjn"),
            Person("jun", "f001bc6721ba44f66c5be44d25bc77934065cb64844534a5ef57ad3167dfa1e6", "npub17qqmceephfz0vmzmu3xjt0rhjdqxtjmys3znff0027knze7l58nq0p66v0"),
        )

        val WORDS = listOf(
            "apple", "banana", "cherry", "dolphin", "ember", "forest", "garden", "harbor", "island", "jungle",
            "kettle", "lantern", "meadow", "noble", "orbit", "pepper", "quartz", "river", "saddle", "timber",
            "umbrella", "velvet", "window", "yellow",
        )

        fun sampleChannels(guildId: String): List<Channel> = listOf(
            Channel("$guildId/lobby", guildId, "Lobby", ChannelKind.Divider, null, 0),
            Channel("$guildId/general", guildId, "general", ChannelKind.Text, "Say hello", 1),
            Channel("$guildId/clips", guildId, "clips", ChannelKind.Text, null, 2),
            Channel("$guildId/voice", guildId, "Hangout", ChannelKind.Voice, null, 3),
            Channel("$guildId/later", guildId, "Later", ChannelKind.Divider, null, 4),
            Channel("$guildId/planning", guildId, "planning", ChannelKind.Text, "Dates and places", 5),
            Channel("$guildId/late-night", guildId, "Late night", ChannelKind.Voice, null, 6),
        )

        fun guild(id: String, name: String, owner: Person?) = Guild(id, name, null, owner?.pubkey ?: "")

        fun adHoc(server: KnownServer): SampleServer {
            val guild = guild("${server.key}#guild", server.label, null)
            return SampleServer(server, operator = false, listOf(guild), sampleChannels(guild.id))
        }

        val SERVERS: List<SampleServer> = run {
            val night = guild("g-night", "Friday Game Night", PEOPLE[0])
            val books = guild("g-books", "Book Club", PEOPLE[2])
            val makers = guild("g-makers", "Makers", PEOPLE[4])
            listOf(
                SampleServer(
                    KnownServer(
                        "code:$RENDEZVOUS|purple-fox-42", "purple-fox-42",
                        "Code purple-fox-42 via ${RENDEZVOUS.substringAfter("://")}",
                        listOf(KnownGuild(night.id, night.name, null), KnownGuild(books.id, books.name, null)),
                    ),
                    operator = true,
                    guilds = listOf(night, books),
                    channels = sampleChannels(night.id) + sampleChannels(books.id),
                ),
                SampleServer(
                    KnownServer(
                        "remote:wss://chat.example.org", "chat.example.org", "wss://chat.example.org",
                        listOf(KnownGuild(makers.id, makers.name, null)),
                    ),
                    operator = false,
                    guilds = listOf(makers),
                    channels = sampleChannels(makers.id),
                ),
            )
        }

        fun sorted(list: List<FoundIdentity>) =
            list.sortedWith(compareBy<FoundIdentity> { it.displayName.lowercase() }.thenBy { it.pubkey })

        fun hex(bytes: ByteArray) = bytes.joinToString("") { "%02x".format(it) }

        fun sha256(text: String) = hex(MessageDigest.getInstance("SHA-256").digest(text.encodeToByteArray()))

        fun failure(message: String): Result<Unit> = Result.failure(CoreError(message))
    }
}
