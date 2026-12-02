package com.discordia.app.ui.connection

import com.discordia.app.model.Topology
import com.discordia.app.model.Transport
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

class ConnectionLogicTest {
    private val remote = Topology(
        selfHosting = false,
        voiceBundled = false,
        listedPublic = false,
        transport = Transport.Quic,
        origin = "host.example:7443",
        rendezvous = null,
        relays = emptyList(),
        inVoice = false,
        voiceSealed = false,
    )

    @Test
    fun aRemoteSessionHasServerRelaysAndTheKey() {
        val legs = legs(remote)
        assertEquals(listOf("Server", "Nostr relays", "Stays here"), legs.map { it.node })
        assertEquals(Seal.EndToEnd, legs[0].seal)
        assertEquals("host.example:7443", legs[0].where)
        assertTrue(legs[0].holdsDb)
        assertNull(legs[0].via)
        assertEquals("no relay connected", legs[1].where)
        assertFalse(legs.last().travels)
    }

    /** Only a relayed connection puts the relay on the arrow; a proxy is readable, so in transit. */
    @Test
    fun theHopIsDrawnOnlyWhenRelayed() {
        assertEquals("via relay", legs(remote.copy(transport = Transport.QuicRelayed))[0].via)
        assertEquals(Seal.InTransit, legs(remote.copy(transport = Transport.Proxied))[0].seal)
        assertEquals(Seal.Local, legs(remote.copy(transport = Transport.Loopback))[0].seal)
    }

    @Test
    fun voiceIsSealedOnlyWithAKey() {
        val open = legs(remote.copy(inVoice = true))
        assertEquals("SFU", open[2].node)
        assertEquals(Seal.InTransit, open[2].seal)
        assertEquals("the SFU this server uses", open[2].where)
        val sealed = legs(remote.copy(inVoice = true, voiceSealed = true, voiceBundled = true))
        assertEquals(Seal.EndToEnd, sealed[2].seal)
        assertEquals("an SFU on this machine", sealed[2].where)
    }

    @Test
    fun aSelfHostSaysWhatItsRendezvousHolds() {
        val host = remote.copy(selfHosting = true, rendezvous = "rendezvous.example:443", listedPublic = true, transport = Transport.QuicRelayed)
        val legs = legs(host)
        assertEquals("Your own server", legs[0].node)
        assertEquals(Seal.Local, legs[0].seal)
        assertEquals("loopback on this machine", legs[0].where)
        val rendezvous = legs.single { it.node == "Rendezvous" }
        assertEquals(
            "This machine registered here so a friend can find it by code. It holds your address and your key, and this guild is listed " +
                "in its public directory. No message or frame passes through it except while relaying, as above.",
            rendezvous.note,
        )
        assertEquals("host + client", youLabel(host).source)
    }

    @Test
    fun relaysAreNamedOnceThenCounted() {
        assertEquals("wss://a", legs(remote.copy(relays = listOf("wss://a")))[1].where)
        assertEquals("wss://a and 2 more", legs(remote.copy(relays = listOf("wss://a", "wss://b", "wss://c")))[1].where)
    }

    /** `a_long_address_loses_its_middle_and_keeps_its_port` and `a_short_address_is_left_exactly_as_it_is`. */
    @Test
    fun aLongAddressLosesItsMiddle() {
        val cut = ellipsize("a-very-long-hostname-indeed.example.test:8443", 30)
        assertTrue(cut.length <= 30)
        assertTrue(cut, cut.endsWith("8443"))
        assertTrue(cut.startsWith("a-very"))
        assertEquals("host:443", ellipsize("host:443", 30))
    }
}
