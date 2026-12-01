package com.discordia.app.core

import com.discordia.app.i18n.Language
import com.discordia.app.model.Channel
import com.discordia.app.model.ChannelAccess
import com.discordia.app.model.ChannelKind
import com.discordia.app.model.ChannelPosition
import com.discordia.app.model.ChatWindow
import com.discordia.app.model.ConnectionStatus
import com.discordia.app.model.DividerStyle
import com.discordia.app.model.DmRow
import com.discordia.app.model.FoundIdentity
import com.discordia.app.model.Guild
import com.discordia.app.model.Identity
import com.discordia.app.model.IdentityDraft
import com.discordia.app.model.KnownServer
import com.discordia.app.model.Member
import com.discordia.app.model.MentionCandidate
import com.discordia.app.model.MyAccount
import com.discordia.app.model.MyVoice
import com.discordia.app.model.ProfileCard
import com.discordia.app.model.RailState
import com.discordia.app.model.RelayCount
import com.discordia.app.model.Role
import com.discordia.app.model.RulesPrompt
import com.discordia.app.model.Selection
import com.discordia.app.model.Session
import com.discordia.app.model.SwitchPrompt
import com.discordia.app.model.UnicodeEmoji
import com.discordia.app.model.VoiceOccupant
import kotlinx.coroutines.flow.StateFlow

/**
 * Only what the shell's screens need: the UniFFI surface (#566) is adapted to this, not used directly.
 * A failure carries the core's English message, which the UI passes through `I18n.message`.
 */
interface Core {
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
    fun joinByCode(code: String)
    fun disconnect()

    val guilds: StateFlow<List<Guild>>
    val channels: StateFlow<List<Channel>>
    val members: StateFlow<List<Member>>
    val selection: StateFlow<Selection>

    /** Selects the guild and its default channel, returning that channel. */
    fun selectGuild(guildId: String): String?
    fun selectChannel(channelId: String)

    /** The selected conversation; null with none selected. */
    val chat: StateFlow<ChatWindow?>
    fun loadOlder(channelId: String)

    /** A failure keeps the draft, and carries the toast `submit` would show. */
    fun send(channelId: String, text: String, replyTo: String?): Result<Unit>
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

    /** The built-in emoji with their shortcode names, in the `emojis` crate's order. */
    fun unicodeEmoji(): List<UnicodeEmoji>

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

    /** The appearance setting under which a guild's accent is not applied (trap 21). */
    val keepMyAccent: StateFlow<Boolean>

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

    // DMs: the list here; the conversation itself is the DMs step's.
    val dms: StateFlow<List<DmRow>>
    val dmRequests: StateFlow<Int>
    fun openDm(channelId: String)

    /** `NostrCmd::Open` for a key already checked by `pubkeyFromInput`. */
    fun startDm(pubkey: String)

    /** `forget_dm`: this machine only; the relays keep their copy. */
    fun forgetDm(pubkey: String)

    // Voice: the state is drawn now; the calls behind these commands come with the voice step.
    val voiceOccupants: StateFlow<List<VoiceOccupant>>
    val myVoice: StateFlow<MyVoice>
    fun joinVoice(channelId: String)
    fun leaveVoice()
    fun toggleMute()
    fun toggleDeafen()
    fun toggleCamera()
    fun toggleScreenShare()
    fun toggleSoundboard()
    fun toggleWatchScreen(pubkey: String)
    fun toggleWatchCamera(pubkey: String)
    fun setUserVolume(pubkey: String, percent: Int)

    /** Null outside a session. */
    val myAccount: StateFlow<MyAccount?>

    // The member list (`members.rs`). [members] is the selected guild's, unsorted.
    /** Any guild's, for a menu opened on a guild that is not selected. */
    fun membersOf(guildId: String): List<Member>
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
}
