package com.discordia.app.ui.chat

import org.junit.Assert.assertEquals
import org.junit.Test

class JumpLogicTest {
    private val held = listOf("m1", "m2", "m3")

    @Test
    fun aHeldMessageIsShown() {
        assertEquals(JumpStep.Show, jumpStep(selected = true, isDm = false, heldIds = held, oldestMillis = 100, target = "m2", atMillis = 500))
    }

    @Test
    fun anotherConversationOrADmMissIsGivenUp() {
        assertEquals(JumpStep.GiveUp, jumpStep(selected = false, isDm = false, heldIds = held, oldestMillis = 100, target = "m2", atMillis = 500))
        assertEquals(JumpStep.GiveUp, jumpStep(selected = true, isDm = true, heldIds = held, oldestMillis = 900, target = "x", atMillis = 500))
    }

    @Test
    fun aMissNewerThanTheOldestHeldCannotBeFurtherBack() {
        assertEquals(JumpStep.GiveUp, jumpStep(selected = true, isDm = false, heldIds = held, oldestMillis = 100, target = "x", atMillis = 500))
    }

    @Test
    fun aMissOlderThanEverythingHeldPagesBackFromTheOldest() {
        assertEquals(JumpStep.Fetch(900), jumpStep(selected = true, isDm = false, heldIds = held, oldestMillis = 900, target = "x", atMillis = 500))
        assertEquals(JumpStep.Fetch(500), jumpStep(selected = true, isDm = false, heldIds = held, oldestMillis = 500, target = "x", atMillis = 500))
        assertEquals(JumpStep.Wait, jumpStep(selected = true, isDm = false, heldIds = emptyList(), oldestMillis = null, target = "x", atMillis = 500))
    }
}
