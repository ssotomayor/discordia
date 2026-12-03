package com.discordia.app.core

import com.discordia.app.model.ActivityCapability
import com.discordia.app.model.AgentDisclosure
import com.discordia.app.model.AppConsent
import com.discordia.app.model.AppInstall
import com.discordia.app.model.AppLookup
import com.discordia.app.model.AppUpdate
import com.discordia.app.model.CapabilityGrant
import com.discordia.app.model.ConnectionStatus
import com.discordia.app.model.Integrations
import com.discordia.app.model.Intent
import com.discordia.app.model.IntentGrant
import com.discordia.app.model.Permission
import com.discordia.app.model.PermissionGrant
import com.discordia.app.model.ServerAppRow
import com.discordia.app.ui.workspace.npubOf
import com.discordia.app.ui.workspace.pubkeyFromInput
import com.discordia.app.ui.workspace.truncatePubkey
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Job
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.SharingStarted
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.combine
import kotlinx.coroutines.flow.stateIn
import kotlinx.coroutines.flow.update
import kotlinx.coroutines.launch

/**
 * [FakeCore]'s Integrations: each sample guild's installs, one with a newer version that asks for more,
 * and lookups that end Found, Refused or never found, as the relays and the host answer.
 */
internal class FakeApps(
    private val scope: CoroutineScope,
    private val workspace: FakeWorkspace,
    private val connection: StateFlow<ConnectionStatus>,
    private val loopback: () -> Boolean,
) {
    /** `AppManifest` as the fake signs it. */
    class Manifest(
        val name: String,
        val description: String,
        val icon: String,
        val version: Long,
        val permissions: List<Permission>,
        val intents: List<Intent>,
        val capabilities: List<ActivityCapability> = emptyList(),
        val maxPlayers: Int = 1,
        val bundleSha256: String? = null,
        val commands: List<String> = emptyList(),
        val agent: AgentDisclosure? = null,
        val dialsOut: Boolean = false,
    )

    private class Install(
        val botPubkey: String,
        val name: String,
        var app: Manifest?,
        var pending: Manifest?,
        var permissions: List<Permission>,
        var intents: List<Intent>,
        val blockedBy: String? = null,
    )

    private sealed interface Found {
        data object Looking : Found
        data object NotOnHost : Found
        data class Refused(val problem: String) : Found
        data class Manifested(val manifest: Manifest) : Found
    }

    private val installs = HashMap<String, MutableList<Install>>()
    private val answers = HashMap<String, Found>()
    private var looked: Pair<String, String>? = null
    private var lookupJob: Job? = null
    private val revision = MutableStateFlow(0L)

    /** Moves with every install, for whoever reads them. */
    val changes: StateFlow<Long> = revision

    private fun bump() = revision.update { it + 1 }

    fun clear() {
        installs.clear()
        answers.clear()
        looked = null
        lookupJob?.cancel()
        bump()
    }

    fun open(guildId: String) {
        installsOf(guildId)
        bump()
    }

    fun integrations(guildId: String): StateFlow<Integrations?> =
        combine(revision, workspace.guilds, connection) { _, _, _ -> integrationsOf(guildId) }
            .stateIn(scope, SharingStarted.WhileSubscribed(), integrationsOf(guildId))

    private fun integrationsOf(guildId: String): Integrations? {
        val guild = workspace.guilds.value.firstOrNull { it.id == guildId } ?: return null
        val key = looked?.takeIf { it.first == guildId }?.second
        return Integrations(
            guildId = guildId,
            canManage = guild.can.manageGuild,
            installs = installsOf(guildId).map { row(it) },
            lookup = key?.let { lookupOf(guildId, it) },
            installable = BOT_INSTALLABLE.map { grant(it) },
            intents = Intent.entries.map { grant(it) },
        )
    }

    private fun lookupOf(guildId: String, key: String): AppLookup = when (val found = answers[key] ?: Found.Looking) {
        Found.Looking -> AppLookup.Looking(key)
        Found.NotOnHost -> AppLookup.NotOnHost(key)
        is Found.Refused -> AppLookup.Refused(key, found.problem)
        is Found.Manifested -> AppLookup.Found(consent(guildId, key, found.manifest))
    }

    /** The host answers first; a relay a moment later, or never. */
    fun lookUp(guildId: String, input: String): Result<Unit> {
        val key = pubkeyFromInput(input).getOrElse { return Result.failure(CoreError(it.message.orEmpty())) }
        looked = guildId to key
        answers[key] = Found.Looking
        bump()
        lookupJob?.cancel()
        lookupJob = scope.launch {
            delay(HOST_ANSWER)
            val known = KNOWN[key] ?: installsOf(guildId).firstOrNull { it.botPubkey == key }?.let { it.pending ?: it.app }
            val digit = Character.digit(key.last(), 16)
            answers[key] = when {
                known != null -> Found.Manifested(known)
                digit < 4 -> Found.Refused("the signature does not verify")
                else -> Found.NotOnHost
            }
            bump()
            if (known != null || digit < 8) return@launch
            delay(RELAY_ANSWER)
            answers[key] = Found.Manifested(generic(key))
            bump()
        }
        return Result.success(Unit)
    }

    fun clearLookup() {
        looked = null
        lookupJob?.cancel()
        bump()
    }

    /** The looked-up manifest, as `install_app` takes it; [manifest] for an agent's consent instead. */
    fun install(guildId: String, botPubkey: String, manifest: Manifest? = null): Result<Unit> {
        val chosen = manifest ?: run {
            if (looked != (guildId to botPubkey)) return fail(NOT_LOOKED_UP)
            (answers[botPubkey] as? Found.Manifested)?.manifest ?: return fail(NOT_LOOKED_UP)
        }
        val list = installsOf(guildId)
        list.firstOrNull { it.botPubkey == botPubkey }?.blockedBy?.let { return fail(blockedMessage(it)) }
        list.removeAll { it.botPubkey == botPubkey }
        list += Install(botPubkey, chosen.name, chosen, null, chosen.permissions, chosen.intents)
        if (manifest == null) {
            looked = null
            lookupJob?.cancel()
        }
        bump()
        return Result.success(Unit)
    }

    fun installManually(guildId: String, pubkey: String, name: String, permissions: List<Permission>, intents: List<Intent>): Result<Unit> {
        if (pubkey.isBlank()) return fail("Enter the bot's public key.")
        val key = pubkeyFromInput(pubkey).getOrElse { return fail(it.message.orEmpty()) }
        val list = installsOf(guildId)
        list.removeAll { it.botPubkey == key }
        list += Install(key, name.trim().ifEmpty { "Bot" }, null, null, permissions, intents)
        bump()
        return Result.success(Unit)
    }

    fun approveUpdate(guildId: String, botPubkey: String): Result<Unit> {
        val install = installsOf(guildId).firstOrNull { it.botPubkey == botPubkey } ?: return fail(NO_INSTALL)
        val next = install.pending ?: return fail("There is no newer version to approve.")
        install.app = next
        install.pending = null
        install.permissions = next.permissions
        install.intents = next.intents
        bump()
        return Result.success(Unit)
    }

    fun uninstall(guildId: String, botPubkey: String): Result<Unit> {
        if (!installsOf(guildId).removeAll { it.botPubkey == botPubkey }) return fail(NO_INSTALL)
        bump()
        return Result.success(Unit)
    }

    fun isInstalled(guildId: String, botPubkey: String): Boolean = installsOf(guildId).any { it.botPubkey == botPubkey }

    /** Every guild's installs, for the operator's Apps tab. */
    fun everyInstall(): List<ServerAppRow> = installs.flatMap { (guildId, list) ->
        list.map { ServerAppRow(workspace.guildName(guildId).orEmpty(), it.botPubkey, it.name, agent = it.app?.agent != null) }
    }

    /** A ban takes the app out of every guild here. */
    fun removeEverywhere(botPubkey: String) {
        installs.values.forEach { list -> list.removeAll { it.botPubkey == botPubkey } }
        bump()
    }

    fun consent(guildId: String, key: String, manifest: Manifest): AppConsent {
        val installed = installsOf(guildId).firstOrNull { it.botPubkey == key }?.app
        return AppConsent(
            botPubkey = key,
            npub = npubOf(key),
            name = manifest.name,
            description = manifest.description,
            icon = manifest.icon,
            version = manifest.version,
            permissions = manifest.permissions.map { grant(it) },
            intents = manifest.intents.map { grant(it) },
            capabilities = manifest.capabilities.map { CapabilityGrant(it, CAPABILITY_TEXT.getValue(it)) },
            maxPlayers = manifest.maxPlayers,
            bundleSha256 = manifest.bundleSha256,
            commands = manifest.commands,
            asksNothing = manifest.permissions.isEmpty() && manifest.intents.isEmpty() && manifest.capabilities.isEmpty(),
            privileged = manifest.intents.any { it in PRIVILEGED },
            unreachable = manifest.dialsOut && loopback(),
            agent = manifest.agent,
            blockedBy = installsOf(guildId).firstOrNull { it.botPubkey == key }?.blockedBy,
            installedVersion = installed?.version,
            widens = installed?.let { asksMore(it, manifest) }.orEmpty(),
        )
    }

    private fun row(install: Install): AppInstall = AppInstall(
        botPubkey = install.botPubkey,
        npub = npubOf(install.botPubkey),
        name = install.name,
        icon = install.app?.icon.orEmpty(),
        version = install.app?.version,
        bundleSha256 = install.app?.bundleSha256,
        permissions = install.permissions.map { grant(it) },
        intents = install.intents.map { grant(it) },
        blockedBy = install.blockedBy,
        update = install.app?.let { pinned -> install.pending?.let { AppUpdate(it.version, asksMore(pinned, it)) } },
        mayCall = 0,
    )

    private fun installsOf(guildId: String): MutableList<Install> = installs.getOrPut(guildId) { sample(guildId) }

    private fun sample(guildId: String): MutableList<Install> {
        if (guildId != "g-night" && guildId != "g-makers") return mutableListOf()
        val dice = Install(FakeChat.BOT_KEY, "dice", DICE_V2, if (guildId == "g-night") DICE_V3 else null, DICE_V2.permissions, DICE_V2.intents)
        if (guildId != "g-night") return mutableListOf(dice)
        return mutableListOf(
            dice,
            Install(FakeWorkspace.AGENT_KEY, "scribe", SCRIBE, null, SCRIBE.permissions, SCRIBE.intents),
            Install(PING_KEY, "PingBot", null, null, listOf(Permission.SendMessages), listOf(Intent.GuildMessages, Intent.Members), blockedBy = CURATOR_KEY),
        )
    }

    private fun fail(message: String): Result<Unit> = Result.failure(CoreError(message))

    companion object {
        const val HOST_ANSWER = 700L
        const val RELAY_ANSWER = 1_400L
        const val NOT_LOOKED_UP = "Look that app up first."
        const val NO_INSTALL = "That app is not installed here."

        val BOT_INSTALLABLE = listOf(
            Permission.SendMessages,
            Permission.ReadMessageHistory,
            Permission.AddReactions,
            Permission.ManageMessages,
            Permission.ManageRoles,
            Permission.ManageXp,
        )
        val PRIVILEGED = setOf(Intent.MessageContent, Intent.Members)
        val INTENT_TEXT = mapOf(
            Intent.GuildMessages to "Message events (no content)",
            Intent.MessageContent to "Message content",
            Intent.Reactions to "Reaction events",
            Intent.Members to "Member join/leave events",
        )
        val CAPABILITY_TEXT = mapOf(
            ActivityCapability.UserRead to "See your name and public key",
            ActivityCapability.ChannelRead to "See the channel it was opened in",
            ActivityCapability.MessageSend to "Post messages as you in that channel",
            ActivityCapability.Instance to "Play with others who join it",
        )

        val PING_KEY = "7a1c" + "3e".repeat(30)
        val CURATOR_KEY = "c0de" + "5a".repeat(30)
        val QUIZ_KEY = "9f2b" + "4d".repeat(30)

        val DICE_V2 = Manifest(
            "dice", "Rolls dice and splits people into teams.", "🎲", 2,
            listOf(Permission.SendMessages), listOf(Intent.GuildMessages),
            commands = listOf("Roll", "Teams"),
        )
        val DICE_V3 = Manifest(
            "dice", "Rolls dice, splits people into teams, and keeps score.", "🎲", 3,
            listOf(Permission.SendMessages, Permission.AddReactions), listOf(Intent.GuildMessages, Intent.Reactions),
            capabilities = listOf(ActivityCapability.UserRead), maxPlayers = 4, bundleSha256 = "3f9a" + "0c".repeat(30),
            commands = listOf("Roll", "Teams", "Score"),
        )
        val SCRIBE = Manifest(
            "scribe", "Summarises a channel when asked.", "📝", 1,
            listOf(Permission.SendMessages, Permission.ReadMessageHistory), listOf(Intent.GuildMessages, Intent.MessageContent),
            commands = listOf("Ask"), agent = AgentDisclosure("Ollama", "llama3.1"), dialsOut = true,
        )
        val KNOWN = mapOf(
            QUIZ_KEY to Manifest(
                "Quizzy", "Trivia nights with a scoreboard.", "❓", 5,
                listOf(Permission.SendMessages, Permission.AddReactions), listOf(Intent.GuildMessages, Intent.Members),
                capabilities = listOf(ActivityCapability.UserRead, ActivityCapability.Instance), maxPlayers = 8,
                bundleSha256 = "b7e1" + "92".repeat(30), commands = listOf("Start quiz", "Scores"), dialsOut = true,
            ),
        )

        /** Whatever a relay answers for a key nobody listed. */
        fun generic(key: String) = Manifest("Notes ${key.take(4)}", "", "🗒️", 1, emptyList(), emptyList())

        fun grant(permission: Permission): PermissionGrant {
            val (label, description) = FakeGuildAdmin.PERMISSION_TEXT.getValue(permission)
            return PermissionGrant(permission, label, description)
        }

        fun grant(intent: Intent): IntentGrant = IntentGrant(intent, INTENT_TEXT.getValue(intent), intent in PRIVILEGED)

        /** `asks_more`: what [newer] adds over [pinned], in words. */
        fun asksMore(pinned: Manifest, newer: Manifest): List<String> = buildList {
            newer.permissions.filter { it !in pinned.permissions }.forEach { add(FakeGuildAdmin.PERMISSION_TEXT.getValue(it).first) }
            newer.intents.filter { it !in pinned.intents }.forEach { add(INTENT_TEXT.getValue(it)) }
            newer.capabilities.filter { it !in pinned.capabilities }.forEach { add(CAPABILITY_TEXT.getValue(it)) }
            if (newer.maxPlayers > pinned.maxPlayers) add("Up to ${newer.maxPlayers} players")
        }

        fun blockedMessage(curator: String): String =
            "This app is on a blocklist this guild follows (${truncatePubkey(npubOf(curator))}), so it can't be installed."
    }
}
