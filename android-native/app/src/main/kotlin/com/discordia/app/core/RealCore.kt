package com.discordia.app.core

import android.util.Log
import com.discordia.app.core.mapping.NOT_YET
import com.discordia.app.core.mapping.appSettings
import com.discordia.app.core.mapping.appearance as appearanceOf
import com.discordia.app.core.mapping.attachmentDraft
import com.discordia.app.core.mapping.audioState
import com.discordia.app.core.mapping.backupSummary
import com.discordia.app.core.mapping.blobServers as blobServersOf
import com.discordia.app.core.mapping.cameraDevice
import com.discordia.app.core.mapping.channel
import com.discordia.app.core.mapping.chatWindow
import com.discordia.app.core.mapping.connectionStatus
import com.discordia.app.core.mapping.contact
import com.discordia.app.core.mapping.cropExtension
import com.discordia.app.core.mapping.cropMime
import com.discordia.app.core.mapping.cropSource as cropSourceOf
import com.discordia.app.core.mapping.customEmoji
import com.discordia.app.core.mapping.dataUrl
import com.discordia.app.core.mapping.dataUrlOf
import com.discordia.app.core.mapping.directoryAnswer
import com.discordia.app.core.mapping.dmCall as dmCallOf
import com.discordia.app.core.mapping.dmRow
import com.discordia.app.core.mapping.ffiAccess
import com.discordia.app.core.mapping.ffiAttachmentDraft
import com.discordia.app.core.mapping.ffiChannelKind
import com.discordia.app.core.mapping.ffiCropRect
import com.discordia.app.core.mapping.ffiCropShape
import com.discordia.app.core.mapping.ffiDivider
import com.discordia.app.core.mapping.ffiMicConfig
import com.discordia.app.core.mapping.ffiMicProfile
import com.discordia.app.core.mapping.ffiMicTestMode
import com.discordia.app.core.mapping.ffiPosition
import com.discordia.app.core.mapping.ffiProfileDraft
import com.discordia.app.core.mapping.foundIdentity
import com.discordia.app.core.mapping.gif
import com.discordia.app.core.mapping.guild
import com.discordia.app.core.mapping.identity
import com.discordia.app.core.mapping.knownServer
import com.discordia.app.core.mapping.lastSession as lastSessionOf
import com.discordia.app.core.mapping.mediaStats as mediaStatsOf
import com.discordia.app.core.mapping.member
import com.discordia.app.core.mapping.mentionCandidate
import com.discordia.app.core.mapping.pictureMime
import com.discordia.app.core.mapping.micConfig as micConfigOf
import com.discordia.app.core.mapping.micTest as micTestOf
import com.discordia.app.core.mapping.myAccount as myAccountOf
import com.discordia.app.core.mapping.myVoice as myVoiceOf
import com.discordia.app.core.mapping.profileCard as profileCardOf
import com.discordia.app.core.mapping.profileEditing as profileEditingOf
import com.discordia.app.core.mapping.pushPreferences as pushPreferencesOf
import com.discordia.app.core.mapping.rail as railOf
import com.discordia.app.core.mapping.relayCount
import com.discordia.app.core.mapping.releaseNumber
import com.discordia.app.core.mapping.role
import com.discordia.app.core.mapping.rulesPrompt as rulesPromptOf
import com.discordia.app.core.mapping.selection as selectionOf
import com.discordia.app.core.mapping.session as sessionOf
import com.discordia.app.core.mapping.soundboardSound
import com.discordia.app.core.mapping.stickerShelf
import com.discordia.app.core.mapping.switchPrompt as switchPromptOf
import com.discordia.app.core.mapping.topology as topologyOf
import com.discordia.app.core.mapping.unicodeEmoji as unicodeEmojiOf
import com.discordia.app.core.mapping.updateState
import com.discordia.app.core.mapping.videoState
import com.discordia.app.core.mapping.voiceOccupant
import com.discordia.app.i18n.Language
import com.discordia.app.model.AppSettings
import com.discordia.app.model.Appearance
import com.discordia.app.model.AttachmentDraft
import com.discordia.app.model.AudioState
import com.discordia.app.model.BackupSummary
import com.discordia.app.model.BlobServers
import com.discordia.app.model.CameraDevice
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
import com.discordia.app.model.CropSource
import com.discordia.app.model.CroppedImage
import com.discordia.app.model.CustomEmoji
import com.discordia.app.model.DirectoryAnswer
import com.discordia.app.model.DividerStyle
import com.discordia.app.model.DmCall
import com.discordia.app.model.DmRow
import com.discordia.app.model.FoundIdentity
import com.discordia.app.model.Gif
import com.discordia.app.model.Guild
import com.discordia.app.model.Identity
import com.discordia.app.model.IdentityDraft
import com.discordia.app.model.KnownServer
import com.discordia.app.model.LastSession
import com.discordia.app.model.MediaStats
import com.discordia.app.model.Member
import com.discordia.app.model.MentionCandidate
import com.discordia.app.model.MicConfig
import com.discordia.app.model.MicProfile
import com.discordia.app.model.MicTest
import com.discordia.app.model.MicTestMode
import com.discordia.app.model.MyAccount
import com.discordia.app.model.MyVoice
import com.discordia.app.model.ProfileCard
import com.discordia.app.model.ProfileDraft
import com.discordia.app.model.ProfileEditing
import com.discordia.app.model.PushPreferences
import com.discordia.app.model.RailState
import com.discordia.app.model.RelayCount
import com.discordia.app.model.Role
import com.discordia.app.model.RulesPrompt
import com.discordia.app.model.Selection
import com.discordia.app.model.Session
import com.discordia.app.model.SoundboardSound
import com.discordia.app.model.StickerShelf
import com.discordia.app.model.SwitchPrompt
import com.discordia.app.model.Topology
import com.discordia.app.model.UnicodeEmoji
import com.discordia.app.model.UpdateState
import com.discordia.app.model.VideoState
import com.discordia.app.model.VoiceInviteTarget
import com.discordia.app.model.VoiceOccupant
import java.io.File
import java.util.UUID
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Deferred
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.async
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.flow.distinctUntilChanged
import kotlinx.coroutines.flow.filter
import kotlinx.coroutines.flow.map
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import com.discordia.app.ffi.Core as Ffi
import com.discordia.app.ffi.CoreException
import com.discordia.app.ffi.IdentityDraft as FfiIdentityDraft
import com.discordia.app.ffi.Listener
import com.discordia.app.ffi.Platform as FfiPlatform
import kotlinx.coroutines.channels.Channel as Mailbox

/**
 * The [Core] the app runs: the UniFFI core (#566), re-pulled whenever it says something changed.
 * One per process (trap 44), created off the main thread because loading the library takes a while.
 *
 * A slice is pulled only while something collects it, and once more when a collector arrives, so a
 * screen not on show costs the core nothing. Equal values do not re-emit, so unchanged slices do not
 * recompose. Members tagged `gap(#566)` have no export yet and answer as plainly as they can.
 * [platform] is asked only for what the core leaves to the front end: Drive's token and the installer.
 */
class RealCore(private val scope: CoroutineScope, ffiPlatform: FfiPlatform, private val platform: Platform) : Core {
    private val pulls = Mailbox<Unit>(Mailbox.CONFLATED)
    private val listener = object : Listener {
        override fun changed() {
            pulls.trySend(Unit)
        }
    }
    private val ffi: Deferred<Ffi> = scope.async(Dispatchers.IO) { Ffi(ffiPlatform, listener) }
    @Volatile private var ready: Ffi? = null

    /** One read of the core; [always] for what decides which screen shows. */
    private inner class Slice<T>(initial: T, val always: Boolean = false, val read: suspend (Ffi, Selection) -> T) {
        val flow = MutableStateFlow(initial)
        val watched: Boolean get() = always || flow.subscriptionCount.value > 0

        suspend fun pull(core: Ffi, picked: Selection) {
            try {
                flow.value = read(core, picked)
            } catch (error: CancellationException) {
                throw error
            } catch (error: Exception) {
                Log.w(TAG, "Pull failed: ${described(error)}")
            }
        }
    }

    private val slices = ArrayList<Slice<*>>()

    private fun <T> slice(initial: T, always: Boolean = false, read: suspend (Ffi, Selection) -> T): StateFlow<T> =
        Slice(initial, always, read).also { slices.add(it) }.flow.asStateFlow()

    private val selectionSlice = Slice(NO_SELECTION, always = true) { core, _ -> selectionOf(core.selection()) }
    private val sessionSlice = Slice<Session?>(null, always = true) { core, _ -> core.session()?.let(::sessionOf) }

    /** A command's own failure, shown until the core's toast or a dismissal replaces it. */
    @Volatile private var commandError: String? = null

    @Volatile private var mentions: Pair<String, List<MentionCandidate>>? = null
    @Volatile private var emoji: List<UnicodeEmoji> = emptyList()

    /** The appearance picture as a file the sheet can draw; read again only after it was set or removed. */
    @Volatile private var background: String? = null
    @Volatile private var backgroundStale = true

    override val selection: StateFlow<Selection> = selectionSlice.flow.asStateFlow()
    override val session: StateFlow<Session?> = sessionSlice.flow.asStateFlow()

    override val language: StateFlow<Language> = slice(Language.System, always = true) { core, _ -> Language.fromValue(core.language()) }
    override val identities: StateFlow<List<FoundIdentity>> = slice(emptyList()) { core, _ -> core.foundIdentities().map(::foundIdentity) }
    override val activeIdentity: StateFlow<Identity?> = slice(null, always = true) { core, _ -> core.activeIdentity()?.let(::identity) }
    override val relays: StateFlow<RelayCount> = slice(RelayCount(0, 0)) { core, _ -> relayCount(core.relays()) }
    override val knownServers: StateFlow<List<KnownServer>> = slice(emptyList()) { core, _ -> core.knownServers().map(::knownServer) }
    override val connection: StateFlow<ConnectionStatus> =
        slice(ConnectionStatus.Disconnected, always = true) { core, _ -> connectionStatus(core.connection()) }
    private val toastSlice = Slice<String?>(null, always = true) { core, _ -> core.error() ?: commandError }.also { slices.add(it) }
    override val errorToast: StateFlow<String?> = toastSlice.flow.asStateFlow()
    override val rendezvousServers: StateFlow<List<String>> = slice(emptyList()) { core, _ -> core.rendezvousServers().map { it.url } }
    override val lastSession: StateFlow<LastSession?> = slice(null) { core, _ -> core.lastSession()?.let(::lastSessionOf) }
    override val connectError: StateFlow<String?> = slice(null) { core, _ -> core.connectError() }
    override val blobServers: StateFlow<BlobServers> = slice(BlobServers()) { core, _ -> blobServersOf(core.blobServers()) }

    override val guilds: StateFlow<List<Guild>> = slice(emptyList()) { core, _ -> core.guilds().map(::guild) }
    override val channels: StateFlow<List<Channel>> = slice(emptyList()) { core, picked ->
        picked.guildId?.takeUnless { picked.dmMode }?.let { id -> core.channels(id).map(::channel) }.orEmpty()
    }
    override val members: StateFlow<List<Member>> = slice(emptyList()) { core, picked ->
        picked.guildId?.takeUnless { picked.dmMode }?.let { id -> core.members(id).map(::member) }.orEmpty()
    }
    override val roles: StateFlow<List<Role>> = slice(emptyList()) { core, picked ->
        picked.guildId?.takeUnless { picked.dmMode }?.let { id -> core.roles(id).map(::role) }.orEmpty()
    }
    override val chat: StateFlow<ChatWindow?> = slice(null) { core, picked ->
        val open = picked.channelId
        if (open == null) {
            mentions = null
            null
        } else {
            mentions = open to core.mentionCandidates(open).map(::mentionCandidate)
            chatWindow(core.chatWindow(open))
        }
    }
    override val recentEmoji: StateFlow<List<String>> = slice(emptyList()) { core, _ -> core.recentEmoji() }
    override val stickers: StateFlow<StickerShelf> = slice(StickerShelf()) { core, _ -> stickerShelf(core.stickers()) }
    override val rail: StateFlow<RailState> = slice(RailState()) { core, _ -> railOf(core.rail()) }
    override val switchPrompt: StateFlow<SwitchPrompt?> = slice(null) { core, _ -> core.switchPrompt()?.let(::switchPromptOf) }
    override val rulesPrompt: StateFlow<RulesPrompt?> = slice(null) { core, _ -> core.rulesPrompt()?.let(::rulesPromptOf) }
    override val dms: StateFlow<List<DmRow>> = slice(emptyList()) { core, _ -> core.dms().map(::dmRow) }
    override val dmRequests: StateFlow<Int> = slice(0) { core, _ -> core.dmRequestCount().toInt() }
    override val dmRequestList: StateFlow<List<DmRow>> = slice(emptyList()) { core, _ -> core.dmRequests().map(::dmRow) }
    override val contacts: StateFlow<List<Contact>> = slice(emptyList()) { core, _ -> core.contacts().map(::contact) }
    override val dmNotificationOpen: StateFlow<String?> = slice(null) { core, _ -> core.dmNotificationOpen() }
    override val dmCall: StateFlow<DmCall?> = slice(null) { core, _ -> core.dmCall()?.let(::dmCallOf) }
    override val micVolume: StateFlow<Int> = slice(100) { core, _ -> core.micVolume().toInt() }
    override val voiceOccupants: StateFlow<List<VoiceOccupant>> =
        slice(emptyList()) { core, _ -> core.allVoiceOccupants().map(::voiceOccupant) }
    override val myVoice: StateFlow<MyVoice> = slice(MyVoice()) { core, _ -> myVoiceOf(core.voice(), core.video()) }
    override val video: StateFlow<VideoState> = slice(VideoState()) { core, _ -> videoState(core.video()) }
    override val soundboard: StateFlow<List<SoundboardSound>> = slice(emptyList()) { core, _ -> core.soundboard().map(::soundboardSound) }
    override val myAccount: StateFlow<MyAccount?> = slice(null) { core, _ -> core.myAccount()?.let(::myAccountOf) }
    override val profileCard: StateFlow<ProfileCard?> = slice(null) { core, _ -> core.profileCard()?.let(::profileCardOf) }
    override val dmProfile: StateFlow<ProfileCard?> = slice(null) { core, _ -> core.dmProfile()?.let(::profileCardOf) }

    // Settings. The voice panel reads the share preset off [settings] when it starts one, so it is always pulled.
    override val settings: StateFlow<AppSettings> = slice(AppSettings(), always = true) { core, _ ->
        appSettings(core.generalSettings(), core.audioSettings(), core.video(), core.screenAdaptiveQuality())
    }
    override val audio: StateFlow<AudioState> = slice(AudioState()) { core, _ -> audioState(core.audioSettings()) }
    override val micConfig: StateFlow<MicConfig> = slice(MicConfig()) { core, _ -> micConfigOf(core.audioSettings().mic) }
    override val micTest: StateFlow<MicTest> = slice(MicTest()) { core, _ -> micTestOf(core.micTest()) }
    override val cameras: StateFlow<List<CameraDevice>> = slice(emptyList()) { core, _ -> core.cameraDevices().map(::cameraDevice) }
    override val mediaStats: StateFlow<MediaStats> = slice(MediaStats()) { core, _ -> mediaStatsOf(core.mediaStats()) }
    override val appearance: StateFlow<Appearance> = slice(Appearance(), always = true) { core, _ ->
        val read = core.appearance()
        appearanceOf(read, if (read.hasBackground) backgroundFile(core) else null)
    }
    override val savedEmoji: StateFlow<List<CustomEmoji>> = slice(emptyList()) { core, _ -> core.savedEmoji().map(::customEmoji) }
    override val topology: StateFlow<Topology?> = slice(null) { core, _ -> core.yourConnection()?.let(::topologyOf) }
    override val updates: StateFlow<UpdateState> = slice(UpdateState()) { core, _ -> updateState(core.updates()) }

    // No export yet (gap(#566)): the camera setup's preview frames and voice invites.
    private val previewFlow = MutableStateFlow<CameraPreview?>(null)
    override val cameraPreview: StateFlow<CameraPreview?> = previewFlow.asStateFlow()
    override val voiceInvite: StateFlow<VoiceInviteTarget?> = MutableStateFlow<VoiceInviteTarget?>(null).asStateFlow()

    // The Dioxus APK answers true on Android too; a phone without Play services fails at the token.
    override val googleDriveAvailable: Boolean = true

    init {
        scope.launch(Dispatchers.Default) {
            val core = try {
                ffi.await().also { ready = it }
            } catch (error: Throwable) {
                Log.e(TAG, "The core did not start", error)
                commandError = described(error)
                toastSlice.flow.value = commandError
                return@launch
            }
            runCatching { emoji = core.unicodeEmoji().map(::unicodeEmojiOf) }
            launch {
                try {
                    core.checkForUpdate()
                } catch (error: CancellationException) {
                    throw error
                } catch (error: Exception) {
                    Log.w(TAG, "Update check failed: ${described(error)}")
                }
            }
            for (slice in slices) {
                launch {
                    slice.flow.subscriptionCount.map { it > 0 }.distinctUntilChanged().filter { it }.collect { pulls.trySend(Unit) }
                }
            }
            pulls.trySend(Unit)
            while (true) {
                pulls.receive()
                pull(core)
            }
        }
    }

    private suspend fun pull(core: Ffi) {
        selectionSlice.pull(core, NO_SELECTION)
        sessionSlice.pull(core, NO_SELECTION)
        val picked = selectionSlice.flow.value
        for (slice in slices) {
            if (slice.watched) slice.pull(core, picked)
        }
    }

    /** Runs [work] on the started core; a failure carries the core's English message. */
    private suspend fun <T> call(work: suspend (Ffi) -> T): Result<T> = try {
        Result.success(work(ffi.await())).also { pulls.trySend(Unit) }
    } catch (error: CancellationException) {
        throw error
    } catch (error: Throwable) {
        Log.w(TAG, "Core call failed: ${described(error)}")
        Result.failure(CoreError(described(error)))
    }

    /** A command the UI does not wait for: a failure is shown as the toast. */
    private fun command(work: suspend (Ffi) -> Unit) {
        scope.launch {
            call(work).onFailure { fail(it.message ?: NOT_YET) }
        }
    }

    private fun fail(message: String) {
        commandError = message
        pulls.trySend(Unit)
    }

    /** A command with no export yet: the toast says so. */
    private fun unavailable() = fail(NOT_YET)

    /** A synchronous export, for the few members the UI calls outside a coroutine. */
    private fun <T> now(work: (Ffi) -> T): Result<T> {
        val core = ready ?: return Result.failure(CoreError(STARTING))
        return try {
            Result.success(work(core))
        } catch (error: Exception) {
            Result.failure(CoreError(described(error)))
        }
    }

    override fun setLanguage(language: Language) = command { it.setLanguage(language.value) }

    override suspend fun draftIdentity(): Result<IdentityDraft> =
        call { it.draftIdentity() }.map { IdentityDraft(it.pubkey, it.phrase, it.suggestedName) }

    override suspend fun confirmIdentity(draft: IdentityDraft, displayName: String): Result<Unit> = call {
        it.confirmIdentity(FfiIdentityDraft(draft.pubkey, draft.phrase, draft.suggestedName), displayName)
    }

    override suspend fun restoreFromPhrase(phrase: String, displayName: String): Result<Unit> =
        call { it.restoreFromPhrase(phrase, displayName) }

    override suspend fun importPrivateKey(key: String, displayName: String): Result<Unit> =
        call { it.importPrivateKey(key, displayName) }

    override suspend fun signIn(pubkey: String): Result<Unit> = call { it.signIn(pubkey) }
    override suspend fun forget(pubkey: String): Result<Unit> = call { it.forget(pubkey) }

    override fun connect(serverKey: String) = command { it.connect(serverKey) }
    override suspend fun joinByCode(code: String, rendezvous: String?): Result<Unit> = call { it.joinByCode(code, rendezvous) }
    override suspend fun connectAddress(address: String): Result<Unit> = call { it.connectAddress(address) }
    override fun disconnect() = command { it.disconnect() }

    override fun reconnect() = command { it.reconnect() }
    override fun addRendezvous(url: String) = command { it.addRendezvous(url) }
    override fun removeRendezvous(url: String) = command { it.removeRendezvous(url) }

    // A failure of the whole call is each rendezvous's, as one that could not be asked.
    override suspend fun discoverServers(): List<DirectoryAnswer> = call { it.discoverServers().map(::directoryAnswer) }
        .getOrElse { error -> rendezvousServers.value.map { DirectoryAnswer(it, null, error.message) } }

    override fun rename(displayName: String) = command { it.rename(displayName) }
    override fun signOut() = command { it.signOut() }

    // Refused inside a session (trap 23), where the account card does not offer it.
    override suspend fun recoveryPhrase(): String? = call { it.recoveryPhrase() }.getOrNull()
    override suspend fun identityFilePath(): String? = call { it.identityFilePath() }.getOrNull()
    override fun setEmojiServer(url: String?) = command { it.setEmojiServer(url) }
    override suspend fun addEmojiServer(address: String): Result<Unit> = call { it.addEmojiServer(address) }
    override fun removeBlobServer(url: String) = command { it.removeBlobServer(url) }
    override fun setDmFileServer(url: String?) = command { it.setDmFileServer(url) }
    override suspend fun addDmFileServer(address: String): Result<Unit> = call { it.addDmFileServer(address) }

    override suspend fun backUpToGoogle(password: String?): Result<Unit> =
        driveToken().mapCatching { token -> call { it.backUpToGoogle(token, password) }.getOrThrow() }

    override suspend fun googleBackups(): Result<List<BackupSummary>> =
        driveToken().mapCatching { token -> call { it.googleBackups(token).map(::backupSummary) }.getOrThrow() }

    override suspend fun restoreFromGoogle(pubkey: String, password: String?): Result<Unit> =
        driveToken().mapCatching { token -> call { it.restoreFromGoogle(token, pubkey, password) }.getOrThrow() }

    /** Drive's token is the platform's to get (`Platform.driveAccessToken`); its refusal is its English. */
    private suspend fun driveToken(): Result<String> = try {
        Result.success(platform.driveAccessToken())
    } catch (error: CancellationException) {
        throw error
    } catch (error: Exception) {
        Result.failure(CoreError(error.message ?: STOPPED))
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
    override fun toggleBookmark(channelId: String, messageId: String) = command { it.toggleBookmark(messageId) }
    override fun retry(messageId: String) = command { it.retry(messageId) }
    override fun setTyping(channelId: String) = command { it.setTyping(channelId) }
    override fun markRead(channelId: String) = command { it.markRead(channelId) }
    override fun noteEmojiUsed(emoji: String) = command { it.noteEmojiUsed(emoji) }

    override fun mentionCandidates(channelId: String): List<MentionCandidate> =
        mentions?.takeIf { it.first == channelId }?.second.orEmpty()

    override fun unicodeEmoji(): List<UnicodeEmoji> = emoji

    override suspend fun saveEmoji(shortcode: String, media: String, guildId: String): Result<Unit> =
        call { it.saveEmoji(shortcode, media, guildId) }

    override fun removeSavedEmoji(media: String) = command { it.removeSavedEmoji(media) }

    override suspend fun media(sentinel: String): ByteArray? = call { it.media(sentinel) }.getOrNull()
    override suspend fun originalMedia(sentinel: String): ByteArray? = call { it.originalMedia(sentinel) }.getOrNull()
    override suspend fun cachedMedia(sentinel: String): ByteArray? = call { it.cachedMedia(sentinel) }.getOrNull()

    override suspend fun searchGifs(query: String): Result<List<Gif>> = call { it.searchGifs(query).map(::gif) }
    override suspend fun sendGif(channelId: String, gifId: String, replyTo: String?): Result<Unit> =
        call { it.sendGif(channelId, gifId, replyTo) }

    override fun refreshStickers() = command { it.refreshStickers() }
    override fun sendSticker(channelId: String, stickerId: String) = command { it.sendSticker(channelId, stickerId) }
    override fun deleteSticker(guildId: String, stickerId: String) = command { it.deleteSticker(guildId, stickerId) }
    override suspend fun createSticker(guildId: String, name: String, path: String): Result<Unit> =
        call { it.createSticker(guildId, name, path) }

    override suspend fun prepareAttachment(channelId: String, path: String, name: String?, image: Boolean): Result<AttachmentDraft> =
        call { attachmentDraft(it.prepareAttachment(channelId, path, name, image)) }

    override suspend fun sendAttachment(
        channelId: String,
        text: String,
        replyTo: String?,
        attachment: AttachmentDraft,
        viewOnce: Boolean,
    ): Result<Unit> = call { it.sendAttachment(channelId, text, replyTo, ffiAttachmentDraft(attachment), viewOnce) }

    override fun selectDms() = command { it.selectDms() }
    override fun requestSwitch(serverKey: String, guildId: String?) = command { it.requestSwitch(serverKey, guildId) }
    override fun confirmSwitch() = command { it.confirmSwitch() }
    override fun cancelSwitch() = command { it.cancelSwitch() }
    override fun setGuildMuted(guildId: String, muted: Boolean) = command { it.setGuildMuted(guildId, muted) }
    override fun setDefaultGuild(guildId: String?) = command { it.setDefaultGuild(guildId) }
    override fun transferOwnership(guildId: String, newOwnerPubkey: String) = command { it.transferOwnership(guildId, newOwnerPubkey) }
    override fun deleteGuild(guildId: String) = command { it.deleteGuild(guildId) }
    override fun leaveGuild(guildId: String) = command { it.leaveGuild(guildId) }
    override fun acceptRules() = command { it.acceptRules() }
    override fun declineRules() = command { it.declineRules() }

    override fun createChannel(guildId: String, name: String, kind: ChannelKind, divider: DividerStyle) =
        command { it.createChannel(guildId, name, ffiChannelKind(kind), ffiDivider(divider)) }

    override fun updateChannel(channelId: String, name: String, topic: String?, divider: DividerStyle?) =
        command { it.updateChannel(channelId, name, topic, divider?.let(::ffiDivider)) }

    override fun setChannelReadOnly(channelId: String, readOnly: Boolean) = command { it.setChannelReadOnly(channelId, readOnly) }
    override fun setChannelMarkdown(channelId: String, markdown: Boolean) = command { it.setChannelMarkdown(channelId, markdown) }
    override fun deleteChannel(channelId: String) = command { it.deleteChannel(channelId) }
    override fun reorderChannels(guildId: String, positions: List<ChannelPosition>) =
        command { it.reorderChannels(guildId, positions.map(::ffiPosition)) }

    override fun setChannelAccess(channelId: String, access: ChannelAccess?) =
        command { it.setChannelAccess(channelId, access?.let(::ffiAccess)) }

    override fun setChannelMuted(channelId: String, muted: Boolean) = command { it.setChannelMuted(channelId, muted) }

    override fun openDm(channelId: String) = command { it.openDm(channelId) }
    override fun startDm(pubkey: String) = command { it.startDm(pubkey) }
    override fun forgetDm(pubkey: String) = command { it.forgetDm(pubkey) }
    override fun acceptDm(pubkey: String) = command { it.acceptDmRequest(pubkey) }
    override fun ignoreDm(pubkey: String) = command { it.ignoreDmRequest(pubkey) }
    override fun blockDm(pubkey: String) = command { it.blockDm(pubkey) }
    override fun setDmMuted(channelId: String, muted: Boolean) = command { it.setDmMuted(channelId, muted) }
    override fun dmNotificationHandled() = command { it.dmNotificationHandled() }
    override fun setDmPaneOpen(open: Boolean) = command { it.setDmPaneOpen(open) }

    override fun watchDmImage(messageId: String, watching: Boolean) = command { it.watchDmImage(messageId, watching) }
    override suspend fun dmImage(messageId: String, original: Boolean): ByteArray? = call { it.dmImage(messageId, original) }.getOrNull()
    override fun retryDmImage(messageId: String) = command { it.retryDmImage(messageId) }
    override fun cancelDmImage(messageId: String) = command { it.cancelDmImage(messageId) }
    override suspend fun openViewOnce(channelId: String, messageId: String): Result<ByteArray> =
        call { it.openViewOnce(channelId, messageId) }

    override fun startCall(peer: String) = command { it.startCall(peer) }
    override fun acceptCall() = command { it.acceptCall() }
    override fun declineCall() = command { it.declineCall() }
    override fun endCall() = command { it.endCall() }
    override fun setMicVolume(percent: Int) = command { it.setMicVolume(percent.coerceIn(0, 200).toUInt()) }
    override fun setUserMuted(pubkey: String, muted: Boolean) = command { it.setUserMuted(pubkey, muted) }

    override fun joinVoice(channelId: String) = command { it.joinVoice(channelId) }
    override fun leaveVoice() = command { it.leaveVoice() }

    // Toggles read the core's own state, not a slice that may not be collected.
    override fun toggleMute() = command { it.setMuted(!it.voice().muted) }
    override fun toggleDeafen() = command { it.setDeafened(!it.voice().deafened) }
    override fun toggleCamera() = command { it.toggleCamera() }
    override fun toggleScreenShare(preset: String, withAudio: Boolean) = command { it.toggleScreenShare(preset, withAudio) }
    override fun toggleSoundboard() = command { it.toggleSoundboard() }
    override fun toggleWatchScreen(pubkey: String) = command { it.toggleWatchScreen(pubkey) }
    override fun toggleWatchCamera(pubkey: String) = command { it.toggleWatchCamera(pubkey) }
    override fun setUserVolume(pubkey: String, percent: Int) = command { it.setUserVolume(pubkey, percent.coerceAtLeast(0).toUInt()) }
    override fun setVideoVisible(visible: Boolean) = command { it.setVideoVisible(visible) }

    override fun setStreamVolume(pubkey: String, percent: Int) = unavailable() // gap(#566)
    override fun setStreamMuted(pubkey: String, muted: Boolean) = unavailable() // gap(#566)

    // The dialog draws the preview's error where the picture would be.
    override fun startCameraPreview(deviceId: String?, height: Int, fps: Int) { // gap(#566)
        previewFlow.value = CameraPreview(image = null, width = null, height = null, error = NOT_YET)
    }

    override fun stopCameraPreview() {
        previewFlow.value = null
    }

    override fun playSound(soundId: String) = command { it.playSound(soundId) }
    override fun setSoundFavorite(soundId: String, favorite: Boolean) = command { it.setSoundFavorite(soundId, favorite) }

    override fun openVoiceInvite(channelId: String) = unavailable() // gap(#566)
    override fun closeVoiceInvite() = Unit
    override fun sendVoiceInvite(channelId: String, pubkey: String): Boolean = false // gap(#566)
    override fun acceptVoiceInvite(conversationId: String, messageId: String) = unavailable() // gap(#566)

    override suspend fun membersOf(guildId: String): List<Member> = call { it.members(guildId).map(::member) }.getOrDefault(emptyList())
    override fun kick(guildId: String, pubkey: String) = command { it.kick(guildId, pubkey) }
    override fun ban(guildId: String, pubkey: String) = command { it.ban(guildId, pubkey) }
    override fun setRole(guildId: String, pubkey: String, roleId: String, assigned: Boolean) =
        command { it.setRole(guildId, pubkey, roleId, assigned) }

    override fun addXp(guildId: String, pubkey: String, delta: Long) = command { it.addXp(guildId, pubkey, delta) }
    override fun setXp(guildId: String, pubkey: String, xp: Long) = command { it.setXp(guildId, pubkey, xp.coerceAtLeast(0).toULong()) }
    override fun disconnectVoice(guildId: String, pubkey: String) = command { it.disconnectVoice(guildId, pubkey) }

    override fun openProfile(pubkey: String) = command { it.openProfile(pubkey) }
    override fun closeProfile() = command { it.closeProfile() }
    override fun setContact(pubkey: String, keep: Boolean) = command { it.setContact(pubkey, keep) }

    // Settings: General.

    override fun setShowMobilePresence(on: Boolean) = command { it.setShowMobilePresence(on) }
    override fun setPublishGlobalLevel(on: Boolean) = command { it.setPublishGlobalLevel(on) }
    override fun setDmNotificationText(on: Boolean) = command { it.setDmNotificationText(on) }
    override suspend fun pushPreferences(): PushPreferences = call { pushPreferencesOf(it.generalSettings()) }.getOrDefault(PushPreferences())
    override suspend fun setDmAlerts(on: Boolean): Result<Unit> = call { it.setNotifyDms(on) }
    override suspend fun setMentionAlerts(on: Boolean): Result<Unit> = call { it.setNotifyMentions(on) }

    // Audio.

    override fun applyMicrophone(config: MicConfig, persist: Boolean) = command { it.setMicConfig(ffiMicConfig(config), persist) }
    override fun selectMicProfile(profile: MicProfile) = command { it.selectMicProfile(ffiMicProfile(profile)) }
    override fun setInputDevice(name: String?) = command { it.selectInputDevice(name) }
    override fun setOutputDevice(name: String?) = command { it.selectOutputDevice(name) }
    override fun retryNoiseCancellation() = command { it.retryNoiseCancellation() }
    override fun setVoiceBitrate(kbps: Int) = command { it.setVoiceBitrateKbps(kbps.coerceAtLeast(0).toUInt()) }
    override fun setSfxVolume(percent: Int) = command { it.setSfxVolume(percent.coerceAtLeast(0).toUInt(), true) }
    override fun setSoundboardVolume(percent: Int) = command { it.setSoundboardVolume(percent.coerceAtLeast(0).toUInt(), true) }
    override fun previewAppSound() = command { it.previewAppSound() }
    override fun setMicTestOpen(open: Boolean) = command { it.setMicTestOpen(open) }
    override fun setMicTestMode(mode: MicTestMode, clearError: Boolean) = command { it.setMicTestMode(ffiMicTestMode(mode), clearError) }
    override fun applyMicRecommendation() = command { it.applyMicRecommendation() }

    // Video: the core asks Android again on every read, so a refresh is a pull.

    override fun refreshCameras() {
        pulls.trySend(Unit)
    }

    override fun setCamera(id: String?) = command { it.setCameraDevice(id.orEmpty()) }
    override fun setCameraQuality(height: Int, fps: Int) =
        command { it.setCameraQuality(height.coerceAtLeast(0).toUInt(), fps.coerceAtLeast(0).toUInt()) }

    override fun setScreenshareQuality(id: String) = command { it.setScreenQuality(id) }
    override fun setScreenshareAudio(on: Boolean) = command { it.setScreenShareAudio(on) }
    override fun setScreenshareAdaptiveQuality(on: Boolean) = command { it.setScreenAdaptiveQuality(on) }

    // Diagnostics.

    override fun setStatsPolling(enabled: Boolean) = command { it.setStatsPolling(enabled) }
    override fun callRecordingFolder(): String? = now { it.diagnostics().recording }.getOrNull()
    override fun startCallRecording(): Result<String> = now { it.startCallRecording() }.also { pulls.trySend(Unit) }

    override fun stopCallRecording() {
        now { it.stopCallRecording() }.onFailure { fail(it.message ?: NOT_YET) }
    }

    override fun openCallRecordingFolder(): Result<Unit> = Result.failure(CoreError(NOT_YET)) // gap(#566)

    // Appearance.

    override fun setTheme(id: String) = command { it.setTheme(id) }
    override fun setAccent(hex: String?) = command { it.setAccent(hex) }
    override fun setKeepMyAccent(on: Boolean) = command { it.setKeepMyAccent(on) }
    override fun setPattern(id: String) = command { it.setPattern(id) }

    override suspend fun setBackgroundImage(path: String): Result<Unit> = call { it.setBackgroundImage(path) }.also {
        backgroundStale = true
        pulls.trySend(Unit)
    }

    override fun removeBackgroundImage() = command {
        it.removeBackground()
        backgroundStale = true
    }

    override fun setBackgroundDim(percent: Int) = command { it.setBackgroundDim(percent.coerceAtLeast(0).toUInt()) }
    override fun setTextSize(percent: Int) = command { it.setTextSizePercent(percent.coerceAtLeast(0).toUInt()) }
    override fun setEmojiSize(percent: Int) = command { it.setEmojiSizePercent(percent.coerceAtLeast(0).toUInt()) }
    override fun setReactionSize(percent: Int) = command { it.setReactionSizePercent(percent.coerceAtLeast(0).toUInt()) }

    /** The core's picture written once to the cache, under a name that changes with its bytes. */
    private suspend fun backgroundFile(core: Ffi): String? {
        if (!backgroundStale) return background
        val bytes = core.backgroundImage()
        background = bytes?.let { picture ->
            withContext(Dispatchers.IO) {
                val dir = File(platform.cacheDir(), "background").apply { mkdirs() }
                val file = File(dir, "%08x-%d".format(picture.contentHashCode(), picture.size))
                if (!file.exists()) {
                    dir.listFiles()?.forEach { it.delete() }
                    file.writeBytes(picture)
                }
                file.absolutePath
            }
        }
        backgroundStale = false
        return background
    }

    // The profile editor. A crop is a file the editor draws; Save sends the core the picture it made.

    override suspend fun profileEditing(): ProfileEditing? = call { it.profileEditing()?.let(::profileEditingOf) }.getOrNull()

    override suspend fun saveProfile(draft: ProfileDraft): Result<Unit> {
        val sent = try {
            withContext(Dispatchers.IO) { draft.copy(avatar = sendable(draft.avatar), banner = sendable(draft.banner)) }
        } catch (error: CancellationException) {
            throw error
        } catch (error: Exception) {
            return Result.failure(CoreError(PICK_AGAIN))
        }
        return call { it.saveProfile(ffiProfileDraft(sent)) }
    }

    /** A crop this adapter wrote back into the `data:` URL `profile_picture` made; anything else as it is. */
    private fun sendable(picture: String?): String? {
        if (picture == null || !picture.startsWith(cropDir().absolutePath)) return picture
        val mime = cropMime(picture) ?: throw IllegalStateException(PICK_AGAIN)
        return dataUrlOf(mime, File(picture).readBytes())
    }

    override suspend fun cropSource(path: String, shape: CropShape): Result<CropSource> =
        call { cropSourceOf(it.cropSource(path, ffiCropShape(shape))) }

    override suspend fun cropImage(path: String, shape: CropShape, rect: CropRect): Result<CroppedImage> {
        val made = if (shape == CropShape.Sticker) {
            call { it.cropPicture(path, ffiCropShape(shape), ffiCropRect(rect)).let { bytes -> pictureMime(bytes) to bytes } }
        } else {
            call { it.profilePicture(path, ffiCropShape(shape), ffiCropRect(rect)) }
                .mapCatching { value -> dataUrl(value) ?: throw CoreError(PICK_AGAIN) }
        }
        return made.mapCatching { (mime, bytes) ->
            withContext(Dispatchers.IO) {
                val dir = File(cropDir(), UUID.randomUUID().toString()).apply { mkdirs() }
                val file = File(dir, "crop.${cropExtension(mime)}")
                file.writeBytes(bytes)
                CroppedImage(file.absolutePath, bytes.size.toLong())
            }
        }
    }

    private fun cropDir() = File(platform.cacheDir(), "crops")

    // Updates: the core downloads and verifies; installing is Android's, then the core hears how it went.

    override fun checkForUpdate() = command { it.checkForUpdate() }
    override fun downloadUpdate() = command { it.downloadUpdate() }
    override fun cancelUpdateDownload() = command { it.cancelUpdateDownload() }
    override fun dismissUpdate() = command { it.dismissUpdate() }

    override fun installUpdate() = command { core ->
        val path = core.installUpdate()
        val version = core.updates().availableVersion?.let(::releaseNumber)
        if (version == null) {
            core.updateInstallFinished(false, BAD_VERSION)
            return@command
        }
        val installed = try {
            Result.success(platform.installUpdate(path, version))
        } catch (error: CancellationException) {
            throw error
        } catch (error: Exception) {
            Result.failure(error)
        }
        core.updateInstallFinished(installed.getOrDefault(false), installed.exceptionOrNull()?.let { it.message ?: STOPPED })
    }

    override fun dismissToast() {
        commandError = null
        command { it.dismissError() }
    }

    override fun onNetworkChanged() {
        ready?.onNetworkChanged()
    }

    override fun onAppVisibility(resumed: Boolean) {
        ready?.onAppVisibility(resumed)
    }

    private companion object {
        const val TAG = "Discordia"
        const val STOPPED = "The core has stopped."
        const val STARTING = "The core is still starting."
        const val PICK_AGAIN = "That picture is gone. Pick it again."
        const val BAD_VERSION = "Invalid Android update version."
        val NO_SELECTION = Selection(dmMode = false, guildId = null, channelId = null)

        /** The core's English message; anything else is the core not running. */
        fun described(error: Throwable): String = when (error) {
            is CoreException.Failed -> error.detail
            else -> STOPPED
        }
    }
}
