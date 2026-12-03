package com.discordia.app.model

import androidx.compose.runtime.Immutable

// The FFI's server settings records, one to one; `UInt` is `Int`, `ULong` is `Long`.

enum class AppsPolicy { Open, Approved, Off }

/** Numbers kept as typed, so a half-written one does not jump; the core parses them. */
@Immutable
data class ServerSettingsForm(
    val name: String,
    val description: String,
    val listedPublic: Boolean,
    /** Latitude and longitude, both or neither. */
    val lat: String,
    val lon: String,
    val mediaMb: String,
    val uploadKb: String,
    val avatarKb: String,
    val stickerKb: String,
    val fileDays: String,
    /** Blank keeps it forever. */
    val messageDays: String,
    val maxGuilds: String,
    /** Blank is no limit. */
    val maxTotalGuilds: String,
    val operatorsOnly: Boolean,
)

/** Set by the launch configuration: shown, not editable here. */
@Immutable
data class ServerSettingPins(
    val name: Boolean = false,
    val description: Boolean = false,
    val listedPublic: Boolean = false,
    val location: Boolean = false,
    val mediaMaxBytes: Boolean = false,
)

/** [shortensHistory]: the history ceiling drops to this many days, so Save asks first. */
@Immutable
data class ServerSettingsChanges(val dirty: Boolean = false, val shortensHistory: Int? = null)

/** [agent]: its manifest says it is an AI agent, drawn as "AI" (trap 39: shown, never trusted). */
@Immutable
data class ServerAppRow(val guildName: String, val botPubkey: String, val name: String, val agent: Boolean)

/** [approved] and [banned] are hex keys. */
@Immutable
data class ServerAppsTab(
    val policy: AppsPolicy,
    val approved: List<String>,
    val banned: List<String>,
    val installs: List<ServerAppRow>,
)

/** [form] and [apps] are null until the server answers. */
@Immutable
data class ServerSettingsSnapshot(
    val form: ServerSettingsForm?,
    val pinned: ServerSettingPins,
    val pinHint: String,
    /** Registers on a rendezvous: otherwise the name only labels the server list. */
    val publishes: Boolean,
    /** "{0} MB in use…": the {0}. */
    val mediaUsedMb: String,
    val mediaMinMb: Long,
    /** Null is the system guilds. */
    val defaultGuild: String?,
    val defaultChoices: List<GuildChoice>,
    /** The default's label when the picker does not list it. */
    val unlistedDefault: String?,
    /** That default is private: newcomers join no guild. */
    val privateDefault: Boolean,
    val apps: ServerAppsTab?,
)
