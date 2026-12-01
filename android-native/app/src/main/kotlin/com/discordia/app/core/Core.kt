package com.discordia.app.core

import com.discordia.app.i18n.Language
import com.discordia.app.model.Channel
import com.discordia.app.model.ChatWindow
import com.discordia.app.model.ConnectionStatus
import com.discordia.app.model.FoundIdentity
import com.discordia.app.model.Guild
import com.discordia.app.model.Identity
import com.discordia.app.model.IdentityDraft
import com.discordia.app.model.KnownServer
import com.discordia.app.model.Member
import com.discordia.app.model.MentionCandidate
import com.discordia.app.model.RelayCount
import com.discordia.app.model.Selection
import com.discordia.app.model.Session
import com.discordia.app.model.UnicodeEmoji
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

    /** A typed server address (`remote_mode`), as the desktop's URL field dials it. */
    fun connectAddress(address: String)
    fun disconnect()

    /** What the desktop shows as a toast (`error_toast`), or a command that failed; English. */
    val error: StateFlow<String?>
    fun dismissError()

    val guilds: StateFlow<List<Guild>>
    val channels: StateFlow<List<Channel>>
    val members: StateFlow<List<Member>>
    val selection: StateFlow<Selection>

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

    /** The built-in emoji with their shortcode names, in the `emojis` crate's order. */
    fun unicodeEmoji(): List<UnicodeEmoji>

    /** Android's default network changed (`NetworkMonitor`); callable from any thread. */
    fun onNetworkChanged()

    /** The Activity resumed or paused. */
    fun onAppVisibility(resumed: Boolean)
}

/** A failure the core reports in English, as `Result<_, String>` does in Rust. */
class CoreError(message: String) : Exception(message)
