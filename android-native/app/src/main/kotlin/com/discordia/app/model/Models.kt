package com.discordia.app.model

import androidx.compose.runtime.Immutable

// Provisional: the UniFFI records will be adapted to these, so screens never import generated types.

/** A key in the identities folder (`identity::FoundIdentity`): enough for a row, no secret. */
@Immutable
data class FoundIdentity(val pubkey: String, val npub: String, val displayName: String)

/** The signed-in account. [pubkey] is lowercase hex (trap 12). */
@Immutable
data class Identity(
    val pubkey: String,
    val npub: String,
    val displayName: String,
    val hasPhrase: Boolean,
    /** `Avatar { account: true }`: the account's own picture before any server's. */
    val avatar: String? = null,
)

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
data class KnownGuild(val id: String, val name: String, val icon: String?, val iconImage: String? = null)

/** `state::ConnectionStatus`. */
enum class ConnectionStatus { Connecting, Reconnecting, Ready, Disconnected }

/** Nostr relays carrying DMs: `nostr_relays_up` against the configured list. */
@Immutable
data class RelayCount(val up: Int, val total: Int, val links: List<RelayLink> = emptyList())

/** The server this account is in, while a session exists (`AppState::server_session`). */
@Immutable
data class Session(val server: KnownServer, val isOperator: Boolean)

/**
 * `protocol::Guild` as the rail and channel list draw it; everything past [ownerPubkey] the core works out.
 * [accent] is ARGB; [unread] is `guild_has_unread`, [mentions] `guild_mention_count`.
 */
@Immutable
data class Guild(
    val id: String,
    val name: String,
    val icon: String?,
    val ownerPubkey: String,
    val accent: Long? = null,
    val unread: Boolean = false,
    val mentions: Int = 0,
    /** `guild_muted`: the guild as a whole, set from its menu. */
    val muted: Boolean = false,
    /** The live event's name, already `shortened`: `LiveEventBadge`. */
    val liveEvent: String? = null,
    val leveling: Leveling = Leveling(),
    val can: GuildAbilities = GuildAbilities(),
    /** `icon_image`: a picture drawn over [icon], which is then only the fallback mark. */
    val iconImage: String? = null,
    /** A `media:` sentinel drawn above the channel list. */
    val banner: String? = null,
)

/** Hides dead-end UI only: the server re-checks every one (trap 5). */
@Immutable
data class GuildAbilities(
    val manageChannels: Boolean = false,
    /** `invite::can_invite`: CreateInvite or ManageGuild. */
    val invite: Boolean = false,
    val manageGuild: Boolean = false,
    val manageRoles: Boolean = false,
    val owner: Boolean = false,
    /** An operator on a public guild: Make or Unset server default. */
    val canBeDefault: Boolean = false,
    val isDefault: Boolean = false,
    /** Owner, not the default, and not the last system guild. */
    val canDelete: Boolean = false,
)

/** `protocol::ChannelKind`. */
enum class ChannelKind {
    Text,
    Voice,
    Category,
    Divider,
    ;

    val isDivider: Boolean get() = this == Category || this == Divider

    /** Text is left out: hiding it would also have to gate its history, pins and search. */
    val canBeHidden: Boolean get() = this == Voice || isDivider
}

/** `protocol::DividerStyle`. */
enum class DividerStyle { Title, Centered }

/**
 * `protocol::ChannelAccess`: role ids and lowercase-hex keys (trap 30). [visible] shows the channel
 * and who is in it to everyone, the lists then gating only joining; [minLevel] lets in by rank too.
 */
@Immutable
data class ChannelAccess(
    val roles: List<String>,
    val users: List<String>,
    val visible: Boolean = false,
    val minLevel: Int? = null,
)

/**
 * `protocol::Channel`, ordered by [position] then [name]. [muted] is `is_muted`, which counts a
 * muted guild; [ownMute] is `channel_muted`, which the menu toggles, so the two can differ.
 */
@Immutable
data class Channel(
    val id: String,
    val guildId: String,
    val name: String,
    val kind: ChannelKind,
    val topic: String?,
    val position: Int,
    val readOnly: Boolean = false,
    val markdown: Boolean = false,
    val divider: DividerStyle = DividerStyle.Title,
    val access: ChannelAccess? = null,
    val unread: Boolean = false,
    val mentions: Int = 0,
    val muted: Boolean = false,
    val ownMute: Boolean = false,
) {
    /** `Channel::is_hidden`. */
    val isHidden: Boolean get() = access?.visible == false
}

/** `channels.rs` `send_reorder`'s payload: only the rows whose slot changes. */
@Immutable
data class ChannelPosition(val channelId: String, val position: Int)

/** `profiles::status_color`'s inputs; [wire] is what `presence_of` returns. */
enum class Presence(val wire: String) { Online("online"), Away("away"), Dnd("dnd"), Offline("offline") }

/** `protocol::Role`; [color] is ARGB. Lower [position] ranks higher (`top_role`). */
@Immutable
data class Role(val id: String, val name: String, val color: Long?, val position: Int)

/** `protocol::AgentInfo`: self-declared (trap 39), shown, never trusted. */
@Immutable
data class AgentLabel(val provider: String, val model: String)

/** What the member menu may offer; `member_menu_permissions` and `can_adjust_xp`, worked out by the core. */
@Immutable
data class MemberAbilities(
    val kick: Boolean = false,
    val ban: Boolean = false,
    val roles: Boolean = false,
    val disconnect: Boolean = false,
    val adjustXp: Boolean = false,
)

/**
 * `protocol::Member` in the selected guild. [name] is resolved (trap 8); [username] is what
 * `members_of` sorts by. [owner] is the crown, already off under `hide_guild_owner`.
 */
@Immutable
data class Member(
    val pubkey: String,
    val name: String,
    val online: Boolean,
    val mobile: Boolean,
    val bot: Boolean,
    val username: String = name,
    val presence: Presence = if (online) Presence.Online else Presence.Offline,
    val roles: List<String> = emptyList(),
    val xp: Long = 0,
    val owner: Boolean = false,
    val operator: Boolean = false,
    val agent: AgentLabel? = null,
    /** A custom status, or the activity line, which is drawn in accent. */
    val subtitle: String? = null,
    val subtitleIsActivity: Boolean = false,
    /** In a call in this guild (`voice_here`), with its mic and sound state. */
    val inCall: Boolean = false,
    val voiceMuted: Boolean = false,
    val voiceDeafened: Boolean = false,
    val isSelf: Boolean = false,
    val can: MemberAbilities = MemberAbilities(),
    val avatar: String? = null,
)

/** The selected conversation: `(dm_mode, selected_channel)` in `mobile_workspace.rs`. */
@Immutable
data class Selection(val dmMode: Boolean, val guildId: String?, val channelId: String?)
