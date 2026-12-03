package com.discordia.app.core

import com.discordia.app.model.AgentEditor
import com.discordia.app.model.AgentForm
import com.discordia.app.model.AgentPlace
import com.discordia.app.model.AgentPreset
import com.discordia.app.model.AgentsPanel
import com.discordia.app.model.AppConsent
import com.discordia.app.model.AppsPolicy
import com.discordia.app.model.BotCommands
import com.discordia.app.model.CommandDialog
import com.discordia.app.model.CommandInput
import com.discordia.app.model.CommandNoteRow
import com.discordia.app.model.CommandPerson
import com.discordia.app.model.GuildAgents
import com.discordia.app.model.Integrations
import com.discordia.app.model.Intent
import com.discordia.app.model.Permission
import com.discordia.app.model.ServerAgentEditor
import com.discordia.app.model.ServerSettingsChanges
import com.discordia.app.model.ServerSettingsForm
import com.discordia.app.model.ServerSettingsSnapshot
import kotlinx.coroutines.flow.StateFlow

/**
 * Apps, bot commands, agents and the operator's server settings. Who may do any of it is the
 * server's to decide (trap 5); a refusal is the failure, in the core's English.
 */
interface AppsCore {
    // Integrations (`integrations.rs`, `app_install.rs`): Manage Guild only.
    /** As the sheet opens: the guild's installs are asked for. */
    fun openIntegrations(guildId: String)

    /** Null once the guild is gone. */
    fun integrations(guildId: String): StateFlow<Integrations?>

    /** Asks the host and the relays for the key's manifest; a key that does not parse is the failure. */
    suspend fun lookUpApp(guildId: String, input: String): Result<Unit>

    /** The key field changed: the last lookup is forgotten. */
    fun clearAppLookup()

    /** The looked-up manifest with its own grants; its install notice waits for the host to list it (trap 42). */
    suspend fun installApp(guildId: String, botPubkey: String): Result<Unit>

    /** Without a manifest; a blank [name] is "Bot". The UI asks the privileged-intent confirmation first. */
    suspend fun installBotManually(guildId: String, pubkey: String, name: String, permissions: List<Permission>, intents: List<Intent>): Result<Unit>

    /** Changing an app's grants is only this: re-consent to the newer version that asks for more. */
    suspend fun approveAppUpdate(guildId: String, botPubkey: String): Result<Unit>
    suspend fun uninstallApp(guildId: String, botPubkey: String): Result<Unit>

    // Bot commands (`bot_commands.rs`): on the bot's profile card, and private answers under the messages.
    /** Null when the card shows none: not a bot here, or nothing I may press. */
    fun botCommands(guildId: String, botPubkey: String): StateFlow<BotCommands?>

    /** The dialog for [inputs] as they stand; null once the command is no longer offered. */
    suspend fun commandDialog(guildId: String, botPubkey: String, commandId: String, inputs: List<CommandInput>): Result<CommandDialog?>

    /** Who a Members field may name: the guild's people, never its bots, minus [picked], at most 50. */
    suspend fun commandPeople(guildId: String, query: String, picked: List<String>): List<CommandPerson>

    /** Checked as the dialog checks it ("Times must be a whole number"); closes the profile card. */
    suspend fun invokeCommand(guildId: String, channelId: String, botPubkey: String, commandId: String, inputs: List<CommandInput>): Result<Unit>

    /** Bots' private answers in [channelId], oldest first; only this session has them. */
    fun commandNotes(channelId: String): StateFlow<List<CommandNoteRow>>
    fun dismissCommandNote(invocationId: String)

    // Agents (`agents.rs`): mine run on this device while the app is open (#453); the operator's in the server (#454).
    /** As the panel opens: an operator's client asks for the server agents. */
    fun openAgents()
    val agents: StateFlow<AgentsPanel>

    /** [pubkey] null is a new agent. A stored key is never returned, only [AgentEditor.keySet]. */
    suspend fun agentEditor(pubkey: String?): Result<AgentEditor>

    /** A blank [apiKey] keeps the sealed one; answers the agent's key. */
    suspend fun saveAgent(pubkey: String?, form: AgentForm, apiKey: String): Result<String>
    suspend fun deleteAgent(pubkey: String): Result<Unit>

    /** Pause and Resume. */
    suspend fun setAgentEnabled(pubkey: String, enabled: Boolean): Result<Unit>

    /** Stop here: [place] leaves its list. */
    suspend fun stopAgentOn(pubkey: String, place: AgentPlace): Result<Unit>

    /** The provider's model list for the form as it stands; [server] for a server agent. */
    suspend fun agentModels(pubkey: String?, form: AgentForm, apiKey: String, server: Boolean): Result<List<String>>

    /** One awaited reply to [question], as if someone mentioned it. */
    suspend fun tryAgent(pubkey: String?, form: AgentForm, apiKey: String, question: String, server: Boolean): Result<String>

    /** Whom "Members are told that what it reads is sent to {0}" names, for the form as it stands. */
    fun agentDisclosed(preset: AgentPreset, baseUrl: String): String

    /** Opens its DM and closes the panel. */
    suspend fun messageAgent(pubkey: String): Result<Unit>

    // The operator's server agents; anyone else is refused.
    suspend fun serverAgentEditor(pubkey: String?): Result<ServerAgentEditor>

    /** The key goes up once and never comes back; a blank [apiKey] keeps the server's. */
    suspend fun saveServerAgent(
        pubkey: String?,
        form: AgentForm,
        guilds: List<String>,
        offered: Boolean,
        guildDailyTokens: Long,
        apiKey: String,
    ): Result<Unit>
    suspend fun deleteServerAgent(pubkey: String): Result<Unit>

    // A guild's Integrations: my agents, added through the same consent as any app.
    fun guildAgents(guildId: String): StateFlow<GuildAgents>

    /** Signs its manifest here; the same consent an app gets. */
    suspend fun agentConsent(guildId: String, pubkey: String): Result<AppConsent>

    /** Installs what [agentConsent] showed, and adds this server to where it runs. */
    suspend fun installAgent(guildId: String, pubkey: String): Result<Unit>

    // Server Settings (`server_settings.rs`): the operator of a live session only.
    /** As the dialog opens: the settings and the apps tab are asked for. */
    fun openServerSettings()

    /** Null outside an operator's live session. */
    val serverSettings: StateFlow<ServerSettingsSnapshot?>

    /** Save's state for [form] against what the server holds. */
    suspend fun serverSettingsChanges(form: ServerSettingsForm): Result<ServerSettingsChanges>

    /** A shorter history fails with "That deletes older messages. Confirm to save." until [confirmed]. */
    suspend fun saveServerSettings(form: ServerSettingsForm, confirmed: Boolean): Result<Unit>
    fun setAppsPolicy(policy: AppsPolicy)

    /** [key] is an npub or hex; one that does not parse is the failure. */
    suspend fun setAppApproved(key: String, approved: Boolean): Result<Unit>

    /** A ban removes the app from every guild here. */
    suspend fun setAppBanned(key: String, banned: Boolean): Result<Unit>
}
