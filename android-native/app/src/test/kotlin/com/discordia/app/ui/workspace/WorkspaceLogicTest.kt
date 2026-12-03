package com.discordia.app.ui.workspace

import com.discordia.app.model.Selection
import org.junit.Assert.assertEquals
import org.junit.Test

class WorkspaceLogicTest {
    // The table of `a_channel_picked_opens_the_chat_and_a_guild_picked_shows_its_channels`.
    @Test
    fun aChannelPickedOpensTheChatAndAGuildPickedShowsItsChannels() {
        val (a, b) = "a" to "b"
        fun guild(channel: String?) = Selection(dmMode = false, guildId = "g", channelId = channel)
        fun dm(channel: String?) = Selection(dmMode = true, guildId = null, channelId = channel)
        val table = listOf(
            Case(guild(a), guild(b), null, true),
            Case(guild(a), guild(b), b, false),
            // A pick that changed nothing must not swallow a later selection from elsewhere.
            Case(guild(a), guild(b), a, true),
            Case(guild(null), guild(a), null, false),
            Case(guild(a), guild(null), null, false),
            Case(guild(a), dm(b), null, false),
            Case(dm(a), dm(b), null, true),
        )
        for (case in table) {
            assertEquals(case.toString(), case.expected, opensChat(case.previous, case.current, case.pick))
        }
    }

    @Test
    fun aTabPressTurnsInAtMostOneShortSlide() {
        assertEquals(120, pageTurnMillis(0f, 1))
        assertEquals(120, pageTurnMillis(0f, 2))
        assertEquals(60, pageTurnMillis(1.5f, 1))
        assertEquals(0, pageTurnMillis(2f, 2))
    }

    private data class Case(val previous: Selection, val current: Selection, val pick: String?, val expected: Boolean)
}
