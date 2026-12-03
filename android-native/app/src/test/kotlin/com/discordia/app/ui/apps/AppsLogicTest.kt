package com.discordia.app.ui.apps

import com.discordia.app.i18n.StringKey
import com.discordia.app.model.AppConsent
import com.discordia.app.model.AppLookup
import com.discordia.app.model.CapabilityGrant
import com.discordia.app.model.ActivityCapability
import com.discordia.app.model.Intent
import com.discordia.app.model.IntentGrant
import com.discordia.app.model.Permission
import com.discordia.app.model.PermissionGrant
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

class AppsLogicTest {
    private val key = "ab".repeat(32)

    private fun consent(
        permissions: List<PermissionGrant> = emptyList(),
        intents: List<IntentGrant> = emptyList(),
        capabilities: List<CapabilityGrant> = emptyList(),
        maxPlayers: Int = 1,
    ) = AppConsent(
        botPubkey = key, npub = "npub1x", name = "RPS", description = "", icon = "✊", version = 2,
        permissions = permissions, intents = intents, capabilities = capabilities, maxPlayers = maxPlayers,
        bundleSha256 = null, commands = emptyList(),
        asksNothing = permissions.isEmpty() && intents.isEmpty() && capabilities.isEmpty(),
        privileged = intents.any { it.privileged }, unreachable = false, agent = null, blockedBy = null,
        installedVersion = null, widens = emptyList(),
    )

    private val reads = IntentGrant(Intent.MessageContent, "Message content", privileged = true)
    private val events = IntentGrant(Intent.GuildMessages, "Message events (no content)", privileged = false)

    @Test
    fun aLookupShowsNothingThenANoteThenTheConsent() {
        assertNull(lookupView(null))
        assertEquals(LookupView.Note(StringKey("Looking…")), lookupView(AppLookup.Looking(key)))
        assertEquals(
            LookupView.Note(StringKey("Looking on your relays… This host has never seen that app's manifest.")),
            lookupView(AppLookup.NotOnHost(key)),
        )
        assertEquals(
            LookupView.Note(StringKey("That key's manifest was refused: {0}"), "the signature does not verify"),
            lookupView(AppLookup.Refused(key, "the signature does not verify")),
        )
        val found = consent()
        assertEquals(LookupView.Consent(found), lookupView(AppLookup.Found(found)))
    }

    @Test
    fun theConsentListsPermissionsThenEventsThenTheActivity() {
        val lines = consentLines(
            consent(
                permissions = listOf(PermissionGrant(Permission.SendMessages, "Send messages", "")),
                intents = listOf(events, reads),
                capabilities = listOf(CapabilityGrant(ActivityCapability.UserRead, "See your name and public key")),
                maxPlayers = 4,
            ),
        )
        assertEquals(
            listOf(
                ConsentLine.Grant("Send messages"),
                ConsentLine.Receive("Message events (no content)", privileged = false),
                ConsentLine.Receive("Message content", privileged = true),
                ConsentLine.Activity("See your name and public key"),
                ConsentLine.Players(4),
            ),
            lines,
        )
    }

    @Test
    fun anAppAskingNothingSaysSoAndOnePlayerIsNotMentioned() {
        assertEquals(listOf(ConsentLine.Nothing), consentLines(consent()))
    }

    @Test
    fun aManualInstallChecksTheKeyThenAsksOnceForAPrivilegedEvent() {
        val grants = listOf(events, reads, IntentGrant(Intent.Members, "Member join/leave events", privileged = true))
        assertEquals(ManualStep.Refuse("Enter the bot's public key."), manualStep("  ", listOf(Intent.GuildMessages), grants, confirming = false))
        assertTrue(manualStep("nope", listOf(Intent.GuildMessages), grants, confirming = false) is ManualStep.Refuse)
        assertEquals(ManualStep.Install(key), manualStep(key.uppercase(), listOf(Intent.GuildMessages), grants, confirming = false))
        assertEquals(ManualStep.Confirm, manualStep(key, listOf(Intent.GuildMessages, Intent.Members), grants, confirming = false))
        assertEquals(ManualStep.Install(key), manualStep(key, listOf(Intent.Members), grants, confirming = true))
    }

    @Test
    fun onlyThePrivilegedEventsSayWhatTheyRead() {
        assertEquals(StringKey("• the text and images of every message in this guild"), readsLine(Intent.MessageContent))
        assertEquals(StringKey("• who joins and who leaves this guild"), readsLine(Intent.Members))
        assertNull(readsLine(Intent.Reactions))
    }
}
