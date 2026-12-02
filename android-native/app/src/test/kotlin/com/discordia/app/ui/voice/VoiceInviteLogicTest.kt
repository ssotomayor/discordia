package com.discordia.app.ui.voice

import com.discordia.app.model.InviteCandidate
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test

class VoiceInviteLogicTest {
    private fun person(pubkey: String, name: String) = InviteCandidate(pubkey, name, pubkey.takeLast(4), null, canSend = true, queued = false)

    @Test
    fun recipientSearchIgnoresCaseMatchesKeysAndSortsByName() {
        val peers = listOf(person("b2", "bob"), person("a1", "Alice"), person("c3", "alice"))
        assertEquals(listOf("a1", "c3", "b2"), invitePeers(peers, "").map { it.pubkey })
        assertEquals(listOf("a1", "c3"), invitePeers(peers, " ALICE ").map { it.pubkey })
        assertEquals(listOf("b2"), invitePeers(peers, "b2").map { it.pubkey })
        assertTrue(invitePeers(peers, "zed").isEmpty())
    }
}
