package com.gromi.app.core.mapping

import com.gromi.app.model.AgentLight
import com.gromi.app.model.AgentPlace
import com.gromi.app.model.AgentPreset
import com.gromi.app.model.AppLookup
import com.gromi.app.model.AppsPolicy
import com.gromi.app.model.DiscordImportStep
import com.gromi.app.model.Intent
import com.gromi.app.model.Permission
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test
import com.gromi.app.ffi.ActivityCapability as FfiActivityCapability
import com.gromi.app.ffi.AgentDisclosure as FfiAgentDisclosure
import com.gromi.app.ffi.AgentEditor as FfiAgentEditor
import com.gromi.app.ffi.AgentForm as FfiAgentForm
import com.gromi.app.ffi.AgentLight as FfiAgentLight
import com.gromi.app.ffi.AgentPlace as FfiAgentPlace
import com.gromi.app.ffi.AgentPreset as FfiAgentPreset
import com.gromi.app.ffi.AgentRow as FfiAgentRow
import com.gromi.app.ffi.AgentRun as FfiAgentRun
import com.gromi.app.ffi.AgentsPanel as FfiAgentsPanel
import com.gromi.app.ffi.AppConsent as FfiAppConsent
import com.gromi.app.ffi.AppInstall as FfiAppInstall
import com.gromi.app.ffi.AppLookup as FfiAppLookup
import com.gromi.app.ffi.AppUpdate as FfiAppUpdate
import com.gromi.app.ffi.AppsPolicy as FfiAppsPolicy
import com.gromi.app.ffi.CapabilityGrant as FfiCapabilityGrant
import com.gromi.app.ffi.DiscordImport as FfiDiscordImport
import com.gromi.app.ffi.DiscordImportChannel as FfiDiscordImportChannel
import com.gromi.app.ffi.DiscordImportEmoji as FfiDiscordImportEmoji
import com.gromi.app.ffi.DiscordImportPlan as FfiDiscordImportPlan
import com.gromi.app.ffi.DiscordImportProgress as FfiDiscordImportProgress
import com.gromi.app.ffi.DiscordImportRole as FfiDiscordImportRole
import com.gromi.app.ffi.DiscordImportStep as FfiDiscordImportStep
import com.gromi.app.ffi.DiscordServer as FfiDiscordServer
import com.gromi.app.ffi.GuildAgent as FfiGuildAgent
import com.gromi.app.ffi.GuildAgents as FfiGuildAgents
import com.gromi.app.ffi.GuildChoice as FfiGuildChoice
import com.gromi.app.ffi.Integrations as FfiIntegrations
import com.gromi.app.ffi.Intent as FfiIntent
import com.gromi.app.ffi.IntentGrant as FfiIntentGrant
import com.gromi.app.ffi.Permission as FfiPermission
import com.gromi.app.ffi.PermissionGrant as FfiPermissionGrant
import com.gromi.app.ffi.PresetChoice as FfiPresetChoice
import com.gromi.app.ffi.ServerAgentEditor as FfiServerAgentEditor
import com.gromi.app.ffi.ServerAgentRow as FfiServerAgentRow
import com.gromi.app.ffi.ServerAppRow as FfiServerAppRow
import com.gromi.app.ffi.ServerAppsTab as FfiServerAppsTab
import com.gromi.app.ffi.ServerSettingPins as FfiServerSettingPins
import com.gromi.app.ffi.ServerSettingsChanges as FfiServerSettingsChanges
import com.gromi.app.ffi.ServerSettingsForm as FfiServerSettingsForm
import com.gromi.app.ffi.ServerSettingsSnapshot as FfiServerSettingsSnapshot

class AppsMappingTest {
    private val send = FfiPermissionGrant(FfiPermission.SEND_MESSAGES, "Send messages", "Post in channels")
    private val reads = FfiIntentGrant(FfiIntent.MESSAGE_CONTENT, "Read messages", privileged = true)

    private val consent = FfiAppConsent(
        botPubkey = "b0",
        npub = "npub1b0",
        name = "Dice",
        description = "Rolls",
        icon = "🎲",
        version = 3uL,
        permissions = listOf(send),
        intents = listOf(reads),
        capabilities = listOf(FfiCapabilityGrant(FfiActivityCapability.INSTANCE, "Run an activity")),
        maxPlayers = 4u,
        bundleSha256 = "ab".repeat(32),
        commands = listOf("Roll"),
        asksNothing = false,
        privileged = true,
        unreachable = true,
        agent = FfiAgentDisclosure("Groq", "llama"),
        blockedBy = null,
        installedVersion = 2uL,
        widens = listOf("Read messages"),
    )

    private val form = FfiAgentForm(
        name = "Sage",
        prompt = "Be brief",
        preset = FfiAgentPreset.OLLAMA,
        model = "llama3.1",
        baseUrl = "http://llm.lan:11434",
        acpCommand = "",
        perMemberPerHour = 6u,
        dailyTokens = 200_000uL,
        answerDms = true,
        dmAllow = "npub1x",
        avatar = "data:image/png;base64,AA==",
        banner = null,
        bio = "hi",
    )

    @Test
    fun integrationsCarryWhatConsentGrantsAndTheLookup() {
        val install = FfiAppInstall(
            botPubkey = "b0", npub = "npub1b0", name = "Dice", icon = "🎲", version = 2uL, bundleSha256 = null,
            permissions = listOf(send), intents = emptyList(), blockedBy = "c0", update = FfiAppUpdate(3uL, listOf("Read messages")), mayCall = 1u,
        )
        val mapped = integrations(FfiIntegrations("g", true, listOf(install), FfiAppLookup.Found(consent), listOf(send), listOf(reads)))
        assertTrue(mapped.canManage)
        val row = mapped.installs.single()
        assertEquals(2L, row.version)
        assertEquals(Permission.SendMessages, row.permissions.single().permission)
        assertEquals(3L, row.update?.version)
        assertEquals("c0", row.blockedBy)
        val found = (mapped.lookup as AppLookup.Found).consent
        assertEquals(4, found.maxPlayers)
        assertEquals(2L, found.installedVersion)
        assertEquals("llama", found.agent?.model)
        assertTrue(found.unreachable && found.privileged)
        assertEquals(Intent.MessageContent, mapped.intents.single().intent)
        assertTrue(mapped.intents.single().privileged)
        assertEquals(AppLookup.Refused("k", "bad key"), appLookup(FfiAppLookup.Refused("k", "bad key")))
        assertEquals(AppLookup.NotOnHost("k"), appLookup(FfiAppLookup.NotOnHost("k")))
        for (i in Intent.entries) assertEquals(i, intent(ffiIntent(i)))
    }

    @Test
    fun agentRowsCarryTheirModelAndRuns() {
        val run = FfiAgentRun(FfiAgentPlace.Dial("wss://x", "x"), "x", FfiAgentLight.FAILED, "no key")
        val panel = agentsPanel(
            FfiAgentsPanel(
                mine = listOf(FfiAgentRow("a", "Sage", FfiAgentPreset.GROQ, "llama", FfiAgentLight.ON, true, false, listOf(run))),
                operator = true,
                server = listOf(FfiServerAgentRow("s", "Host", "claude", false, "Retrying")),
                presets = listOf(FfiPresetChoice(FfiAgentPreset.CUSTOM, "Other", false, true, "", "http://")),
                serverPresets = emptyList(),
            ),
        )
        val mine = panel.mine.single()
        assertEquals("llama", mine.model)
        assertEquals(AgentPreset.Groq, mine.preset)
        assertEquals(AgentLight.On, mine.light)
        assertEquals(AgentPlace.Dial("wss://x", "x"), mine.runs.single().place)
        assertEquals(AgentLight.Failed, mine.runs.single().light)
        assertEquals("claude", panel.server.single().model)
        assertTrue(panel.presets.single().editableAddress)
        for (place in listOf(AgentPlace.Dms, AgentPlace.SelfHost, AgentPlace.Dial("u", "l"))) assertEquals(place, agentPlace(ffiAgentPlace(place)))
        for (preset in AgentPreset.entries) assertEquals(preset, agentPreset(ffiAgentPreset(preset)))
    }

    @Test
    fun anAgentFormGoesBackAsItCameAndTheEditorNeverHoldsAKey() {
        assertEquals(form, ffiAgentForm(agentForm(form)))
        val clamped = ffiAgentForm(agentForm(form).copy(perMemberPerHour = -1, dailyTokens = -5))
        assertEquals(0u, clamped.perMemberPerHour)
        assertEquals(0uL, clamped.dailyTokens)
        val editor = agentEditor(FfiAgentEditor("a", form, keySet = true, keyPlaceholder = "sealed", disclosed = "llm.lan", enabled = true, answersDms = true, runs = emptyList()))
        assertTrue(editor.keySet)
        assertEquals("llm.lan", editor.disclosed)
        val server = serverAgentEditor(
            FfiServerAgentEditor(null, form, listOf("g"), true, 5_000uL, "API key", "llm.lan", null, false, listOf(FfiGuildChoice("g", "Club"))),
        )
        assertEquals(5_000L, server.guildDailyTokens)
        assertEquals("Club", server.manageable.single().name)
        val here = guildAgents(FfiGuildAgents(listOf(FfiGuildAgent("a", "Sage", "llama", installed = true)), canAddHere = false))
        assertEquals("llama", here.mine.single().model)
        assertFalse(here.canAddHere)
    }

    @Test
    fun serverSettingsWaitForTheServerAndMarkAgents() {
        val saved = FfiServerSettingsForm("Club", "", true, "40.4", "-3.7", "500", "8192", "2048", "512", "30", "", "3", "", false)
        val pins = FfiServerSettingPins(name = true, description = false, listedPublic = false, location = false, mediaMaxBytes = true)
        val apps = FfiServerAppsTab(
            FfiAppsPolicy.APPROVED,
            listOf("k1"),
            emptyList(),
            listOf(FfiServerAppRow("Club", "b0", "Dice", agent = false), FfiServerAppRow("Club", "b1", "Sage", agent = true)),
        )
        val snapshot = serverSettingsSnapshot(
            FfiServerSettingsSnapshot(saved, pins, "Set by the host", true, "3.0", 64uL, null, listOf(FfiGuildChoice("g", "Lobby")), "Hidden", true, apps),
        )
        assertEquals(saved, ffiServerSettingsForm(snapshot.form!!))
        assertTrue(snapshot.pinned.name && snapshot.pinned.mediaMaxBytes)
        assertEquals(AppsPolicy.Approved, snapshot.apps?.policy)
        assertEquals(listOf(false, true), snapshot.apps?.installs?.map { it.agent })
        assertTrue(snapshot.privateDefault)
        val waiting = serverSettingsSnapshot(FfiServerSettingsSnapshot(null, pins, "", false, "0.0", 0uL, null, emptyList(), null, false, null))
        assertNull(waiting.form)
        assertNull(waiting.apps)
        assertEquals(30, serverSettingsChanges(FfiServerSettingsChanges(true, 30u)).shortensHistory)
        assertNull(serverSettingsChanges(FfiServerSettingsChanges(false, null)).shortensHistory)
        for (policy in AppsPolicy.entries) assertEquals(policy, appsPolicy(ffiAppsPolicy(policy)))
    }

    @Test
    fun theDiscordImportFollowsTheCoresStep() {
        val plan = FfiDiscordImportPlan(
            name = "Alpha Club",
            description = null,
            icon = "data:image/png;base64,AA==",
            banner = null,
            channels = listOf(FfiDiscordImportChannel("general", false, "Say hi", 5u, true)),
            roles = listOf(FfiDiscordImportRole("Mods", "#ff0000")),
            emojis = listOf(FfiDiscordImportEmoji("wave", "data:image/png;base64,AA==")),
            skipped = listOf("Stage channels"),
            writes = 12u,
        )
        val previewing = discordImport(
            FfiDiscordImport(
                FfiDiscordImportStep.PREVIEW, tokenSet = true, canFind = true, busy = false, error = null,
                servers = listOf(FfiDiscordServer("100", "Alpha Club")), reading = null, plan = plan, progress = null,
                guildId = null, summary = null, failure = null, locked = false,
            ),
        )
        assertEquals(DiscordImportStep.Preview, previewing.step)
        assertTrue(previewing.tokenSet)
        assertEquals(5, previewing.plan?.channels?.single()?.slowmodeSecs)
        assertEquals(12, previewing.plan?.writes)
        val running = discordImport(
            FfiDiscordImport(
                FfiDiscordImportStep.RUNNING, true, false, false, null, emptyList(), null, null,
                FfiDiscordImportProgress("Channels", 3u, 12u, 25u), null, null, null, locked = true,
            ),
        )
        assertTrue(running.locked)
        assertEquals(25, running.progress?.percent)
        assertNull(running.plan)
        for (step in FfiDiscordImportStep.entries) discordImportStep(step)
    }
}
