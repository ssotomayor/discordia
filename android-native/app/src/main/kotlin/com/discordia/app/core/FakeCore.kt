package com.discordia.app.core

import com.discordia.app.i18n.Language
import com.discordia.app.model.AgentEditor
import com.discordia.app.model.AgentForm
import com.discordia.app.model.AgentPlace
import com.discordia.app.model.AgentPreset
import com.discordia.app.model.AgentsPanel
import com.discordia.app.model.AppConsent
import com.discordia.app.model.AppsPolicy
import com.discordia.app.model.BotCommands
import com.discordia.app.model.CommandDialog
import com.discordia.app.model.CommandInput
import com.discordia.app.model.CommandNoteRow
import com.discordia.app.model.CommandPerson
import com.discordia.app.model.GuildAgents
import com.discordia.app.model.Integrations
import com.discordia.app.model.Intent
import com.discordia.app.model.MessageJump
import com.discordia.app.model.ServerAgentEditor
import com.discordia.app.model.ServerSettingsChanges
import com.discordia.app.model.ServerSettingsForm
import com.discordia.app.model.ServerSettingsSnapshot
import com.discordia.app.model.StreamAudio
import com.discordia.app.model.AttachmentDraft
import com.discordia.app.model.BackupSummary
import com.discordia.app.model.BlobServers
import com.discordia.app.model.CallOutcome
import com.discordia.app.model.CallRecord
import com.discordia.app.model.CameraPreview
import com.discordia.app.model.Channel
import com.discordia.app.model.ChannelAccess
import com.discordia.app.model.ChannelKind
import com.discordia.app.model.ChannelPosition
import com.discordia.app.model.ChatWindow
import com.discordia.app.model.ConnectionStatus
import com.discordia.app.model.Contact
import com.discordia.app.model.CropRect
import com.discordia.app.model.CropShape
import com.discordia.app.model.CroppedImage
import com.discordia.app.model.CustomEmoji
import com.discordia.app.model.DirectoryAnswer
import com.discordia.app.model.DividerStyle
import com.discordia.app.model.DiscordImport
import com.discordia.app.model.DmCall
import com.discordia.app.model.DmImageStatus
import com.discordia.app.model.DmLast
import com.discordia.app.model.DmRow
import com.discordia.app.model.DraftState
import com.discordia.app.model.EventForm
import com.discordia.app.model.EventFormChoices
import com.discordia.app.model.EventHost
import com.discordia.app.model.EventList
import com.discordia.app.model.FileLimits
import com.discordia.app.model.FoundIdentity
import com.discordia.app.model.Gif
import com.discordia.app.model.Guild
import com.discordia.app.model.GuildHub
import com.discordia.app.model.GuildInvite
import com.discordia.app.model.GuildSettings
import com.discordia.app.model.GuildSettingsDraft
import com.discordia.app.model.Identity
import com.discordia.app.model.IdentityDraft
import com.discordia.app.model.KnownGuild
import com.discordia.app.model.KnownServer
import com.discordia.app.model.LastSession
import com.discordia.app.model.Member
import com.discordia.app.model.MemberSort
import com.discordia.app.model.MentionCandidate
import com.discordia.app.model.MessageRow
import com.discordia.app.model.MyAccount
import com.discordia.app.model.MyVoice
import com.discordia.app.model.Permission
import com.discordia.app.model.PollRules
import com.discordia.app.model.ProfileCard
import com.discordia.app.model.RailState
import com.discordia.app.model.RelayCount
import com.discordia.app.model.Role
import com.discordia.app.model.RulesPrompt
import com.discordia.app.model.SavedMessages
import com.discordia.app.model.SearchQuery
import com.discordia.app.model.SearchResults
import com.discordia.app.model.Selection
import com.discordia.app.model.ServerReach
import com.discordia.app.model.Session
import com.discordia.app.model.SoundUpload
import com.discordia.app.model.SoundboardSound
import com.discordia.app.model.StagedSound
import com.discordia.app.model.Sticker
import com.discordia.app.model.StickerShelf
import com.discordia.app.model.SwitchPrompt
import com.discordia.app.model.UnicodeEmoji
import com.discordia.app.model.VideoState
import com.discordia.app.model.VoiceInviteCard
import com.discordia.app.model.VoiceInviteDialog
import com.discordia.app.model.VoiceOccupant
import com.discordia.app.model.VoicePhase
import java.io.File
import java.security.MessageDigest
import kotlin.random.Random
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.Job
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.SharingStarted
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.flow.distinctUntilChanged
import kotlinx.coroutines.flow.map
import kotlinx.coroutines.flow.stateIn
import kotlinx.coroutines.flow.update
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext

/** Sample data in memory, for building screens before the Rust core exists. Main thread only. */
class FakeCore private constructor(
    private val scope: CoroutineScope,
    private val prefs: FakeSettings,
) : Core, SettingsCore by prefs {
    constructor(scope: CoroutineScope) : this(scope, FakeSettings(scope))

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
        phrases[draft.pubkey] = draft.phrase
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
        val pubkey = sha256(words.joinToString(" "))
        phrases[pubkey] = words.joinToString(" ")
        return save(pubkey, displayName, hasPhrase = true)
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
        activeFlow.value = Identity(found.pubkey, found.npub, found.displayName, hasPhrase = true, avatar = FakeMedia.avatarOf(found.pubkey))
        signedIn()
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
        activeFlow.value = Identity(pubkey, npub, displayName, hasPhrase, avatar = FakeMedia.avatarOf(pubkey))
        signedIn()
        return Result.success(Unit)
    }

    private val phrases = HashMap<String, String>().apply { put(PEOPLE[0].pubkey, SAMPLE_PHRASE) }
    private var callScheduled = false

    private fun signedIn() {
        fakeChat.loadBookmarks()
        if (callScheduled) return
        callScheduled = true
        call.scheduleIncoming(PEOPLE[1].pubkey, after = INCOMING_AFTER)
    }

    private val home = FakeHome(PEOPLE)
    override val relays: StateFlow<RelayCount> = home.relays
    override val lastSession: StateFlow<LastSession?> = home.lastSession
    override val connectError: StateFlow<String?> = home.connectError.asStateFlow()
    override val rendezvousServers: StateFlow<List<String>> = home.rendezvous
    override val blobServers: StateFlow<BlobServers> = home.blobServers
    override val googleDriveAvailable: Boolean = true

    private val knownFlow = MutableStateFlow(SERVERS.map { it.known })
    override val knownServers: StateFlow<List<KnownServer>> = knownFlow.asStateFlow()

    private val sessionFlow = MutableStateFlow<Session?>(null)
    override val session: StateFlow<Session?> = sessionFlow.asStateFlow()

    private val connectionFlow = MutableStateFlow(ConnectionStatus.Disconnected)
    override val connection: StateFlow<ConnectionStatus> = connectionFlow.asStateFlow()

    private val selectionFlow = MutableStateFlow(Selection(dmMode = false, guildId = null, channelId = null))
    override val selection: StateFlow<Selection> = selectionFlow.asStateFlow()

    private val workspace = FakeWorkspace(
        PEOPLE,
        me = { activeFlow.value },
        operator = { sessionFlow.value?.isOperator == true },
    )
    override val guilds: StateFlow<List<Guild>> = workspace.guilds
    override val channels: StateFlow<List<Channel>> = workspace.channels
    override val members: StateFlow<List<Member>> = workspace.members
    override val roles: StateFlow<List<Role>> = workspace.roles
    override val voiceOccupants: StateFlow<List<VoiceOccupant>> = workspace.occupants
    override val myVoice: StateFlow<MyVoice> = workspace.voice.asStateFlow()
    override val myAccount: StateFlow<MyAccount?> = workspace.account
    override val dms: StateFlow<List<DmRow>> = workspace.dms.asStateFlow()
    private val requestFlow = MutableStateFlow(sampleRequests())
    override val dmRequestList: StateFlow<List<DmRow>> = requestFlow.asStateFlow()
    private val requestCount = MutableStateFlow(requestFlow.value.size)
    override val dmRequests: StateFlow<Int> = requestCount.asStateFlow()
    override val contacts: StateFlow<List<Contact>> = MutableStateFlow(
        listOf(PEOPLE[0], PEOPLE[2], PEOPLE[5]).map { Contact(it.pubkey, it.name, FakeMedia.avatarOf(it.pubkey)) },
    ).asStateFlow()
    private val notificationFlow = MutableStateFlow<String?>(null)
    override val dmNotificationOpen: StateFlow<String?> = notificationFlow.asStateFlow()

    init {
        workspace.dms.update { sampleInbox(it) }
    }

    private val call = FakeCall(
        scope,
        nameOf = { workspace.nameOf(it) },
        avatarOf = { FakeMedia.avatarOf(it) },
        onBusy = { busy -> workspace.updateVoice { it.copy(dmCall = busy) } },
    )
    override val dmCall: StateFlow<DmCall?> = call.call
    override val micVolume: StateFlow<Int> = prefs.micConfig.map { it.volume }.stateIn(scope, SharingStarted.Eagerly, prefs.micConfig.value.volume)

    private val blobs = FakeMedia().apply {
        shape(FakeChat.SUNSET, 1600, 900)
        file(FakeChat.NOTES, 245_000)
        PEOPLE.forEach { person -> FakeMedia.bannerOf(person.pubkey)?.let { shape(it, 600, 240) } }
    }

    private val fakeChat = FakeChat(
        scope,
        PEOPLE.map { it.pubkey to it.name },
        me = { activeFlow.value?.let { it.pubkey to it.displayName } },
        operator = { sessionFlow.value?.isOperator == true },
        media = blobs,
        guildName = { id -> workspace.guilds.value.firstOrNull { it.id == id }?.name.orEmpty() },
        origin = { sessionFlow.value?.server?.label },
        connectedVoice = { workspace.voice.value.takeIf { it.phase == VoicePhase.Connected }?.channelId },
    )
    override val chat: StateFlow<ChatWindow?> = fakeChat.window

    init {
        scope.launch { workspace.voice.map { it.phase to it.channelId }.distinctUntilChanged().collect { fakeChat.refresh() } }
    }

    private var rulesAccepted: (() -> Unit)? = null

    private val admin = FakeGuildAdmin(
        scope,
        workspace,
        blobs,
        PEOPLE,
        me = { activeFlow.value },
        operator = { sessionFlow.value?.isOperator == true },
        connection = connectionFlow,
        addresses = { inviteAddresses() },
        onJoined = { id -> scope.launch { selectGuild(id) } },
        askRules = { prompt, accept ->
            rulesAccepted = accept
            rulesFlow.value = prompt
        },
    )

    /** `server_addresses`: a code with the address it resolved to, a remote URL unless it is loopback. */
    private fun inviteAddresses(): List<String> {
        val key = sessionFlow.value?.server?.key.orEmpty()
        return when {
            key.startsWith("code:") -> listOf(key.substringAfter('|'), "quic://5b6946cd@203.0.113.7:9001")
            key.startsWith("remote:") -> listOf(key.removePrefix("remote:")).filterNot { "127.0.0.1" in it || "localhost" in it || "[::1]" in it }
            else -> emptyList()
        }
    }
    override val bookmarks: StateFlow<SavedMessages> = fakeChat.bookmarks

    private val tools = FakeTools(
        scope,
        me = { activeFlow.value?.pubkey },
        operator = { sessionFlow.value?.isOperator == true },
        members = { workspace.members.value },
        hosts = { guildId ->
            workspace.channels.value.filter { it.guildId == guildId && (it.kind == ChannelKind.Text || it.kind == ChannelKind.Voice) }
                .map { EventHost(it.id, if (it.kind == ChannelKind.Voice) "🔊 ${it.name}" else "# ${it.name}") }
        },
        openTextChannel = {
            val picked = selectionFlow.value
            workspace.channels.value.firstOrNull { it.id == picked.channelId && it.guildId == picked.guildId && it.kind == ChannelKind.Text }
                ?.let { it.id to it.name }
        },
    )

    private val jumps = HashMap<String, StateFlow<MessageJump?>>()
    private val apps = FakeApps(scope, workspace, connectionFlow, loopback = { inviteAddresses().isEmpty() })
    private val agentStore = FakeAgents(
        scope,
        workspace,
        apps,
        operator = { sessionFlow.value?.isOperator == true && connectionFlow.value == ConnectionStatus.Ready },
        here = ::agentPlaceHere,
        myName = { activeFlow.value?.displayName },
        openDm = ::startDm,
    )
    private val discord = FakeDiscordImport(scope, workspace)
    private val operatorSettings = FakeServerSettings(scope, workspace, apps, connectionFlow, operator = { sessionFlow.value?.isOperator == true })

    /** `agents::current_server`: this session's address, which an agent dials. */
    private fun agentPlaceHere(): AgentPlace? {
        val server = sessionFlow.value?.server ?: return null
        val url = inviteAddresses().firstOrNull() ?: return null
        return AgentPlace.Dial(url, server.label)
    }
    override val recentEmoji: StateFlow<List<String>> = fakeChat.recent

    init {
        prefs.start(object : FakeSettings.Host {
            override val session: StateFlow<Session?> = sessionFlow
            override val voice: StateFlow<MyVoice> = workspace.voice
            override val dmCall: StateFlow<DmCall?> = call.call
            override val savedEmoji: StateFlow<List<CustomEmoji>> = fakeChat.savedEmoji
            override fun me(): Identity? = activeFlow.value
            override fun rename(name: String) = this@FakeCore.rename(name)
            override fun ownsGuild(): Boolean = activeFlow.value?.pubkey?.let { me -> workspace.guilds.value.any { it.ownerPubkey == me } } == true
            override fun leaveSession() = leave()
        })
    }

    private val stickerFlow = MutableStateFlow(StickerShelf())
    override val stickers: StateFlow<StickerShelf> = stickerFlow.asStateFlow()

    private val railFlow = MutableStateFlow(RailState())
    override val rail: StateFlow<RailState> = railFlow.asStateFlow()
    private val switchFlow = MutableStateFlow<SwitchPrompt?>(null)
    override val switchPrompt: StateFlow<SwitchPrompt?> = switchFlow.asStateFlow()
    private val rulesFlow = MutableStateFlow<RulesPrompt?>(null)
    override val rulesPrompt: StateFlow<RulesPrompt?> = rulesFlow.asStateFlow()
    private val profileFlow = MutableStateFlow<ProfileCard?>(null)
    override val profileCard: StateFlow<ProfileCard?> = profileFlow.asStateFlow()
    private val dmProfileFlow = MutableStateFlow<ProfileCard?>(null)
    override val dmProfile: StateFlow<ProfileCard?> = dmProfileFlow.asStateFlow()
    private val toastFlow = MutableStateFlow<String?>(null)
    override val errorToast: StateFlow<String?> = toastFlow.asStateFlow()

    private val media = FakeVoice(
        scope,
        workspace,
        myName = { activeFlow.value?.displayName },
        contacts = { contacts.value.map { it.pubkey } },
        toast = { toastFlow.value = it },
    )
    override val video: StateFlow<VideoState> = media.video
    override val cameraPreview: StateFlow<CameraPreview?> = media.preview
    override val soundboard: StateFlow<List<SoundboardSound>> = media.sounds
    private var pendingVoice: String? = null

    private val remembered = mutableMapOf<String, String>()
    private var sessionJob: Job? = null
    private var switchJob: Job? = null
    private var pendingSwitch: Pair<String, String?>? = null

    override fun connect(serverKey: String) = connectTo(serverKey, guildId = null)

    private fun connectTo(serverKey: String, guildId: String?) {
        val server = knownFlow.value.firstOrNull { it.key == serverKey } ?: return
        leave()
        home.connectError.value = null
        home.remember(server.label)
        val index = SERVERS.indexOfFirst { it.known.key == serverKey }
        sessionFlow.value = Session(server, isOperator = SERVERS.getOrNull(index)?.operator == true)
        connectionFlow.value = ConnectionStatus.Connecting
        val others = knownFlow.value.map { it.key }.filter { it != serverKey }
        railFlow.value = RailState(dmUnread = unreadDms(), reach = others.associateWith { ServerReach.Checking })
        sessionJob = scope.launch {
            delay(CONNECT)
            if (server.route.contains(UNREACHABLE)) {
                leave()
                home.connectError.value = "Couldn't reach ${server.label}.\n\nquic: timed out after 10s\nroute: ${server.route}"
                return@launch
            }
            if (index >= 0) workspace.load(index) else workspace.loadAdHocNamed(server.label)
            connectionFlow.value = ConnectionStatus.Ready
            val known = SERVERS.map { it.known.key }.toSet()
            railFlow.update { rail ->
                rail.copy(
                    reach = others.associateWith { if (it in known) ServerReach.Up else ServerReach.Down },
                    downReason = others.filter { it !in known }.associateWith { "connection refused" },
                )
            }
            val target = guildId?.takeIf { id -> workspace.guilds.value.any { it.id == id } } ?: workspace.defaultGuildId
            target?.let { pickGuild(it) }
            pendingVoice?.let {
                pendingVoice = null
                joinVoice(it)
            }
            if (index == 0) scheduleInvite()
            if (index == 1) {
                rulesFlow.value = RulesPrompt("Makers", "1. Be kind.\n2. Share what you make, credit what you borrow.\n3. No spam or self-promotion.")
            }
        }
    }

    /** An invite to the Hangout arrives by DM a while into the session, as a friend would send one. */
    private fun scheduleInvite() {
        val sender = PEOPLE[2]
        val channelId = "dm-" + sender.pubkey.take(8)
        val session = sessionJob
        scope.launch {
            delay(INVITE_AFTER)
            if (sessionJob !== session || connectionFlow.value != ConnectionStatus.Ready) return@launch
            val invite = VoiceInviteCard("g-night", "g-night/voice", "Friday Game Night", "Hangout")
            fakeChat.receiveInvite(channelId, sender.pubkey, sender.name, invite)
            workspace.dms.update { rows -> rows.map { if (it.channelId == channelId) it.copy(unread = it.unread + 1) else it } }
        }
    }

    override suspend fun joinByCode(code: String, rendezvous: String?): Result<Unit> {
        val trimmed = code.trim()
        if (trimmed.isEmpty()) return Result.success(Unit)
        val through = rendezvous ?: home.findCode(trimmed)
            ?: return failure("No rendezvous in your list knows \u201c$trimmed\u201d. Check the code, or add the rendezvous your friend publishes on.")
        val key = "code:$through|$trimmed"
        if (knownFlow.value.none { it.key == key }) {
            knownFlow.update { it + KnownServer(key, trimmed, "Code $trimmed via ${through.substringAfter("://")}", emptyList()) }
        }
        connect(key)
        return Result.success(Unit)
    }

    override suspend fun connectAddress(address: String): Result<Unit> {
        val url = address.trim()
        val host = url.substringAfter("://").substringBefore('/').substringBeforeLast(':')
        if (url.startsWith("ws://") && host != "127.0.0.1" && host != "localhost" && host != "[::1]") {
            return failure(
                "$url would travel in the clear, readable by everyone on the way. Ask the host for their quic:// address, or use wss:// through a TLS proxy.",
            )
        }
        if (!url.startsWith("quic://") && !url.startsWith("wss://") && !url.startsWith("ws://")) {
            return failure("invalid URL: relative URL without a base")
        }
        val key = "remote:$url"
        if (knownFlow.value.none { it.key == key }) {
            knownFlow.update { it + KnownServer(key, host, url, emptyList()) }
        }
        connect(key)
        return Result.success(Unit)
    }

    // As `AddServerDialog`: the rail lists it without going there.
    override suspend fun addServer(typed: String): Result<Unit> {
        val trimmed = typed.trim()
        if (trimmed.isEmpty()) return Result.success(Unit)
        val known = if ("://" in trimmed) {
            KnownServer("remote:$trimmed", trimmed.substringAfter("://").substringBefore('/'), trimmed, emptyList())
        } else {
            val through = home.findCode(trimmed)
                ?: return failure("No rendezvous in your list knows that code. Check it, or add the rendezvous your friend publishes on from the home screen.")
            KnownServer("code:$through|$trimmed", trimmed, "Code $trimmed via ${through.substringAfter("://")}", emptyList())
        }
        if (knownFlow.value.none { it.key == known.key }) knownFlow.update { it + known }
        return Result.success(Unit)
    }

    override fun reconnect() {
        val label = home.lastSession.value?.label ?: return
        knownFlow.value.firstOrNull { it.label == label }?.let { connect(it.key) }
    }

    override fun addRendezvous(url: String) = home.addRendezvous(url)
    override fun removeRendezvous(url: String) = home.removeRendezvous(url)
    override suspend fun discoverServers(): List<DirectoryAnswer> = home.discover()

    // The account card.

    override fun rename(displayName: String) {
        val me = activeFlow.value ?: return
        activeFlow.value = me.copy(displayName = displayName)
        identitiesFlow.update { list -> sorted(list.map { if (it.pubkey == me.pubkey) it.copy(displayName = displayName) else it }) }
    }

    override fun signOut() {
        leave()
        call.end()
        activeFlow.value = null
    }

    override suspend fun recoveryPhrase(): String? {
        delay(SHORT)
        return activeFlow.value?.pubkey?.let { phrases[it] }
    }

    override suspend fun identityFilePath(): String? =
        activeFlow.value?.let { "/data/user/0/com.discordia.app.debug/no_backup/discordia/identities/${it.pubkey}.json" }

    override fun setEmojiServer(url: String?) = home.setEmoji(url)
    override suspend fun addEmojiServer(address: String): Result<Unit> = home.addEmoji(address)
    override fun removeBlobServer(url: String) = home.removeServer(url)
    override fun setDmFileServer(url: String?) = home.setDmFiles(url)
    override suspend fun addDmFileServer(address: String): Result<Unit> = home.addDmFiles(address)

    // Google Drive.

    override suspend fun backUpToGoogle(password: String?): Result<Unit> {
        val me = activeFlow.value ?: return failure("Couldn't prepare the backup.")
        return home.backUp(me.pubkey, me.displayName, password)
    }

    override suspend fun googleBackups(): Result<List<BackupSummary>> = home.list()

    override suspend fun restoreFromGoogle(pubkey: String, password: String?): Result<Unit> {
        val name = home.open(pubkey, password).getOrElse { return Result.failure(it) }
        return save(pubkey, name, hasPhrase = false)
    }

    override fun disconnect() = leave()

    override fun onNetworkChanged() = Unit
    override fun onAppVisibility(resumed: Boolean) = Unit

    private fun leave() {
        sessionJob?.cancel()
        switchJob?.cancel()
        pendingSwitch = null
        media.left()
        fakeChat.close()
        tools.clear()
        apps.clear()
        agentStore.clearSession()
        operatorSettings.clear()
        discord.clear()
        admin.clear()
        rulesAccepted = null
        sessionFlow.value = null
        connectionFlow.value = ConnectionStatus.Disconnected
        workspace.clear()
        // DM calls are the account's and outlive the server (trap 7).
        if (call.call.value != null) workspace.updateVoice { it.copy(dmCall = true) }
        selectionFlow.value = Selection(dmMode = false, guildId = null, channelId = null)
        railFlow.value = RailState()
        switchFlow.value = null
        rulesFlow.value = null
        profileFlow.value = null
        dmProfileFlow.value = null
        toastFlow.value = null
    }

    override suspend fun selectGuild(guildId: String): String? = pickGuild(guildId)

    private fun pickGuild(guildId: String): String? {
        val channel = remembered[guildId]
            ?: channels.value.filter { it.guildId == guildId && it.kind == ChannelKind.Text }
                .minWithOrNull(compareBy<Channel> { it.position }.thenBy { it.name })?.id
        workspace.select(guildId)
        selectionFlow.value = Selection(dmMode = false, guildId = guildId, channelId = null)
        dmProfileFlow.value = null
        channel?.let(this::selectChannel)
        return channel
    }

    override fun selectChannel(channelId: String) {
        val channel = channels.value.firstOrNull { it.id == channelId } ?: return
        remembered[channel.guildId] = channelId
        if (selectionFlow.value.guildId != channel.guildId) workspace.select(channel.guildId)
        selectionFlow.value = Selection(dmMode = false, guildId = channel.guildId, channelId = channelId)
        dmProfileFlow.value = null
        workspace.markRead(channelId)
        fakeChat.open(channel)
        tools.publish()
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
    override fun markRead(channelId: String) {
        fakeChat.markRead(channelId)
        workspace.markRead(channelId)
    }
    override fun noteEmojiUsed(emoji: String) = fakeChat.noteEmojiUsed(emoji)

    override fun mentionCandidates(channelId: String): List<MentionCandidate> =
        fakeChat.mentionCandidates(members.value.map { it.pubkey to it.name })

    override fun unicodeEmoji(): List<UnicodeEmoji> = FakeChat.UNICODE

    override suspend fun saveEmoji(shortcode: String, media: String, guildId: String): Result<Unit> =
        fakeChat.saveEmoji(shortcode, media, workspace.guilds.value.firstOrNull { it.id == guildId }?.name.orEmpty())
    override fun removeSavedEmoji(media: String) = fakeChat.removeSavedEmoji(media)

    // Pictures.

    override suspend fun media(sentinel: String): ByteArray? = blobs.preview(sentinel)
    override suspend fun originalMedia(sentinel: String): ByteArray? = blobs.original(sentinel)
    override suspend fun cachedMedia(sentinel: String): ByteArray? = blobs.cached(sentinel)

    override suspend fun searchGifs(query: String): Result<List<Gif>> = fakeChat.searchGifs(query)
    override suspend fun sendGif(channelId: String, gifId: String, replyTo: String?): Result<Unit> = fakeChat.sendGif(channelId, gifId, replyTo)

    override fun refreshStickers() {
        tools.publish()
        val guildId = selectionFlow.value.guildId ?: return
        val held = stickerFlow.value.takeIf { it.guildId == guildId }?.stickers ?: FakeChat.STICKERS
        stickerFlow.value = StickerShelf(guildId, held, canManage = sessionFlow.value?.isOperator == true, maxBytes = STICKER_BYTES)
    }

    override fun sendSticker(channelId: String, stickerId: String) {
        stickerFlow.value.stickers.firstOrNull { it.id == stickerId }?.let { fakeChat.sendSticker(channelId, it) }
    }

    override fun deleteSticker(guildId: String, stickerId: String) {
        stickerFlow.update { shelf -> shelf.copy(stickers = shelf.stickers.filterNot { it.id == stickerId }) }
    }

    override suspend fun createSticker(guildId: String, name: String, path: String): Result<Unit> {
        val bytes = withContext(Dispatchers.IO) { File(path).readBytes() }
        if (bytes.size > STICKER_BYTES) return failure("That sticker is over this community's ${STICKER_BYTES / 1000} KB limit. Zoom in or choose a smaller image.")
        val code = name.trim().lowercase().replace(Regex("[^a-z0-9_]"), "_").take(32)
        val sticker = Sticker("sticker-${bytes.size}-$code", code, blobs.store(bytes, "png"))
        stickerFlow.update { it.copy(stickers = it.stickers + sticker) }
        return Result.success(Unit)
    }

    override suspend fun prepareAttachment(channelId: String, path: String, name: String?, image: Boolean): Result<AttachmentDraft> =
        fakeChat.prepareAttachment(path, name, image)

    override suspend fun sendAttachment(
        channelId: String,
        text: String,
        replyTo: String?,
        attachment: AttachmentDraft,
        viewOnce: Boolean,
    ): Result<Unit> = fakeChat.sendAttachment(channelId, text, replyTo, attachment)

    // The rail.

    override fun selectDms() {
        val current = selectionFlow.value
        current.channelId?.takeIf { !current.dmMode }?.let { id -> current.guildId?.let { remembered[it] = id } }
        val preferred = workspace.dms.value.firstOrNull { it.channelId == current.channelId }
            ?: workspace.dms.value.firstOrNull()
        selectionFlow.value = Selection(dmMode = true, guildId = current.guildId, channelId = preferred?.channelId)
        showDm(preferred?.channelId)
        refreshDmProfile()
    }

    override fun requestSwitch(serverKey: String, guildId: String?) {
        if (pendingSwitch == (serverKey to guildId)) return
        switchJob?.cancel()
        pendingSwitch = serverKey to guildId
        switchFlow.value = null
        railFlow.update { it.copy(switchingTo = serverKey) }
        switchJob = scope.launch {
            delay(PROBE)
            val voice = workspace.voice.value
            if (voice.channelId != null) {
                val label = knownFlow.value.firstOrNull { it.key == serverKey }?.label ?: serverKey
                switchFlow.value = SwitchPrompt(label, voice.channelName ?: "voice", hostingOthers = null)
            } else {
                confirmSwitch()
            }
        }
    }

    override fun confirmSwitch() {
        val (key, guild) = pendingSwitch ?: return
        connectTo(key, guild)
    }

    override fun cancelSwitch() {
        switchJob?.cancel()
        pendingSwitch = null
        switchFlow.value = null
        railFlow.update { it.copy(switchingTo = null) }
    }

    override fun setGuildMuted(guildId: String, muted: Boolean) = workspace.setGuildMuted(guildId, muted)
    override fun setDefaultGuild(guildId: String?) = workspace.setDefault(guildId)
    override fun transferOwnership(guildId: String, newOwnerPubkey: String) = workspace.transfer(guildId, newOwnerPubkey)
    override fun deleteGuild(guildId: String) = dropGuild(guildId)
    override fun leaveGuild(guildId: String) = dropGuild(guildId)

    private fun dropGuild(guildId: String) {
        workspace.drop(guildId)
        remembered.remove(guildId)
        if (selectionFlow.value.guildId == guildId) {
            fakeChat.close()
            val next = workspace.defaultGuildId
            if (next != null) pickGuild(next) else selectionFlow.value = Selection(dmMode = false, guildId = null, channelId = null)
        }
    }

    override fun acceptRules() {
        rulesFlow.value = null
        rulesAccepted?.invoke()
        rulesAccepted = null
    }

    override fun declineRules() {
        rulesFlow.value = null
        rulesAccepted = null
    }

    // The channel column.

    override fun createChannel(guildId: String, name: String, kind: ChannelKind, divider: DividerStyle) =
        workspace.createChannel(guildId, name, kind, divider)

    override fun updateChannel(channelId: String, name: String, topic: String?, divider: DividerStyle?) =
        workspace.updateChannel(channelId, name, topic, divider)

    override fun setChannelReadOnly(channelId: String, readOnly: Boolean) = workspace.setReadOnly(channelId, readOnly)
    override fun setChannelMarkdown(channelId: String, markdown: Boolean) = workspace.setMarkdown(channelId, markdown)

    override fun deleteChannel(channelId: String) {
        workspace.deleteChannel(channelId)
        remembered.values.remove(channelId)
        if (selectionFlow.value.channelId == channelId && !selectionFlow.value.dmMode) {
            fakeChat.close()
            selectionFlow.update { it.copy(channelId = null) }
        }
        if (workspace.voice.value.channelId == channelId) leaveVoice()
    }

    override fun reorderChannels(guildId: String, positions: List<ChannelPosition>) = workspace.reorder(positions)
    override fun setChannelAccess(channelId: String, access: ChannelAccess?) = workspace.setAccess(channelId, access)
    override fun setChannelMuted(channelId: String, muted: Boolean) = workspace.setChannelMuted(channelId, muted)

    // DMs.

    override fun openDm(channelId: String) {
        val current = selectionFlow.value
        workspace.dms.update { list -> list.map { if (it.channelId == channelId) it.copy(unread = 0) else it } }
        requestFlow.update { list -> list.map { if (it.channelId == channelId) it.copy(unread = 0) else it } }
        railFlow.update { it.copy(dmUnread = unreadDms()) }
        selectionFlow.value = Selection(dmMode = true, guildId = current.guildId, channelId = channelId)
        showDm(channelId)
        refreshDmProfile()
    }

    private fun showDm(channelId: String?) {
        val inbox = workspace.dms.value.firstOrNull { it.channelId == channelId }
        val row = inbox ?: requestFlow.value.firstOrNull { it.channelId == channelId }
        if (row == null) {
            fakeChat.close()
            return
        }
        fakeChat.openDm(row.channelId, row.peerPubkey, row.name, accepted = inbox != null)
    }

    override fun startDm(pubkey: String) {
        val held = workspace.dms.value.firstOrNull { it.peerPubkey == pubkey }
        if (held != null) {
            openDm(held.channelId)
            return
        }
        val row = DmRow("dm-" + pubkey.take(8), pubkey, workspace.nameOf(pubkey), unread = 0, muted = false, avatar = FakeMedia.avatarOf(pubkey))
        workspace.dms.update { listOf(row) + it }
        openDm(row.channelId)
    }

    override fun forgetDm(pubkey: String) {
        val gone = workspace.dms.value.firstOrNull { it.peerPubkey == pubkey } ?: return
        workspace.dms.update { list -> list.filterNot { it.peerPubkey == pubkey } }
        railFlow.update { it.copy(dmUnread = unreadDms()) }
        if (selectionFlow.value.channelId == gone.channelId) {
            fakeChat.close()
            selectionFlow.update { it.copy(channelId = null) }
        }
        refreshDmProfile()
    }

    override fun acceptDm(pubkey: String) {
        val row = requestFlow.value.firstOrNull { it.peerPubkey == pubkey } ?: return
        dropRequest(pubkey)
        workspace.dms.update { listOf(row) + it }
        fakeChat.setAccepted(row.channelId, accepted = true)
        railFlow.update { it.copy(dmUnread = unreadDms()) }
    }

    override fun ignoreDm(pubkey: String) = dropRequest(pubkey)

    override fun blockDm(pubkey: String) {
        dropRequest(pubkey)
        forgetDm(pubkey)
    }

    private fun dropRequest(pubkey: String) {
        val gone = requestFlow.value.firstOrNull { it.peerPubkey == pubkey } ?: return
        requestFlow.update { list -> list.filterNot { it.peerPubkey == pubkey } }
        requestCount.value = requestFlow.value.size
        if (selectionFlow.value.channelId == gone.channelId && workspace.dms.value.none { it.peerPubkey == pubkey }) {
            fakeChat.close()
            selectionFlow.update { it.copy(channelId = null) }
        }
    }

    override fun setDmMuted(channelId: String, muted: Boolean) =
        workspace.dms.update { list -> list.map { if (it.channelId == channelId) it.copy(muted = muted) else it } }

    override fun dmNotificationHandled() {
        notificationFlow.value = null
    }

    override fun setDmPaneOpen(open: Boolean) = Unit

    // Encrypted DM pictures: drawn like any fake picture, from a sentinel made of the message id.

    override fun watchDmImage(messageId: String, watching: Boolean) {
        if (!watching) return
        val image = fakeChat.rowOf(messageId)?.dmImage ?: return
        if (!image.viewOnce && image.accepted && image.status == DmImageStatus.Waiting) loadDmImage(messageId)
    }

    private fun loadDmImage(messageId: String) {
        fakeChat.updateRow(messageId) { row -> row.copy(dmImage = row.dmImage?.copy(status = DmImageStatus.Loading, error = null)) }
        scope.launch {
            delay(CONNECT)
            fakeChat.updateRow(messageId) { row -> row.copy(dmImage = row.dmImage?.copy(status = DmImageStatus.Ready)) }
        }
    }

    override suspend fun dmImage(messageId: String, original: Boolean): ByteArray? {
        val sentinel = FakeMedia.sentinel("dm:$messageId", "png")
        fakeChat.rowOf(messageId)?.dmImage?.let { image ->
            if (image.width != null && image.height != null) blobs.shape(sentinel, image.width, image.height)
        }
        return if (original) blobs.original(sentinel) else blobs.preview(sentinel)
    }

    override fun retryDmImage(messageId: String) = loadDmImage(messageId)

    override fun cancelDmImage(messageId: String) {
        val row = fakeChat.rowOf(messageId) ?: return
        fakeChat.delete(row.channelId, messageId)
    }

    override suspend fun openViewOnce(channelId: String, messageId: String): Result<ByteArray> {
        delay(CONNECT)
        val bytes = blobs.original(FakeMedia.sentinel("dm:$messageId", "png"))
        if (bytes == null) {
            toastFlow.value = "This picture was already opened."
            return Result.failure(CoreError("This picture was already opened."))
        }
        fakeChat.delete(channelId, messageId)
        return Result.success(bytes)
    }

    // DM calls.

    override fun startCall(peer: String) = call.start(peer)
    override fun acceptCall() = call.accept()
    override fun declineCall() = call.end()
    override fun endCall() = call.end()
    override fun setMicVolume(percent: Int) = prefs.applyMicrophone(prefs.micConfig.value.copy(volume = percent.coerceIn(0, 200)), persist = true)
    override fun setUserMuted(pubkey: String, muted: Boolean) {
        call.setPeerMuted(pubkey, muted)
        workspace.setLocalMute(pubkey, muted)
    }

    /** The sample inbox: a preview of every kind, newest first once sorted. */
    private fun sampleInbox(held: List<DmRow>): List<DmRow> {
        val now = System.currentTimeMillis()
        val lasts = listOf(
            DmLast(now - 4 * MINUTE, mine = false, content = "see you **tonight**", plain = "see you tonight", image = false),
            DmLast(now - 3 * HOUR, mine = true, content = "", plain = "", image = true),
            DmLast(now - 26 * HOUR, mine = true, content = "", plain = "", image = false, call = CallRecord(CallOutcome.Answered, outgoing = true)),
        )
        val more = listOf(PEOPLE[3], PEOPLE[5]).map { person ->
            DmRow("dm-" + person.pubkey.take(8), person.pubkey, person.name, unread = 0, muted = false, avatar = FakeMedia.avatarOf(person.pubkey))
        }
        val extra = listOf(
            DmLast(now - 50 * MINUTE, mine = false, content = "", plain = "", image = false, call = CallRecord(CallOutcome.Missed, outgoing = false)),
            null,
        )
        return held.mapIndexed { i, row -> row.copy(last = lasts.getOrNull(i)) } + more.mapIndexed { i, row -> row.copy(last = extra[i]) }
    }

    private fun sampleRequests(): List<DmRow> {
        val now = System.currentTimeMillis()
        return listOf(PEOPLE[6], PEOPLE[7]).mapIndexed { i, person ->
            DmRow(
                "dm-" + person.pubkey.take(8),
                person.pubkey,
                person.name,
                unread = 1 - i,
                muted = false,
                avatar = FakeMedia.avatarOf(person.pubkey),
                last = DmLast(now - (i + 1) * 2 * HOUR, mine = false, content = if (i == 0) "hi! saw you in **Makers**" else "is this the right key?", plain = "", image = false),
            )
        }
    }

    private fun unreadDms(): Int = workspace.dms.value.sumOf { it.unread }

    private fun refreshDmProfile() {
        val current = selectionFlow.value
        if (!current.dmMode) {
            dmProfileFlow.value = null
            return
        }
        val dm = workspace.dms.value.firstOrNull { it.channelId == current.channelId } ?: workspace.dms.value.firstOrNull()
        dmProfileFlow.value = dm?.let { workspace.profile(it.peerPubkey, inGuild = false) }
    }

    // Voice: a call connects, people talk, streams and cameras come and go (`FakeVoice`).

    override fun joinVoice(channelId: String) {
        if (workspace.voice.value.dmCall) {
            toastFlow.value = "End your DM call before joining a voice channel."
            return
        }
        if (workspace.voice.value.channelId != null) leaveVoice()
        workspace.join(channelId)
        scope.launch {
            delay(SHORT * 2)
            workspace.connected()
            if (workspace.voice.value.channelId == channelId) media.connected()
        }
    }

    override fun leaveVoice() {
        workspace.leave()
        media.left()
    }

    override fun toggleMute() = workspace.updateVoice { it.copy(muted = !it.muted) }
    override fun toggleDeafen() = workspace.updateVoice { it.copy(deafened = !it.deafened) }
    override fun toggleCamera() = media.toggleCamera()
    override fun toggleScreenShare(preset: String, withAudio: Boolean) = media.toggleShare(preset)
    override fun toggleSoundboard() = workspace.updateVoice { it.copy(soundboardOpen = !it.soundboardOpen) }
    override fun toggleWatchScreen(pubkey: String) = workspace.toggleWatch(screen = true, pubkey)
    override fun toggleWatchCamera(pubkey: String) = workspace.toggleWatch(screen = false, pubkey)
    override fun setUserVolume(pubkey: String, percent: Int) {
        workspace.setVolume(pubkey, percent)
        call.setPeerVolume(pubkey, percent)
    }

    override fun setVideoVisible(visible: Boolean) = Unit
    override val streamAudio: StateFlow<List<StreamAudio>> get() = media.streamAudio
    override fun setStreamVolume(pubkey: String, percent: Int) = media.setStreamVolume(pubkey, percent)
    override fun setStreamMuted(pubkey: String, muted: Boolean) = media.setStreamMuted(pubkey, muted)
    override fun startCameraPreview(deviceId: String?, height: Int, fps: Int) = media.startPreview(deviceId, height)
    override fun stopCameraPreview() = media.stopPreview()
    override fun playSound(soundId: String) = media.playSound(soundId)

    override fun toggleSoundFavorite(soundId: String) {
        val now = !(soundboard.value.firstOrNull { it.id == soundId }?.favorite ?: admin.isFavorite(soundId))
        media.setFavorite(soundId, now)
        admin.setFavorite(soundId, now)
    }

    override fun openVoiceInvite(channelId: String) = media.openInvite(channelId)
    override fun voiceInviteDialog(channelId: String, query: String): StateFlow<VoiceInviteDialog> = media.inviteDialog(channelId, query)
    override suspend fun sendVoiceInvite(channelId: String, pubkey: String): Result<Unit> = media.sendInvite(channelId, pubkey)

    override suspend fun followVoiceInvite(messageId: String): Result<Unit> {
        val row = fakeChat.rowOf(messageId) ?: return failure("That message is not a voice invitation.")
        val invite = row.voiceInviteCard?.takeIf { row.voiceInvite } ?: return failure("That message is not a voice invitation.")
        when {
            row.expiresAtMillis?.let { System.currentTimeMillis() >= it } == true -> return failure("This invitation has expired.")
            workspace.voice.value.dmCall -> return failure("End your DM call before joining a voice channel.")
            workspace.voice.value.channelId == invite.channelId -> Unit
            channels.value.any { it.id == invite.channelId } -> {
                if (selectionFlow.value.guildId != invite.guildId || selectionFlow.value.dmMode) pickGuild(invite.guildId)
                joinVoice(invite.channelId)
            }
            else -> {
                val server = SERVERS.firstOrNull { s -> s.known.guilds.any { it.id == invite.guildId } }
                    ?: return failure("Server connection details are missing from this invitation.")
                pendingVoice = invite.channelId
                requestSwitch(server.known.key, invite.guildId)
            }
        }
        return Result.success(Unit)
    }

    // Members.

    override suspend fun membersOf(guildId: String): List<Member> = workspace.membersOf(guildId)
    override fun kick(guildId: String, pubkey: String) = workspace.removeMember(guildId, pubkey)
    override fun ban(guildId: String, pubkey: String) = workspace.removeMember(guildId, pubkey)

    override fun setRole(guildId: String, pubkey: String, roleId: String, assigned: Boolean) {
        workspace.setRole(guildId, pubkey, roleId, assigned)
        refreshProfile()
    }

    override fun addXp(guildId: String, pubkey: String, delta: Long) {
        workspace.addXp(guildId, pubkey, delta)
        refreshProfile()
    }

    override fun setXp(guildId: String, pubkey: String, xp: Long) {
        workspace.setXp(guildId, pubkey, xp)
        refreshProfile()
    }

    override fun disconnectVoice(guildId: String, pubkey: String) = workspace.disconnect(guildId, pubkey)

    // Profiles.

    override fun openProfile(pubkey: String) {
        profileFlow.value = workspace.profile(pubkey, inGuild = true)
    }

    override fun closeProfile() {
        profileFlow.value = null
    }

    override fun setContact(pubkey: String, keep: Boolean) {
        workspace.toggleContact(pubkey, keep)
        refreshProfile()
        refreshDmProfile()
    }

    private fun refreshProfile() {
        profileFlow.value?.let { profileFlow.value = workspace.profile(it.pubkey, inGuild = true) }
    }

    override fun dismissToast() {
        toastFlow.value = null
    }

    // Jumps, chat tools, polls, events, bookmarks, bot commands.

    override fun jumpToMessage(channelId: String, messageId: String, atMillis: Long) = fakeChat.jumpTo(channelId, messageId, atMillis)

    override fun messageJump(channelId: String): StateFlow<MessageJump?> = jumps.getOrPut(channelId) {
        fakeChat.jump.map { it?.takeIf { jump -> jump.channelId == channelId } }.stateIn(scope, SharingStarted.Eagerly, null)
    }

    override fun jumpDone() = fakeChat.jumpDone()
    override fun openChatTools(channelId: String) = tools.publish()

    override suspend fun searchMessages(channelId: String, query: SearchQuery, offset: Int): Result<SearchResults> =
        fakeChat.search(channelId, query, offset)

    override suspend fun pinnedMessages(channelId: String, offset: Int): Result<SearchResults> =
        fakeChat.search(channelId, SearchQuery(pinnedOnly = true), offset)

    override fun fileLimits(guildId: String): StateFlow<FileLimits?> = tools.fileLimits(guildId)

    override suspend fun setFileLimits(guildId: String, filesKb: Long, avatarsKb: Long, stickersKb: Long, days: Int): Result<Unit> =
        tools.setFileLimits(guildId, filesKb, avatarsKb, stickersKb, days)

    override fun pollRules(): PollRules = FakeChat.POLL_RULES

    override suspend fun createPoll(
        channelId: String,
        question: String,
        answers: List<String>,
        anonymous: Boolean,
        multiple: Boolean,
        changeable: Boolean,
        duration: Int,
    ): Result<Unit> = fakeChat.createPoll(channelId, question, answers, anonymous, multiple, changeable, duration)

    override fun votePoll(messageId: String, option: Int) = fakeChat.votePoll(messageId, option)
    override fun endPoll(messageId: String) = fakeChat.endPoll(messageId)

    override fun guildEvents(guildId: String): StateFlow<EventList> = tools.guildEvents(guildId)
    override suspend fun eventForm(guildId: String, eventId: String?): Result<EventFormChoices> = tools.eventForm(guildId, eventId)
    override suspend fun saveEvent(guildId: String, eventId: String?, form: EventForm): Result<Unit> = tools.saveEvent(guildId, eventId, form)
    override fun deleteEvent(guildId: String, eventId: String) = tools.deleteEvent(guildId, eventId)
    override suspend fun eventCover(guildId: String, path: String): Result<String> = tools.eventCover(path)

    override fun removeBookmark(key: String, messageId: String) = fakeChat.removeBookmark(key, messageId)
    override fun reloadBookmarks() = fakeChat.loadBookmarks()

    override fun botCommands(guildId: String, botPubkey: String): StateFlow<BotCommands?> = tools.botCommands(guildId, botPubkey)

    override suspend fun commandDialog(guildId: String, botPubkey: String, commandId: String, inputs: List<CommandInput>): Result<CommandDialog?> =
        Result.success(tools.commandDialog(guildId, botPubkey, commandId, inputs))

    override suspend fun commandPeople(guildId: String, query: String, picked: List<String>): List<CommandPerson> = tools.commandPeople(query, picked)

    override suspend fun invokeCommand(guildId: String, channelId: String, botPubkey: String, commandId: String, inputs: List<CommandInput>): Result<Unit> =
        tools.invoke(guildId, channelId, botPubkey, commandId, inputs).onSuccess { closeProfile() }

    override fun commandNotes(channelId: String): StateFlow<List<CommandNoteRow>> = tools.commandNotes(channelId)
    override fun dismissCommandNote(invocationId: String) = tools.dismissNote(invocationId)

    // Invites, Add guild and guild settings (`FakeGuildAdmin`).

    override fun openGuildInvite(guildId: String) = admin.openInvite(guildId)
    override fun guildInvite(guildId: String): StateFlow<GuildInvite?> = admin.invite(guildId)
    override fun rotateInvite(guildId: String) = admin.rotate(guildId)
    override fun openGuildHub() = admin.openHub()
    override fun guildHub(filter: String): StateFlow<GuildHub> = admin.hub(filter)
    override suspend fun createGuild(name: String): Result<Unit> = if (discord.locked) Result.success(Unit) else admin.create(name)
    override suspend fun joinGuild(guildId: String): Result<Unit> = if (discord.locked) Result.success(Unit) else admin.join(guildId)
    override suspend fun joinByInvite(code: String): Result<Unit> = if (discord.locked) Result.success(Unit) else admin.joinByInvite(code)
    override suspend fun browseGuilds(more: Boolean): Result<Unit> = admin.browse(more)
    override fun openDiscordImport() = discord.open()
    override val discordImport: StateFlow<DiscordImport> get() = discord.snapshot
    override fun setDiscordToken(token: String) = discord.setToken(token)
    override fun findDiscordServers() = discord.find()
    override suspend fun chooseDiscordServer(serverId: String): Result<Unit> = discord.choose(serverId)
    override fun discordImportBack() = discord.back()
    override fun startDiscordImport() = discord.start()
    override suspend fun closeDiscordImport(): Boolean = discord.close()
    // As the panel's Open guild: the guild selected, no channel opened.
    override fun openImportedGuild() {
        val made = discordImport.value.guildId
        discord.openGuild()
        made?.let {
            workspace.select(it)
            selectionFlow.value = Selection(dmMode = false, guildId = it, channelId = null)
        }
    }
    override fun openGuildSettings(guildId: String) = admin.openSettings(guildId)
    override fun guildSettings(guildId: String): StateFlow<GuildSettings?> = admin.settings(guildId)
    override suspend fun guildSettingsChanges(guildId: String, draft: GuildSettingsDraft): Result<DraftState> = admin.changes(guildId, draft)
    override suspend fun saveGuildSettings(guildId: String, draft: GuildSettingsDraft): Result<Unit> = admin.save(guildId, draft)
    override fun setMemberSort(guildId: String, sort: MemberSort) = admin.setMemberSort(guildId, sort)
    override fun unban(guildId: String, pubkey: String) = admin.unban(guildId, pubkey)

    override suspend fun saveRole(guildId: String, roleId: String?, name: String, color: String?, permissions: List<Permission>): Result<Unit> =
        admin.saveRole(guildId, roleId, name, color, permissions)

    override fun deleteRole(guildId: String, roleId: String) = admin.deleteRole(guildId, roleId)
    override fun moveRole(guildId: String, roleId: String, targetId: String) = admin.moveRole(guildId, roleId, targetId)
    override suspend fun addEmoji(guildId: String, shortcode: String, path: String): Result<Unit> = admin.addEmoji(guildId, shortcode, path)
    override suspend fun renameEmoji(guildId: String, emojiId: String, shortcode: String): Result<Unit> = admin.renameEmoji(guildId, emojiId, shortcode)
    override fun deleteEmoji(guildId: String, emojiId: String) = admin.deleteEmoji(guildId, emojiId)
    override suspend fun stageSound(guildId: String, path: String): Result<StagedSound> = admin.stageSound(guildId, path)
    override fun stagedSounds(guildId: String): StateFlow<List<StagedSound>> = admin.staged(guildId)

    // The fake has no audio to play: a preview is the press itself.
    override fun previewStagedSound(key: Long) = Unit
    override fun discardSound(key: Long) = admin.discard(key)

    // The fake plays no audio, staged or stored.
    override fun previewSound(guildId: String, soundId: String) = Unit
    override suspend fun addSounds(guildId: String, sounds: List<SoundUpload>): Result<Unit> = admin.addSounds(guildId, sounds)
    override suspend fun renameSound(guildId: String, soundId: String, name: String): Result<Unit> = admin.renameSound(guildId, soundId, name)
    override fun setSoundEmoji(guildId: String, soundId: String, emoji: String?) = admin.setSoundEmoji(guildId, soundId, emoji)
    override fun deleteSound(guildId: String, soundId: String) = admin.deleteSound(guildId, soundId)
    override suspend fun setGuildAccent(guildId: String, hex: String?): Result<Unit> = admin.setAccent(guildId, hex)

    override suspend fun profilePicture(path: String, shape: CropShape, rect: CropRect): Result<String> {
        val cropped = prefs.cropImage(path, shape, rect).getOrElse { return Result.failure(it) }
        val bytes = withContext(Dispatchers.IO) { File(cropped.path).let { file -> file.readBytes().also { file.delete() } } }
        if (bytes.size > PICTURE_BYTES) {
            return Result.failure(CoreError("This image is ${bytes.size} bytes after cropping — the limit is 2 MiB (2,097,152 bytes)."))
        }
        return Result.success(blobs.store(bytes, "png"))
    }

    // Integrations, bot commands, agents and server settings.

    override fun openIntegrations(guildId: String) = apps.open(guildId)
    override fun integrations(guildId: String): StateFlow<Integrations?> = apps.integrations(guildId)
    override suspend fun lookUpApp(guildId: String, input: String): Result<Unit> = apps.lookUp(guildId, input)
    override fun clearAppLookup() = apps.clearLookup()
    override suspend fun installApp(guildId: String, botPubkey: String): Result<Unit> = apps.install(guildId, botPubkey)

    override suspend fun installBotManually(guildId: String, pubkey: String, name: String, permissions: List<Permission>, intents: List<Intent>): Result<Unit> =
        apps.installManually(guildId, pubkey, name, permissions, intents)

    override suspend fun approveAppUpdate(guildId: String, botPubkey: String): Result<Unit> = apps.approveUpdate(guildId, botPubkey)
    override suspend fun uninstallApp(guildId: String, botPubkey: String): Result<Unit> = apps.uninstall(guildId, botPubkey)

    override fun openAgents() = agentStore.open()
    override val agents: StateFlow<AgentsPanel> get() = agentStore.panel
    override suspend fun agentEditor(pubkey: String?): Result<AgentEditor> = agentStore.editor(pubkey)
    override suspend fun saveAgent(pubkey: String?, form: AgentForm, apiKey: String): Result<String> = agentStore.save(pubkey, form, apiKey)
    override suspend fun deleteAgent(pubkey: String): Result<Unit> = agentStore.delete(pubkey)
    override suspend fun setAgentEnabled(pubkey: String, enabled: Boolean): Result<Unit> = agentStore.setEnabled(pubkey, enabled)
    override suspend fun stopAgentOn(pubkey: String, place: AgentPlace): Result<Unit> = agentStore.stopOn(pubkey, place)

    override suspend fun agentModels(pubkey: String?, form: AgentForm, apiKey: String, server: Boolean): Result<List<String>> =
        agentStore.models(pubkey, form, apiKey, server)

    override suspend fun tryAgent(pubkey: String?, form: AgentForm, apiKey: String, question: String, server: Boolean): Result<String> =
        agentStore.tryIt(pubkey, form, apiKey, question, server)

    override fun agentDisclosed(preset: AgentPreset, baseUrl: String): String = FakeAgents.disclosed(preset, baseUrl)
    override suspend fun messageAgent(pubkey: String): Result<Unit> = agentStore.message(pubkey)
    override suspend fun serverAgentEditor(pubkey: String?): Result<ServerAgentEditor> = agentStore.serverEditor(pubkey)

    override suspend fun saveServerAgent(
        pubkey: String?,
        form: AgentForm,
        guilds: List<String>,
        offered: Boolean,
        guildDailyTokens: Long,
        apiKey: String,
    ): Result<Unit> = agentStore.saveOnServer(pubkey, form, guilds, offered, guildDailyTokens, apiKey)

    override suspend fun deleteServerAgent(pubkey: String): Result<Unit> = agentStore.deleteOnServer(pubkey)
    override fun guildAgents(guildId: String): StateFlow<GuildAgents> = agentStore.guildAgents(guildId)
    override suspend fun agentConsent(guildId: String, pubkey: String): Result<AppConsent> = agentStore.consent(guildId, pubkey)
    override suspend fun installAgent(guildId: String, pubkey: String): Result<Unit> = agentStore.install(guildId, pubkey)

    override fun openServerSettings() = operatorSettings.open()
    override val serverSettings: StateFlow<ServerSettingsSnapshot?> get() = operatorSettings.snapshot
    override suspend fun serverSettingsChanges(form: ServerSettingsForm): Result<ServerSettingsChanges> = operatorSettings.changes(form)
    override suspend fun saveServerSettings(form: ServerSettingsForm, confirmed: Boolean): Result<Unit> = operatorSettings.save(form, confirmed)
    override fun setAppsPolicy(policy: AppsPolicy) = operatorSettings.setPolicy(policy)
    override suspend fun setAppApproved(key: String, approved: Boolean): Result<Unit> = operatorSettings.setApproved(key, approved)
    override suspend fun setAppBanned(key: String, banned: Boolean): Result<Unit> = operatorSettings.setBanned(key, banned)

    private class SampleServer(val known: KnownServer, val operator: Boolean)

    private companion object {
        const val SHORT = 250L
        const val STICKER_BYTES = 2L * 1024 * 1024
        const val PICTURE_BYTES = 2_097_152
        const val CONNECT = 700L
        const val PROBE = 500L
        const val RENDEZVOUS = FakeHome.RENDEZVOUS
        const val UNREACHABLE = "down.example"
        const val MINUTE = 60_000L
        const val HOUR = 3_600_000L
        const val INCOMING_AFTER = 25_000L
        const val INVITE_AFTER = 40_000L
        const val SAMPLE_PHRASE = "ember forest garden harbor island jungle kettle lantern meadow orbit pepper quartz"
        const val HEX_DIGITS = "0123456789abcdefABCDEF"

        val PEOPLE = listOf(
            FakePerson("ana", "5b6946cdc5a45d9b6c04101c0a5261a275e75379ae5ee91c49f9b6c6ae3a791a", "npub1td55dnw953wekmqyzqwq55np5f67w5me4e0wj8zflxmvdt360ydqrt7val"),
            FakePerson("bruno", "4d09f7d6ccedfb21180ccf8de9a2368a1290bc6e8415c3c1f21e28ba982ddd2b", "npub1f5yl04kvahajzxqve7x7ng3k3gffp0rwss2u8s0jrc5t4xpdm54sj7dugr"),
            FakePerson("chiara", "54e9048f5f00d5c6dccc9246f87c7c145302110d7fb6afa0975748f98786822e", "npub12n5sfr6lqr2udhxvjfr0slruz3fsyygd07m2lgyh2ay0npuxsghqux6qr9"),
            FakePerson("dmitri", "5a7ee135e9146706d015e5112e227bc2f2374c39b7a699d74baa2dcde4a62f81", "npub1tflwzd0fz3nsd5q4u5gjugnmcterwnpek7nfn46t4gkume9x97qskmnep2"),
            FakePerson("emeka", "bf7b5138d9b93ae5497191e443aa225634cb705470a57c6d757647ac969c7caf", "npub1haa4zwxehyaw2jt3j8jy823z2c6vkuz5wzjhcmt4wer6e95u0jhs0qu73h"),
            FakePerson("fumiko", "b4ab0d03e0a22ae45da3e5766f6729c3c3cdfab330043018aa078ad353fd0325", "npub1kj4s6qlq5g4wghdru4mx7eefc0pum74nxqzrqx92q79dx5laqvjsn0gnjc"),
            FakePerson("gael", "9217052325a7ccf7b196c8b536364f90f42a712a89b35ede76b9ba9a9dc9d8bc", "npub1jgts2ge95lx00vvkez6nvdj0jr6z5uf23xe4ahnkhxaf48wfmz7ql7cxt4"),
            FakePerson("hana", "7d8bd56a85793c057682d29b0df11faf5c7996150fc1ba3d17bfe2aaf3607611", "npub10k9a26590y7q2a5z62dsmugl4aw8n9s4plqm50ghhl324umqwcgs2ldx9j"),
            FakePerson("ines", "fd713cb6c75a5a4f7273067832936dd8c2446b6bcb892e13ae9f057e98d95c4f", "npub1l4cnedk8tfdy7unnqeur9ymdmrpyg6mtewyjuyawnuzhaxxet38sq4gvjn"),
            FakePerson("jun", "f001bc6721ba44f66c5be44d25bc77934065cb64844534a5ef57ad3167dfa1e6", "npub17qqmceephfz0vmzmu3xjt0rhjdqxtjmys3znff0027knze7l58nq0p66v0"),
        )

        val WORDS = listOf(
            "apple", "banana", "cherry", "dolphin", "ember", "forest", "garden", "harbor", "island", "jungle",
            "kettle", "lantern", "meadow", "noble", "orbit", "pepper", "quartz", "river", "saddle", "timber",
            "umbrella", "velvet", "window", "yellow",
        )

        val SERVERS = listOf(
            SampleServer(
                KnownServer(
                    "code:$RENDEZVOUS|purple-fox-42", "purple-fox-42",
                    "Code purple-fox-42 via ${RENDEZVOUS.substringAfter("://")}",
                    listOf(KnownGuild("g-night", "Friday Game Night", null), KnownGuild("g-books", "Book Club", null)),
                ),
                operator = true,
            ),
            SampleServer(
                KnownServer(
                    "remote:wss://chat.example.org", "chat.example.org", "wss://chat.example.org",
                    listOf(KnownGuild("g-makers", "Makers", null, FakeMedia.sentinel("icon:g-makers", "png"))),
                ),
                operator = false,
            ),
        )

        fun sorted(list: List<FoundIdentity>) =
            list.sortedWith(compareBy<FoundIdentity> { it.displayName.lowercase() }.thenBy { it.pubkey })

        fun hex(bytes: ByteArray) = bytes.joinToString("") { "%02x".format(it) }

        fun sha256(text: String) = hex(MessageDigest.getInstance("SHA-256").digest(text.encodeToByteArray()))

        fun failure(message: String): Result<Unit> = Result.failure(CoreError(message))
    }
}
