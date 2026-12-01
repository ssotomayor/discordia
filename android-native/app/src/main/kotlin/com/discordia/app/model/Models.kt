package com.discordia.app.model

import androidx.compose.runtime.Immutable

// Provisional: the UniFFI records will be adapted to these, so screens never import generated types.

/** A key in the identities folder (`identity::FoundIdentity`): enough for a row, no secret. */
@Immutable
data class FoundIdentity(val pubkey: String, val npub: String, val displayName: String)

/** The signed-in account. [pubkey] is lowercase hex (trap 12). */
@Immutable
data class Identity(val pubkey: String, val npub: String, val displayName: String, val hasPhrase: Boolean)

/** A key made but not yet saved: `identity_setup.rs` keeps it until a name is confirmed. */
@Immutable
data class IdentityDraft(val pubkey: String, val phrase: String, val suggestedName: String)

/** `known_servers::KnownServer`, already labelled: [key] is `server_key`, [route] its tooltip. */
@Immutable
data class KnownServer(
    val key: String,
    val label: String,
    val route: String,
    val guilds: List<KnownGuild>,
)

@Immutable
data class KnownGuild(val id: String, val name: String, val icon: String?)

/** `state::ConnectionStatus`. */
enum class ConnectionStatus { Connecting, Reconnecting, Ready, Disconnected }

/** Nostr relays carrying DMs: `nostr_relays_up` against the configured list. */
@Immutable
data class RelayCount(val up: Int, val total: Int)

/** The server this account is in, while a session exists (`AppState::server_session`). */
@Immutable
data class Session(val server: KnownServer, val isOperator: Boolean)

/** `protocol::Guild`, the fields the rail and channel list draw. */
@Immutable
data class Guild(val id: String, val name: String, val icon: String?, val ownerPubkey: String)

/** `protocol::ChannelKind`. */
enum class ChannelKind { Text, Voice, Category, Divider }

/** `protocol::Channel`: ordered by [position], then [name]. */
@Immutable
data class Channel(
    val id: String,
    val guildId: String,
    val name: String,
    val kind: ChannelKind,
    val topic: String?,
    val position: Int,
)

/** `protocol::Member`; [name] is already resolved (trap 8). */
@Immutable
data class Member(
    val pubkey: String,
    val name: String,
    val online: Boolean,
    val mobile: Boolean,
    val bot: Boolean,
)

/** A read-only message row: markdown and everything else comes with the chat phase. */
@Immutable
data class Message(
    val id: String,
    val channelId: String,
    val authorPubkey: String,
    val authorName: String,
    val createdAtMillis: Long,
    val text: String,
)

/** The selected conversation: `(dm_mode, selected_channel)` in `mobile_workspace.rs`. */
@Immutable
data class Selection(val dmMode: Boolean, val guildId: String?, val channelId: String?)

/** The open channel's history window. */
@Immutable
data class MessageWindow(val channelId: String?, val loading: Boolean, val messages: List<Message>)
