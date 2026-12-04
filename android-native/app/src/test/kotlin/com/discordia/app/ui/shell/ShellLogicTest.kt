package com.discordia.app.ui.shell

import com.discordia.app.model.Selection
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

class ShellLogicTest {
    private val guild = Selection(dmMode = false, guildId = "g", channelId = "general")
    private val dm = Selection(dmMode = true, guildId = "g", channelId = "dm-ana")

    @Test
    fun aDmOpenedFromElsewhereTurnsToMessages() {
        assertEquals(ShellTab.Messages, tabFor(guild, dm, ShellTab.Servers))
        assertEquals(ShellTab.Messages, tabFor(guild, dm, ShellTab.You))
        assertEquals(ShellTab.Messages, tabFor(dm, dm.copy(channelId = "dm-bo"), ShellTab.Servers))
    }

    @Test
    fun messagesStaysPutForItsOwnConversations() {
        assertNull(tabFor(guild, dm, ShellTab.Messages))
        assertNull(tabFor(dm, dm.copy(channelId = "dm-bo"), ShellTab.Messages))
        assertNull(tabFor(dm, dm, ShellTab.Servers))
    }

    @Test
    fun aGuildChannelOpenedFromElsewhereTurnsToServers() {
        assertEquals(ShellTab.Servers, tabFor(dm, guild, ShellTab.Messages))
        assertEquals(ShellTab.Servers, tabFor(dm, guild, ShellTab.You))
        assertEquals(ShellTab.Servers, tabFor(guild, guild.copy(channelId = "clips"), ShellTab.You))
        assertEquals(ShellTab.Servers, tabFor(guild, guild.copy(channelId = "clips"), ShellTab.Messages))
        assertNull(tabFor(dm, guild, ShellTab.Servers))
        assertNull(tabFor(guild, guild.copy(channelId = "clips"), ShellTab.Servers))
    }

    @Test
    fun nothingSelectedTurnsNothing() {
        assertNull(tabFor(guild, Selection(true, "g", null), ShellTab.Servers))
        assertNull(tabFor(dm, Selection(false, "g", null), ShellTab.Messages))
    }

    @Test
    fun aSessionsFirstChannelTurnsNothing() {
        assertNull(tabFor(Selection(false, null, null), guild, ShellTab.You))
        assertNull(tabFor(Selection(false, "g", null), guild, ShellTab.Messages))
    }

    @Test
    fun theBarHidesOnlyInsideAConversation() {
        assertFalse(tabsHidden(ShellTab.Servers, connected = false, serverPageDeep = true, dmChatOpen = true))
        assertFalse(tabsHidden(ShellTab.Servers, connected = true, serverPageDeep = false, dmChatOpen = true))
        assertTrue(tabsHidden(ShellTab.Servers, connected = true, serverPageDeep = true, dmChatOpen = false))
        assertTrue(tabsHidden(ShellTab.Messages, connected = true, serverPageDeep = false, dmChatOpen = true))
        assertFalse(tabsHidden(ShellTab.Messages, connected = false, serverPageDeep = true, dmChatOpen = false))
        assertFalse(tabsHidden(ShellTab.You, connected = true, serverPageDeep = true, dmChatOpen = true))
    }
}
