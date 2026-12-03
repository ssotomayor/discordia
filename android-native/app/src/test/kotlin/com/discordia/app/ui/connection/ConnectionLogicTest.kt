package com.discordia.app.ui.connection

import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test

class ConnectionLogicTest {
    @Test
    fun aLongAddressLosesItsMiddle() {
        val cut = ellipsize("a-very-long-hostname-indeed.example.test:8443", 30)
        assertTrue(cut.length <= 30)
        assertTrue(cut, cut.endsWith("8443"))
        assertTrue(cut.startsWith("a-very"))
        assertEquals("host:443", ellipsize("host:443", 30))
    }
}
