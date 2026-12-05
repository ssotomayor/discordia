package com.discordia.app.core

import com.discordia.app.i18n.Language
import com.discordia.app.model.AttachmentDraft
import com.discordia.app.model.BackupSummary
import com.discordia.app.model.BlobServers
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
import com.discordia.app.model.DirectoryAnswer
import com.discordia.app.model.DividerStyle
import com.discordia.app.model.DmCall
import com.discordia.app.model.DiscordImport
import com.discordia.app.model.DmRow
import com.discordia.app.model.DraftState
import com.discordia.app.model.EventForm
import com.discordia.app.model.EventFormChoices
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
import com.discordia.app.model.KnownServer
import com.discordia.app.model.LastSession
import com.discordia.app.model.Member
import com.discordia.app.model.MemberSort
import com.discordia.app.model.MentionCandidate
import com.discordia.app.model.MessageJump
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
import com.discordia.app.model.Session
import com.discordia.app.model.SoundUpload
import com.discordia.app.model.SoundboardSound
import com.discordia.app.model.StagedSound
import com.discordia.app.model.StickerShelf
import com.discordia.app.model.StreamAudio
import com.discordia.app.model.SwitchPrompt
import com.discordia.app.model.UnicodeEmoji
import com.discordia.app.model.VideoState
import com.discordia.app.model.VoiceInviteDialog
import com.discordia.app.model.VoiceOccupant
import kotlinx.coroutines.flow.StateFlow

/**
 * Only what the shell's screens need: the UniFFI surface (#566) is adapted to this, not used directly.
 * A failure carries the core's English message, which the UI passes through `I18n.message`.
 */
interface Core : SettingsCore, AppsCore {
    val language: StateFlow<Language>
    fun setLanguage(language: Language)

    /** Keys on this device, sorted as `identity::detected` sorts them. */
    val identities: StateFlow<List<FoundIdentity>>
    val activeIdentity: StateFlow<Identity?>

    /** A fresh keypair with its phrase, saved only by [confirmIdentity]. */
    suspend fun draftIdentity(): Result<IdentityDraft>
    suspend fun confirmIdentity(draft: IdentityDraft, displayName: String): Result<Unit>
    suspend fun restoreFromPhrase(phrase: String, displayName: String): Result<Unit>
    suspend fun importPrivateKey(key: String, displayName: String): Result<Unit>
    suspend fun signIn(pubkey: String): Result<Unit>
    suspend fun forget(pubkey: String): Result<Unit>

    val relays: StateFlow<RelayCount>
    val knownServers: StateFlow<List<KnownServer>>

    /** Non-null from a connect until the session is left. */
    val session: StateFlow<Session?>
    val connection: StateFlow<ConnectionStatus>
    fun connect(serverKey: String)

    /** By code through [rendezvous]; null asks every rendezvous (`find_code`), whose miss is the failure. */
    suspend fun joinByCode(code: String, rendezvous: String?): Result<Unit>

    /** `SessionMode::Remote`: a `quic://`, `wss://` or loopback `ws://` address (trap 15). */
    suspend fun connectAddress(address: String): Result<Unit>
    fun disconnect()

    // Home (`home.rs`, `connect.rs`): no server session here (trap 7).
    val lastSession: StateFlow<LastSession?>
    fun reconnect()

    /** Why the last connect ended (`HomeView`'s `error`), in the core's English; the next connect clears it. */
    val connectError: StateFlow<String?>
    val rendezvousServers: StateFlow<List<String>>

    /** `add_rendezvous` with an address already composed by `composeRendezvous`. */
    fun addRendezvous(url: String)

    /** The last one stays: without a rendezvous there is no list and no code. */
    fun removeRendezvous(url: String)

    /** Every rendezvous's `/discover`, in list order. */
    suspend fun discoverServers(): List<DirectoryAnswer>

    // The account card (`connect.rs` `IdentityCard`).
    fun rename(displayName: String)

    /** The key stays on this machine; setup lists it again. */
    fun signOut()

    /** Null when the key was imported without one, or its sealed phrase derives another key (trap 23). */
    suspend fun recoveryPhrase(): String?
    suspend fun identityFilePath(): String?
    val blobServers: StateFlow<BlobServers>

    /** Null is "Off — inside the message". */
    fun setEmojiServer(url: String?)

    /** `blossom::normalize_server`, then selected; a failure is the form's English. */
    suspend fun addEmojiServer(address: String): Result<Unit>
    fun removeBlobServer(url: String)

    /** Null turns encrypted DM pictures off. */
    fun setDmFileServer(url: String?)

    /** `dm_image::public_url`, then selected; a failure is its English. */
    suspend fun addDmFileServer(address: String): Result<Unit>

    // Google Drive backup (`google_backup.rs`): Drive calls and the format are the core's, the token `Platform.driveAccessToken`.
    val googleDriveAvailable: Boolean

    /** [password] null is the unprotected backup. */
    suspend fun backUpToGoogle(password: String?): Result<Unit>
    suspend fun googleBackups(): Result<List<BackupSummary>>

    /** Opens one of [googleBackups] and signs in with it. */
    suspend fun restoreFromGoogle(pubkey: String, password: String?): Result<Unit>

    val guilds: StateFlow<List<Guild>>
    val channels: StateFlow<List<Channel>>
    val members: StateFlow<List<Member>>
    val selection: StateFlow<Selection>

    /** The rail's "+ server": an address, or a code a listed rendezvous knows; one nobody knows is the failure. */
    suspend fun addServer(typed: String): Result<Unit>

    /** Selects the guild and its default channel, returning that channel. */
    suspend fun selectGuild(guildId: String): String?
    fun selectChannel(channelId: String)

    /** The selected conversation; null with none selected. */
    val chat: StateFlow<ChatWindow?>
    fun loadOlder(channelId: String)

    /** A failure keeps the draft, and carries the toast `submit` would show. */
    suspend fun send(channelId: String, text: String, replyTo: String?): Result<Unit>
    fun edit(channelId: String, messageId: String, text: String)
    fun delete(channelId: String, messageId: String)

    /** Toggles my [emoji] on the message, as `ClientMessage::React` does. */
    fun react(channelId: String, messageId: String, emoji: String)
    fun pin(channelId: String, messageId: String, pinned: Boolean)
    fun toggleBookmark(channelId: String, messageId: String)

    /** `NostrCmd::Retry` for a DM the relays did not accept. */
    fun retry(messageId: String)
    fun setTyping(channelId: String)
    fun markRead(channelId: String)

    /** Puts a picked emoji first in the recent list `quick_reactions` reads. */
    fun noteEmojiUsed(emoji: String)

    /** Everyone `@` may complete to here, unranked: the guild's members, or a DM's two people. */
    fun mentionCandidates(channelId: String): List<MentionCandidate>

    /** The built-in emoji with their shortcode names, in the `emojis` crate's order, so each group is one run. */
    fun unicodeEmoji(): List<UnicodeEmoji>

    /** `ClientSettings::recent_emoji`, latest first: a glyph, or `:code:`. */
    val recentEmoji: StateFlow<List<String>>

    /** `AppState::save_emoji`: keeps [media] under my own [shortcode]; a failure carries the form's error. */
    suspend fun saveEmoji(shortcode: String, media: String, guildId: String): Result<Unit>
    fun removeSavedEmoji(media: String)

    // Pictures (trap 3). Every picture a model names is a `media:` sentinel, resolved here from
    // the cache or with `FetchEmoji`; any thread may call these, and null means it cannot be had.
    /** What a chat draws: the server's bounded preview (`preview-v2`) when it keeps one, else the blob. */
    suspend fun media(sentinel: String): ByteArray?
    /** The blob itself: the image viewer's upgrade and a file's download. */
    suspend fun originalMedia(sentinel: String): ByteArray?
    /** This device's copy only: another server's tile must not be fetched through the current one. */
    suspend fun cachedMedia(sentinel: String): ByteArray?

    /** `giphy::search`; a blank query is the trending list. Shown only when [ChatWindow.gifs]. */
    suspend fun searchGifs(query: String): Result<List<Gif>>
    /** `send_gif`: `giphy::link(id)` on its own, leaving the draft where it is. */
    suspend fun sendGif(channelId: String, gifId: String, replyTo: String?): Result<Unit>

    /** The selected guild's stickers. */
    val stickers: StateFlow<StickerShelf>
    /** `FetchGuildStickers` and `FetchGuildFilePolicy` for the selected guild. */
    fun refreshStickers()
    fun sendSticker(channelId: String, stickerId: String)
    fun deleteSticker(guildId: String, stickerId: String)
    /** `CreateGuildSticker` from a picked file the core reads; a failure is the core's English. */
    suspend fun createSticker(guildId: String, name: String, path: String): Result<Unit>

    /**
     * `chat_image::attach_file` for a picture, `chat_tools::read_file` for a file: reads [path] and
     * checks it against this conversation's limit (`upload_limit`). [name] is null for a paste.
     */
    suspend fun prepareAttachment(channelId: String, path: String, name: String?, image: Boolean): Result<AttachmentDraft>

    /**
     * Sends [text] with [attachment]. A picture's preview is made first, then the server shows its
     * row as `upload_pending`; a file returns once the server took it. A failure keeps the draft.
     */
    suspend fun sendDirectFile(channelId: String): Result<Boolean> =
        Result.failure(UnsupportedOperationException("Direct file transfer"))
    suspend fun receiveDirectFile(messageId: String, name: String): Result<Boolean> =
        Result.failure(UnsupportedOperationException("Direct file transfer"))
    suspend fun sendAttachment(
        channelId: String,
        text: String,
        replyTo: String?,
        attachment: AttachmentDraft,
        viewOnce: Boolean,
    ): Result<Unit>

    // The rail (`guilds.rs`, `server_rail.rs`). Guilds come in rail order: saved order, then owned first.
    val rail: StateFlow<RailState>

    /** The DM home: `dm_mode` on, the preferred DM selected. */
    fun selectDms()

    /** Probes [serverKey] before anything is torn down; a cost raises [switchPrompt], none goes. */
    fun requestSwitch(serverKey: String, guildId: String?)
    val switchPrompt: StateFlow<SwitchPrompt?>
    fun confirmSwitch()
    fun cancelSwitch()

    fun setGuildMuted(guildId: String, muted: Boolean)

    /** Null unsets it. */
    fun setDefaultGuild(guildId: String?)
    fun transferOwnership(guildId: String, newOwnerPubkey: String)
    fun deleteGuild(guildId: String)
    fun leaveGuild(guildId: String)

    val rulesPrompt: StateFlow<RulesPrompt?>
    fun acceptRules()

    /** Sends nothing: the server re-challenges on a refusal, so answering would loop. */
    fun declineRules()

    // The channel column (`channels.rs`).
    /** The selected guild's roles, by position. */
    val roles: StateFlow<List<Role>>
    fun createChannel(guildId: String, name: String, kind: ChannelKind, divider: DividerStyle)

    /** [divider] only for a divider; [topic] null clears it. */
    fun updateChannel(channelId: String, name: String, topic: String?, divider: DividerStyle?)
    fun setChannelReadOnly(channelId: String, readOnly: Boolean)
    fun setChannelMarkdown(channelId: String, markdown: Boolean)
    fun deleteChannel(channelId: String)
    fun reorderChannels(guildId: String, positions: List<ChannelPosition>)

    /** Null opens the channel to the whole guild. */
    fun setChannelAccess(channelId: String, access: ChannelAccess?)
    fun setChannelMuted(channelId: String, muted: Boolean)

    // DMs (`home.rs` `SocialPanel`, `dm_requests.rs`, `dm_menu.rs`); a conversation is [chat] with `isDm`.
    val dms: StateFlow<List<DmRow>>
    val dmRequests: StateFlow<Int>
    fun openDm(channelId: String)

    /** `NostrCmd::Open` for a key already checked by `pubkeyFromInput`. */
    fun startDm(pubkey: String)

    /** `forget_dm`: this machine only; the relays keep their copy. */
    fun forgetDm(pubkey: String)

    /** `dms_by_recency(Request)`: keys I share nothing with (#311). */
    val dmRequestList: StateFlow<List<DmRow>>
    val contacts: StateFlow<List<Contact>>
    fun acceptDm(pubkey: String)
    fun ignoreDm(pubkey: String)

    /** `NostrCmd::SetMute`: the public mute list, so its messages are dropped. */
    fun blockDm(pubkey: String)
    fun setDmMuted(channelId: String, muted: Boolean)

    /** A conversation a notification tap asked for (`dm_notification_open`), until [dmNotificationHandled]. */
    val dmNotificationOpen: StateFlow<String?>
    fun dmNotificationHandled()

    /** A DM conversation is on screen: only then does the core count it read (`set_dm_pane_open`). */
    fun setDmPaneOpen(open: Boolean)

    // Encrypted DM pictures (`dm_images.rs`).
    /** A row is on screen or gone: a picture loads only while someone looks, and leaves memory after. */
    fun watchDmImage(messageId: String, watching: Boolean)

    /** A ready picture's bytes, held in memory only: [original] once the viewer asks. */
    suspend fun dmImage(messageId: String, original: Boolean): ByteArray?

    /** A failed or evicted download, again; an upload goes through [retry]. */
    fun retryDmImage(messageId: String)
    fun cancelDmImage(messageId: String)

    /** `open_once`, then the message is deleted: the bytes are the only copy left. A failure is also [errorToast]. */
    suspend fun openViewOnce(channelId: String, messageId: String): Result<ByteArray>

    // DM calls (`dm_call.rs`): voice is the core's; mute and deafen are [toggleMute] and [toggleDeafen].
    val dmCall: StateFlow<DmCall?>
    fun startCall(peer: String)
    fun acceptCall()
    fun declineCall()
    fun endCall()

    /** `mic_volume`, 0 to 200. */
    val micVolume: StateFlow<Int>
    fun setMicVolume(percent: Int)

    /** `user_muted`: I stop hearing them; they are not told. */
    fun setUserMuted(pubkey: String, muted: Boolean)

    // Voice (`channels.rs` `UserPanel`, `voice_menu.rs`). Permissions are asked by the UI first (`Platform`).
    val voiceOccupants: StateFlow<List<VoiceOccupant>>
    val myVoice: StateFlow<MyVoice>
    /** `join_voice`; without the microphone the call still joins and [MyVoice.error] says why. */
    fun joinVoice(channelId: String)
    fun leaveVoice()
    fun toggleMute()
    fun toggleDeafen()

    /** Off while on or starting; on uses the saved camera and `camera_quality`. */
    fun toggleCamera()

    /** `toggle_screen_share`: starts only after `Platform.requestScreenCapture` was granted; [preset] is a `QUALITY_PRESETS` id. */
    fun toggleScreenShare(preset: String, withAudio: Boolean)
    fun toggleSoundboard()
    fun toggleWatchScreen(pubkey: String)
    fun toggleWatchCamera(pubkey: String)

    /** 0 to 200, as `voice_gain_of` reads it. */
    fun setUserVolume(pubkey: String, percent: Int)

    // Video (`camera.rs`, `screenshare.rs`): frames are drawn by `VideoSurface`, never passed here.
    val video: StateFlow<VideoState>

    /** `setMediaPanelVisibility`: the strip is on screen; hidden, watched video stops being received. */
    fun setVideoVisible(visible: Boolean)

    /** Each stream I could hear, on this device only. */
    val streamAudio: StateFlow<List<StreamAudio>>

    /** 0 to 200, mine only (`stream_volumes`). */
    fun setStreamVolume(pubkey: String, percent: Int)
    fun setStreamMuted(pubkey: String, muted: Boolean)

    /** The setup dialog's preview, null until [startCameraPreview]; none yet in the FFI. */
    val cameraPreview: StateFlow<CameraPreview?>

    /** `PreviewCommand::Configure`; [deviceId] null is the default camera. */
    fun startCameraPreview(deviceId: String?, height: Int, fps: Int)

    /** Releases the device before a start can open it (`PreviewCommand::Stop`). */
    fun stopCameraPreview()

    // The soundboard (`soundboard.rs`): the sounds of the guild my call is in.
    val soundboard: StateFlow<List<SoundboardSound>>

    /** `play_sound`: the core decodes and plays it, and a failure is [errorToast]. */
    fun playSound(soundId: String)

    /** The star: this device's favourites, listed first. */
    fun toggleSoundFavorite(soundId: String)

    // Voice invitations (`voice_invite.rs`), offered only from inside the call.
    /** As the dialog opens: a fresh 24 h code, and nobody queued yet. */
    fun openVoiceInvite(channelId: String)

    /** The people who may be invited, searched by name or key and sorted by the core. */
    fun voiceInviteDialog(channelId: String, query: String): StateFlow<VoiceInviteDialog>

    /** One DM per person per dialog; a refusal is also [VoiceInviteDialog.error]. */
    suspend fun sendVoiceInvite(channelId: String, pubkey: String): Result<Unit>

    /** A card's Join: here, after joining its guild, or on its server; a failure is the card's toast. */
    suspend fun followVoiceInvite(messageId: String): Result<Unit>

    /** Null outside a session. */
    val myAccount: StateFlow<MyAccount?>

    // The member list (`members.rs`). [members] is the selected guild's, unsorted.
    /** Any guild's, for a menu opened on a guild that is not selected. */
    suspend fun membersOf(guildId: String): List<Member>
    fun kick(guildId: String, pubkey: String)
    fun ban(guildId: String, pubkey: String)
    fun setRole(guildId: String, pubkey: String, roleId: String, assigned: Boolean)
    fun addXp(guildId: String, pubkey: String, delta: Long)
    fun setXp(guildId: String, pubkey: String, xp: Long)
    fun disconnectVoice(guildId: String, pubkey: String)

    // Profiles (`profiles.rs`).
    /** `profile_card`: the card shown over everything, opened from a member, an occupant or an author. */
    val profileCard: StateFlow<ProfileCard?>
    fun openProfile(pubkey: String)
    fun closeProfile()

    /** The Members page in DM mode: the preferred DM's peer, without guild data. */
    val dmProfile: StateFlow<ProfileCard?>
    fun setContact(pubkey: String, keep: Boolean)

    /** `error_toast`, in the core's English. */
    val errorToast: StateFlow<String?>
    fun dismissToast()

    /** Android's default network changed (`NetworkMonitor`); callable from any thread. */
    fun onNetworkChanged()

    /** The Activity resumed or paused. */
    fun onAppVisibility(resumed: Boolean)

    // Jumping to a message (`jump.rs`): select its channel first; the core pages back until the row is held.
    /** [atMillis] is a time the message is no later than: a reply's own time, a result's, a saved one's. */
    fun jumpToMessage(channelId: String, messageId: String, atMillis: Long)

    /** The channel's jump underway; null once done or given up. */
    fun messageJump(channelId: String): StateFlow<MessageJump?>

    /** The row is scrolled to and glowing: the jump is over. */
    fun jumpDone()

    // Chat tools (`chat_tools.rs`), where [ChatWindow.stickers] (`server_chat_tools`).
    /** As the header mounts its tools: asks for the guild's file limits. */
    fun openChatTools(channelId: String)

    /** One page from [offset]; the server's answer, or the failure after 30 s. */
    suspend fun searchMessages(channelId: String, query: SearchQuery, offset: Int): Result<SearchResults>
    suspend fun pinnedMessages(channelId: String, offset: Int): Result<SearchResults>

    /** Null until a session holds the guild. */
    fun fileLimits(guildId: String): StateFlow<FileLimits?>

    /** Checked against the server's ceilings; the refusal is the form's English. */
    suspend fun setFileLimits(guildId: String, filesKb: Long, avatarsKb: Long, stickersKb: Long, days: Int): Result<Unit>

    // Polls (`polls.rs`), where [ChatWindow.polls]. The core shows my vote before the server confirms it.
    /** The form's limits and durations; the same for every poll. */
    fun pollRules(): PollRules

    /** [duration] is a [PollDuration.index]; refused as `validate_poll` refuses. */
    suspend fun createPoll(
        channelId: String,
        question: String,
        answers: List<String>,
        anonymous: Boolean,
        multiple: Boolean,
        changeable: Boolean,
        duration: Int,
    ): Result<Unit>

    /** A press on an answer: the core works out my next choices. */
    fun votePoll(messageId: String, option: Int)
    fun endPoll(messageId: String)

    // Events (`events.rs`): the core asks the server once per guild and session.
    fun guildEvents(guildId: String): StateFlow<EventList>

    /** A new event's form with [eventId] null, else the event's. */
    suspend fun eventForm(guildId: String, eventId: String?): Result<EventFormChoices>

    /** Checked as `EventDraft::validated`; the refusal is its English. */
    suspend fun saveEvent(guildId: String, eventId: String?, form: EventForm): Result<Unit>
    fun deleteEvent(guildId: String, eventId: String)

    /** A picked picture within the guild's limit, as the `data:` URL [EventForm.cover] takes. */
    suspend fun eventCover(guildId: String, path: String): Result<String>

    // Saved messages (`bookmarks.rs`): sealed on this device to the account; a row toggles with [toggleBookmark].
    val bookmarks: StateFlow<SavedMessages>
    fun removeBookmark(key: String, messageId: String)
    fun reloadBookmarks()

    // A guild's invite (`invite.rs`): one standing code per guild, no expiry or use limit.
    /** As the dialog opens: asks for the standing code (`CreateInvite`, not rotating). */
    fun openGuildInvite(guildId: String)
    fun guildInvite(guildId: String): StateFlow<GuildInvite?>

    /** The old code stops working at once, not with Save. */
    fun rotateInvite(guildId: String)

    // Add guild (`guild_hub.rs`): each request waits up to 30 s for the server's word.
    /** As the sheet opens: nothing pending, no error, no catalog yet. */
    fun openGuildHub()

    /** [filter] narrows Explore's catalog by name. */
    fun guildHub(filter: String): StateFlow<GuildHub>

    /** Failures are also [GuildHub.error]; the name is checked as the form checks it. */
    suspend fun createGuild(name: String): Result<Unit>
    suspend fun joinGuild(guildId: String): Result<Unit>

    /** "Have an invite code?": a gated guild answers with [rulesPrompt]. */
    suspend fun joinByInvite(code: String): Result<Unit>

    /** Explore's first page and Refresh with [more] false, Load more with it true. */
    suspend fun browseGuilds(more: Boolean): Result<Unit>

    // Add guild → Discord (`discord_import.rs`): the shape of a server comes over through a bot's token.
    /** As the tab shows: a fresh token form, unless an import is running. */
    fun openDiscordImport()
    val discordImport: StateFlow<DiscordImport>

    /** On every edit; the token stays in the core and goes when the panel closes. */
    fun setDiscordToken(token: String)

    /** A refusal is [DiscordImport.error], with the step still the token's. */
    fun findDiscordServers()

    /** An id not in [DiscordImport.servers] is the failure. */
    suspend fun chooseDiscordServer(serverId: String): Result<Unit>
    fun discordImportBack()

    /** From the preview; nothing cancels it once running. */
    fun startDiscordImport()

    /** False while the import runs, and nothing closes. */
    suspend fun closeDiscordImport(): Boolean

    /** Selects the imported guild, no channel opened, and closes the panel. */
    fun openImportedGuild()

    // Guild settings (`guild_settings.rs`): one Save for Overview, Access, Moderation and Leveling.
    /** As the sheet opens: the invite code, the audit log, the bans, and the sounds' audio. */
    fun openGuildSettings(guildId: String)

    /** Null once the guild is gone. */
    fun guildSettings(guildId: String): StateFlow<GuildSettings?>

    /** What Save would send: whether it is offered, and the dots on the tabs. */
    suspend fun guildSettingsChanges(guildId: String, draft: GuildSettingsDraft): Result<DraftState>

    /** Only what moved; refused without a name. */
    suspend fun saveGuildSettings(guildId: String, draft: GuildSettingsDraft): Result<Unit>

    /** The Roles tab's member-list order: applies at once. */
    fun setMemberSort(guildId: String, sort: MemberSort)
    fun unban(guildId: String, pubkey: String)

    /** Create role with [roleId] null, else Save role; applies at once, refused with a blank name. */
    suspend fun saveRole(guildId: String, roleId: String?, name: String, color: String?, permissions: List<Permission>): Result<Unit>
    fun deleteRole(guildId: String, roleId: String)

    /** [roleId] to [targetId]'s slot; the whole order goes to the server. */
    fun moveRole(guildId: String, roleId: String, targetId: String)

    /** The picked file as it is, up to [SettingsLimits.emojiBytes]; `:Wave:` becomes `wave`. */
    suspend fun addEmoji(guildId: String, shortcode: String, path: String): Result<Unit>
    suspend fun renameEmoji(guildId: String, emojiId: String, shortcode: String): Result<Unit>
    fun deleteEmoji(guildId: String, emojiId: String)

    /** Decoded and checked as the uploader does; the failure is its "Skipped name: why." line. */
    suspend fun stageSound(guildId: String, path: String): Result<StagedSound>
    fun stagedSounds(guildId: String): StateFlow<List<StagedSound>>

    /** Only to this device, at the soundboard volume. */
    fun previewStagedSound(key: Long)
    fun discardSound(key: Long)

    /** A stored sound, only to this device at the soundboard volume; a decode failure is [errorToast]. */
    fun previewSound(guildId: String, soundId: String)

    /** Every name valid and room for all, or nothing; then one upload every 400 ms. */
    suspend fun addSounds(guildId: String, sounds: List<SoundUpload>): Result<Unit>
    suspend fun renameSound(guildId: String, soundId: String, name: String): Result<Unit>

    /** Null takes it off. */
    fun setSoundEmoji(guildId: String, soundId: String, emoji: String?)
    fun deleteSound(guildId: String, soundId: String)

    /** Null is "Theme default"; sent only when it changes and I may manage the guild (trap 21). */
    suspend fun setGuildAccent(guildId: String, hex: String?): Result<Unit>

    /** A cropped icon or banner as a draft holds it (`profile_picture`). */
    suspend fun profilePicture(path: String, shape: CropShape, rect: CropRect): Result<String>
}

/** A failure the core reports in English, as `Result<_, String>` does in Rust. */
class CoreError(message: String) : Exception(message)
