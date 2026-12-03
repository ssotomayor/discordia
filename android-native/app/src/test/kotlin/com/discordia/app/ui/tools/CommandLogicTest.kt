package com.discordia.app.ui.tools

import com.discordia.app.i18n.StringKey
import com.discordia.app.model.CommandInput
import org.junit.Assert.assertEquals
import org.junit.Test

class CommandLogicTest {
    @Test
    fun aPickReplacesForOneAndAddsUpToTheMost() {
        assertEquals(listOf("b"), pickMember(listOf("a"), "b", max = 1))
        assertEquals(listOf("a", "b"), pickMember(listOf("a"), "b", max = 3))
        assertEquals(listOf("a", "b"), pickMember(listOf("a", "b"), "c", max = 2))
    }

    @Test
    fun theDialogSaysWhereACommandRuns() {
        assertEquals(StringKey("offline") to null, whereItRuns(online = false, channelName = "general"))
        assertEquals(StringKey("open a text channel to use them") to null, whereItRuns(online = true, channelName = null))
        assertEquals(StringKey("runs in #{0}") to "general", whereItRuns(online = true, channelName = "general"))
    }

    @Test
    fun anEditReplacesItsFieldOrAddsIt() {
        val inputs = listOf(CommandInput("mode", "fast"), CommandInput("times", "2"))
        assertEquals(CommandInput("times", "2"), inputOf(inputs, "times"))
        assertEquals(CommandInput("who"), inputOf(inputs, "who"))
        assertEquals(
            listOf(CommandInput("mode", "slow"), CommandInput("times", "2")),
            withInput(inputs, CommandInput("mode", "slow")),
        )
        assertEquals(inputs + CommandInput("who", members = listOf("k1")), withInput(inputs, CommandInput("who", members = listOf("k1"))))
    }

    @Test
    fun inputsSurviveSavedState() {
        val inputs = listOf(CommandInput("mode", "fast"), CommandInput("who", members = listOf("k1", "k2")), CommandInput("note"))
        assertEquals(inputs, unpackInputs(packInputs(inputs)))
        assertEquals(emptyList<CommandInput>(), unpackInputs(null))
    }
}
