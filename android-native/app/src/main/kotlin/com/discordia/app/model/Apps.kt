package com.discordia.app.model

import androidx.compose.runtime.Immutable

// The FFI's Integrations records, one to one; `UInt` and `UByte` are `Int`, `ULong` is `Long`.

/** `protocol::Intent`. */
enum class Intent { GuildMessages, MessageContent, Reactions, Members }

/** `protocol::ActivityCapability`. */
enum class ActivityCapability { UserRead, ChannelRead, MessageSend, Instance }

/** [label] and [description] in the client's English, translated as the UI does. */
@Immutable
data class PermissionGrant(val permission: Permission, val label: String, val description: String)

/** [privileged]: it reads what members write or who comes and goes, drawn as a warning. */
@Immutable
data class IntentGrant(val intent: Intent, val label: String, val privileged: Boolean)

@Immutable
data class CapabilityGrant(val capability: ActivityCapability, val label: String)

/** The manifest says so, and nothing checks it (trap 39): shown, never trusted. */
@Immutable
data class AgentDisclosure(val provider: String, val model: String)

/** A newer version waiting: [asksMore] is what it adds over the approved one, in the client's English. */
@Immutable
data class AppUpdate(val version: Long, val asksMore: List<String>)

@Immutable
data class AppInstall(
    val botPubkey: String,
    val npub: String,
    val name: String,
    /** The approved manifest's emoji; empty without a manifest. */
    val icon: String,
    /** The approved (pinned) version; null for an install without a manifest. */
    val version: Long?,
    val bundleSha256: String?,
    val permissions: List<PermissionGrant>,
    val intents: List<IntentGrant>,
    /** The curator (hex) of a followed blocklist naming it. */
    val blockedBy: String?,
    val update: AppUpdate?,
    val mayCall: Int,
)

/** Exactly what Approve and install grants. */
@Immutable
data class AppConsent(
    val botPubkey: String,
    val npub: String,
    val name: String,
    val description: String,
    val icon: String,
    val version: Long,
    val permissions: List<PermissionGrant>,
    val intents: List<IntentGrant>,
    val capabilities: List<CapabilityGrant>,
    /** "Activity for up to N players" when over 1. */
    val maxPlayers: Int,
    /** The pinned bundle's sha256: the client refuses any other bytes. */
    val bundleSha256: String?,
    /** The labels of its profile-card buttons. */
    val commands: List<String>,
    val asksNothing: Boolean,
    val privileged: Boolean,
    /** It connects by itself, but this server has no address it could dial. */
    val unreachable: Boolean,
    val agent: AgentDisclosure?,
    /** Install is refused. */
    val blockedBy: String?,
    /** Already installed here: the version approved before. */
    val installedVersion: Long?,
    /** What this version asks beyond the installed one; empty when it widens nothing. */
    val widens: List<String>,
)

/** The key last looked up in this guild, and what came back. */
@Immutable
sealed interface AppLookup {
    data class Looking(val key: String) : AppLookup

    /** The host has never seen its manifest; relays may still answer. */
    data class NotOnHost(val key: String) : AppLookup

    data class Refused(val key: String, val problem: String) : AppLookup

    data class Found(val consent: AppConsent) : AppLookup
}

/** Read after `openIntegrations`; [installable] and [intents] are the manual install's boxes. */
@Immutable
data class Integrations(
    val guildId: String,
    /** Manage Guild: the guild menu offers Integrations. */
    val canManage: Boolean,
    val installs: List<AppInstall>,
    val lookup: AppLookup?,
    val installable: List<PermissionGrant>,
    val intents: List<IntentGrant>,
)
