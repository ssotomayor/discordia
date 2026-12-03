package com.discordia.app.ui.tools

import com.discordia.app.model.PollDuration
import com.discordia.app.model.PollRules
import org.junit.Assert.assertEquals
import org.junit.Test

class PollLogicTest {
    private fun rules(vararg durations: PollDuration) = PollRules(300, 80, 2, 10, durations.toList())

    @Test
    fun charactersAreCodePoints() {
        assertEquals(3, charCount("a😀b"))
    }

    @Test
    fun theFormStartsOnTheCoresDefaultDuration() {
        val hour = PollDuration(0, "1 hour", 3600, default = false)
        val day = PollDuration(2, "1 day", 86_400, default = true)
        assertEquals(2, defaultDuration(rules(hour, day)))
        assertEquals("none marked: the first", 0, defaultDuration(rules(hour)))
        assertEquals(0, defaultDuration(rules()))
    }
}
