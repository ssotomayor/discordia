package com.discordia.app.ui.tools

import com.discordia.app.i18n.StringKey
import com.discordia.app.model.CommandInput
import org.junit.Assert.assertEquals
import org.junit.Test

class CommandLogicTest {
    @Test
    fun theDialogsFieldsGoToTheCoreAsTyped() {
        val inputs = commandInputs(mapOf("game" to "smash", "kills" to " 12 "), mapOf("players" to listOf("a", "b")))
        assertEquals(
            listOf(CommandInput("game", "smash", emptyList()), CommandInput("kills", " 12 ", emptyList()), CommandInput("players", "", listOf("a", "b"))),
            inputs,
        )
    }

    @Test
    fun onePickReplacesAndSeveralAddUpToTheMost() {
        assertEquals(listOf("b"), pickMember(listOf("a"), "b", 1))
        assertEquals(listOf("a", "b"), pickMember(listOf("a"), "b", 3))
        assertEquals(listOf("a", "b"), pickMember(listOf("a", "b"), "c", 2))
    }

    @Test
    fun whereACommandRunsIsSaidBesideTheButtons() {
        assertEquals(StringKey("offline") to null, whereItRuns(online = false, channelName = "general"))
        assertEquals(StringKey("open a text channel to use them") to null, whereItRuns(online = true, channelName = null))
        assertEquals(StringKey("runs in #{0}") to "general", whereItRuns(online = true, channelName = "general"))
    }
}
