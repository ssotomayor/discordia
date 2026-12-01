package com.discordia.app.ui.home

import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Test

class RendezvousAddressTest {
    @Test
    fun aRendezvousReadsAsItsHostUnlessItsPortIsUnusual() {
        assertEquals("rendezvous.discordia.world", rendezvousLabel("ws://rendezvous.discordia.world:7700"))
        assertEquals("r.example", rendezvousLabel("wss://r.example"))
        assertEquals("r.example:7700", rendezvousLabel("wss://r.example:7700"))
        assertEquals("192.168.0.61:7800", rendezvousLabel("ws://192.168.0.61:7800"))
        assertEquals("[::1]", rendezvousLabel("ws://[::1]:7700"))
    }

    @Test
    fun aBareNameGetsTheRendezvousDefaults() {
        assertEquals("ws://192.168.0.61:7700", normalizeRendezvous("192.168.0.61"))
        assertEquals("wss://r.example", normalizeRendezvous("wss://r.example"))
        assertEquals("wss://r.example:7700", normalizeRendezvous("wss://r.example:7700"))
        assertEquals("ws://[::1]:9000", normalizeRendezvous("[::1]:9000"))
        assertEquals("ws://[::1]:7700", normalizeRendezvous("::1"))
    }

    @Test
    fun aRendezvousIsSpelledOnceHoweverItIsTyped() {
        assertEquals("ws://a.example:7700", normalizeRendezvous(" http://A.example:7700/ "))
        assertEquals("ws://a.example:7700", normalizeRendezvous("a.example"))
        assertEquals("wss://b.example", normalizeRendezvous("https://b.example:443/discover"))
        assertNull(normalizeRendezvous("  "))
    }

    @Test
    fun nonsenseIsNotARendezvous() {
        for (bad in listOf("", "ftp://x", "x:port", "x:0", "x:70000", "my server", "ws://")) {
            assertNull(bad, normalizeRendezvous(bad))
        }
    }

    @Test
    fun theAddFormFillsInWhatWasLeftOut() {
        assertEquals("ws://r.example:7700", composeRendezvous("r.example", false, "7700"))
        assertEquals("wss://r.example", composeRendezvous("r.example", true, ""))
        assertEquals("wss://r.example:8443", composeRendezvous("wss://r.example:8443", false, "7700"))
        assertNull(composeRendezvous("r.example", false, "0"))
        assertNull(composeRendezvous("", false, "7700"))
    }
}
