package com.discordia.app.ui.chat

import com.discordia.app.model.MessageJump
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Test

class JumpLogicTest {
    private val keys = listOf("m3", "m2", "m1")

    @Test
    fun aHeldRowSitsAfterThePrivateNotes() {
        assertEquals(1, jumpIndex(MessageJump("c", "m2", "m1", loading = false), keys, notes = 0))
        assertEquals(3, jumpIndex(MessageJump("c", "m2", "m1", loading = false), keys, notes = 2))
    }

    @Test
    fun nothingScrollsWhileTheCorePagesBackOrBeforeTheRowArrives() {
        assertNull(jumpIndex(MessageJump("c", "m2", "m1", loading = true), keys, notes = 0))
        assertNull(jumpIndex(MessageJump("c", "m0", "m0", loading = false), keys, notes = 0))
        assertNull(jumpIndex(null, keys, notes = 0))
    }
}
