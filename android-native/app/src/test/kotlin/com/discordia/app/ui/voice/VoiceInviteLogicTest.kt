package com.discordia.app.ui.voice

import com.discordia.app.i18n.StringKey
import com.discordia.app.model.InvitePeer
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

class VoiceInviteLogicTest {
    @Test
    fun theCardIsGoneAtItsDeadlineAndConnectedInsideTheCall() {
        val deadline = 1_000_000L
        assertEquals(InviteCardState.Join, inviteCardState("c", null, deadline, deadline - 1))
        assertEquals(InviteCardState.Expired, inviteCardState("c", null, deadline, deadline))
        assertEquals(InviteCardState.Connected, inviteCardState("c", "c", deadline, deadline - 1))
        assertEquals(InviteCardState.Join, inviteCardState("c", "other", null, deadline))
        assertEquals(24L * 3600 * 1000, INVITE_LIFETIME_MILLIS)
    }

    @Test
    fun recipientSearchIgnoresCaseMatchesKeysAndSortsByName() {
        val peers = listOf(
            InvitePeer("b2", "bob", member = true),
            InvitePeer("a1", "Alice", member = false),
            InvitePeer("c3", "alice", member = true),
        )
        assertEquals(listOf("a1", "c3", "b2"), invitePeers(peers, "").map { it.pubkey })
        assertEquals(listOf("a1", "c3"), invitePeers(peers, " ALICE ").map { it.pubkey })
        assertEquals(listOf("b2"), invitePeers(peers, "b2").map { it.pubkey })
        assertTrue(invitePeers(peers, "zed").isEmpty())
    }

    @Test
    fun outsidersNeedTheAddressAndTheCode() {
        val member = InvitePeer("m", "Member", member = true)
        val outsider = InvitePeer("o", "Outsider", member = false)
        assertTrue(canSendInvite(member, addressKnown = false, codeKnown = false))
        assertFalse(canSendInvite(outsider, addressKnown = true, codeKnown = false))
        assertFalse(canSendInvite(outsider, addressKnown = false, codeKnown = true))
        assertTrue(canSendInvite(outsider, addressKnown = true, codeKnown = true))
    }

    @Test
    fun theNoticeSaysWhatOutsidersAreWaitingFor() {
        assertEquals(
            StringKey("A public server address is needed to invite people outside this community."),
            inviteNotice(addressKnown = false, codeKnown = false, canCreateInvite = true),
        )
        assertEquals(StringKey("Fetching the invite code…"), inviteNotice(addressKnown = true, codeKnown = false, canCreateInvite = true))
        assertNull(inviteNotice(addressKnown = true, codeKnown = false, canCreateInvite = false))
        assertNull(inviteNotice(addressKnown = true, codeKnown = true, canCreateInvite = true))
    }
}
