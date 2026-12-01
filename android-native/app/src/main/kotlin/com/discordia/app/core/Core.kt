package com.discordia.app.core

import com.discordia.app.i18n.Language
import com.discordia.app.model.Channel
import com.discordia.app.model.ConnectionStatus
import com.discordia.app.model.FoundIdentity
import com.discordia.app.model.Guild
import com.discordia.app.model.Identity
import com.discordia.app.model.IdentityDraft
import com.discordia.app.model.KnownServer
import com.discordia.app.model.Member
import com.discordia.app.model.MessageWindow
import com.discordia.app.model.RelayCount
import com.discordia.app.model.Selection
import com.discordia.app.model.Session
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
    val messages: StateFlow<MessageWindow>

    /** Selects the guild and its default channel, returning that channel. */
    fun selectGuild(guildId: String): String?
    fun selectChannel(channelId: String)
}
