package com.discordia.app.ui.guild

import com.discordia.app.model.GuildTab
import com.discordia.app.model.TabInfo
import org.junit.Assert.assertEquals
import org.junit.Test

class GuildFilesLogicTest {
    @Test
    fun kilobytesReadAsMegabytesExactly() {
        assertEquals("10", mbText(10_000))
        assertEquals("2.097", mbText(2_097))
        assertEquals("2.1", mbText(2_100))
        assertEquals("0.005", mbText(5))
        assertEquals("0", mbText(0))
    }

    @Test
    fun filesSitsAfterAccessForWhoeverManagesTheGuild() {
        val files = TabInfo(GuildTab.Files, "Files", "")
        val tabs = listOf(GuildTab.Overview, GuildTab.Access, GuildTab.Moderation).map { TabInfo(it, it.name, "") }
        assertEquals(listOf(GuildTab.Overview, GuildTab.Access, GuildTab.Files, GuildTab.Moderation), withFilesPage(tabs, files, manage = true).map { it.tab })
        assertEquals(listOf(GuildTab.Files), withFilesPage(emptyList(), files, manage = true).map { it.tab })
        val roles = listOf(TabInfo(GuildTab.Roles, "Roles", ""))
        assertEquals(roles, withFilesPage(roles, files, manage = false))
    }

    @Test
    fun retentionIsMarkedOnFiles() {
        assertEquals(listOf(GuildTab.Overview, GuildTab.Files), unsavedPages(listOf(GuildTab.Overview, GuildTab.Moderation)))
        assertEquals(listOf(GuildTab.Access), unsavedPages(listOf(GuildTab.Access)))
        assertEquals(emptyList<GuildTab>(), unsavedPages(emptyList()))
    }
}
