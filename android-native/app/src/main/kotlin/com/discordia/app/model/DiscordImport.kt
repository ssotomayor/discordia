package com.discordia.app.model

import androidx.compose.runtime.Immutable

// The FFI's Discord import records, one to one; `UInt` is `Int`.

enum class DiscordImportStep { Token, Servers, Reading, Preview, Starting, Running, Done, Failed }

@Immutable
data class DiscordServer(val id: String, val name: String)

@Immutable
data class DiscordImportChannel(val name: String, val voice: Boolean, val topic: String?, val slowmodeSecs: Int, val readOnly: Boolean)

/** [color] is `#rrggbb`; null for Discord's default grey. */
@Immutable
data class DiscordImportRole(val name: String, val color: String?)

/** [image] is a `data:` URL. */
@Immutable
data class DiscordImportEmoji(val shortcode: String, val image: String)

/** In the snapshot only while previewing; [icon] and [banner] are `data:` URLs. */
@Immutable
data class DiscordImportPlan(
    val name: String,
    val description: String?,
    val icon: String?,
    val banner: String?,
    val channels: List<DiscordImportChannel>,
    val roles: List<DiscordImportRole>,
    val emojis: List<DiscordImportEmoji>,
    /** "Not imported", in the client's English, shown untranslated as the panel shows them. */
    val skipped: List<String>,
    val writes: Int,
)

/** [stage] is the client's English, shown untranslated; [percent] is the bar's width. */
@Immutable
data class DiscordImportProgress(val stage: String, val done: Int, val total: Int, val percent: Int)

/** The panel's state. The bot token is never in it, only [tokenSet]. */
@Immutable
data class DiscordImport(
    val step: DiscordImportStep = DiscordImportStep.Token,
    val tokenSet: Boolean = false,
    val canFind: Boolean = false,
    val busy: Boolean = false,
    /** Shown above every step, translated with `I18n.message`. */
    val error: String? = null,
    val servers: List<DiscordServer> = emptyList(),
    val reading: String? = null,
    val plan: DiscordImportPlan? = null,
    val progress: DiscordImportProgress? = null,
    /** Done: the new guild, for Open guild. */
    val guildId: String? = null,
    val summary: String? = null,
    val failure: String? = null,
    /** Running: the Add guild sheet neither closes nor starts anything else. */
    val locked: Boolean = false,
)
