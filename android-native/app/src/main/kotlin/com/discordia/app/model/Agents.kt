package com.discordia.app.model

import androidx.compose.runtime.Immutable

// The FFI's agent records, one to one; `UInt` is `Int`, `ULong` is `Long`.

/** `agents::Preset`; phones are never offered [Acp], and the core's lists already leave it out. */
enum class AgentPreset { Anthropic, OpenAi, OpenRouter, Groq, Ollama, Custom, Acp }

enum class AgentLight { Off, Busy, On, Failed }

/** `agents::ServerRef`: where one of my agents runs. */
@Immutable
sealed interface AgentPlace {
    data class Dial(val url: String, val label: String) : AgentPlace

    data object SelfHost : AgentPlace

    data object Dms : AgentPlace
}

/** [status] is "Not running", "Connecting…", "Online", "Retrying in Ns: why", or why it stopped. */
@Immutable
data class AgentRun(val place: AgentPlace, val label: String, val light: AgentLight, val status: String)

/** [light] is the best of its runs'; [runs] are DMs first when it answers them, then each server. */
@Immutable
data class AgentRow(
    val pubkey: String,
    val name: String,
    val preset: AgentPreset,
    /** Under its name in the list. */
    val model: String,
    val light: AgentLight,
    val enabled: Boolean,
    val answerDms: Boolean,
    val runs: List<AgentRun>,
)

@Immutable
data class ServerAgentRow(val pubkey: String, val name: String, val model: String, val online: Boolean, val status: String)

/** [defaultModel] and [baseUrl] are what a switch to it puts in the form. */
@Immutable
data class PresetChoice(
    val preset: AgentPreset,
    val label: String,
    val needsKey: Boolean,
    val editableAddress: Boolean,
    val defaultModel: String,
    val baseUrl: String,
)

/** [server] and [serverPresets] only for the operator of a live server ([operator]). */
@Immutable
data class AgentsPanel(
    val mine: List<AgentRow> = emptyList(),
    val operator: Boolean = false,
    val server: List<ServerAgentRow> = emptyList(),
    val presets: List<PresetChoice> = emptyList(),
    val serverPresets: List<PresetChoice> = emptyList(),
)

/** The editor's fields; a picture is what `profilePicture` returned, or a `media:` sentinel the server holds. */
@Immutable
data class AgentForm(
    val name: String,
    val prompt: String,
    val preset: AgentPreset,
    val model: String,
    val baseUrl: String,
    val acpCommand: String,
    val perMemberPerHour: Int,
    val dailyTokens: Long,
    /** Mine only. */
    val answerDms: Boolean,
    /** Mine only: the other keys it answers, one per line. */
    val dmAllow: String,
    val avatar: String?,
    val banner: String?,
    val bio: String,
)

/** [keySet]: a key is sealed on this device; the key itself never leaves the core. */
@Immutable
data class AgentEditor(
    val pubkey: String?,
    val form: AgentForm,
    val keySet: Boolean,
    val keyPlaceholder: String,
    /** The {0} of "Members are told that what it reads is sent to {0}." */
    val disclosed: String,
    val enabled: Boolean,
    val answersDms: Boolean,
    val runs: List<AgentRun>,
)

@Immutable
data class GuildChoice(val guildId: String, val name: String)

/** [manageable] are the guilds it may be installed in: those I manage. */
@Immutable
data class ServerAgentEditor(
    val pubkey: String?,
    val form: AgentForm,
    val guilds: List<String>,
    val offered: Boolean,
    /** 0 leaves only the agent's own cap. */
    val guildDailyTokens: Long,
    val keyPlaceholder: String,
    val disclosed: String,
    val status: String?,
    val online: Boolean,
    val manageable: List<GuildChoice>,
)

@Immutable
data class GuildAgent(val pubkey: String, val name: String, val model: String, val installed: Boolean)

/** [canAddHere]: this session has an address an agent could connect to. */
@Immutable
data class GuildAgents(val mine: List<GuildAgent> = emptyList(), val canAddHere: Boolean = false)
