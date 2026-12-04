package com.discordia.app.ui.workspace

import com.discordia.app.model.Guild
import com.discordia.app.model.GuildAbilities
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

class RailLogicTest {
    private fun guild(owner: String = "k", can: GuildAbilities = GuildAbilities()) = Guild("g", "Guild", null, owner, can = can)

    @Test
    fun aSystemGuildHasAMenuOnlyForAnOperator() {
        assertTrue(hasGuildMenu(guild(), operator = false))
        assertFalse(hasGuildMenu(guild(owner = ""), operator = false))
        assertTrue(hasGuildMenu(guild(owner = ""), operator = true))
        assertTrue(hasGuildMenu(guild(owner = "", can = GuildAbilities(manageChannels = true)), operator = false))
    }

    @Test
    fun aMemberCanMuteAndLeave() {
        assertEquals(listOf(GuildMenuItem.Mute, GuildMenuItem.Leave), guildMenuItems(guild()))
    }

    @Test
    fun anOwnerManagesTransfersAndDeletes() {
        val can = GuildAbilities(
            manageChannels = true, invite = true, manageGuild = true, manageRoles = true,
            owner = true, canBeDefault = true, canDelete = true,
        )
        assertEquals(GuildMenuItem.entries.filter { it != GuildMenuItem.Leave }, guildMenuItems(guild(can = can)))
        assertEquals(
            "the default guild cannot be deleted, and its owner does not leave it",
            GuildMenuItem.entries.filter { it != GuildMenuItem.Leave && it != GuildMenuItem.Delete },
            guildMenuItems(guild(can = can.copy(canDelete = false, isDefault = true))),
        )
    }

    @Test
    fun managingOnlyRolesStillOpensTheSettings() {
        val items = guildMenuItems(guild(can = GuildAbilities(manageRoles = true)))
        assertEquals(listOf(GuildMenuItem.Settings, GuildMenuItem.Mute, GuildMenuItem.Leave), items)
    }

    @Test
    fun aSystemGuildIsNeitherTransferredNorLeft() {
        assertEquals(listOf(GuildMenuItem.Mute), guildMenuItems(guild(owner = "")))
    }

    // `guild_accent_to_apply` (trap 21).
    @Test
    fun aGuildAccentIsOffInDmsAndUnderKeepMyAccent() {
        assertEquals(0xFF112233L, guildAccentToApply(dmMode = false, keepMyAccent = false, guildAccent = 0xFF112233L))
        assertNull(guildAccentToApply(dmMode = true, keepMyAccent = false, guildAccent = 0xFF112233L))
        assertNull(guildAccentToApply(dmMode = false, keepMyAccent = true, guildAccent = 0xFF112233L))
        assertNull(guildAccentToApply(dmMode = false, keepMyAccent = false, guildAccent = null))
    }

    @Test
    fun serverInitialsSkipPunctuation() {
        assertEquals("CE", serverInitials("chat.example.org"))
        assertEquals("PF", serverInitials("purple-fox-42"))
        assertEquals("", serverInitials("--"))
    }
}
