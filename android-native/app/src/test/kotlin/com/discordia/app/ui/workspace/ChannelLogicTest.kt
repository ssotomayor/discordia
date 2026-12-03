package com.discordia.app.ui.workspace

import com.discordia.app.model.Channel
import com.discordia.app.model.ChannelKind
import com.discordia.app.model.ChannelPosition
import com.discordia.app.model.VoiceOccupant
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

class ChannelLogicTest {
    private fun chan(name: String, position: Int, kind: ChannelKind = ChannelKind.Text, guild: String = "g") =
        Channel("$guild/$name", guild, name, kind, null, position)

    private fun group(vararg names: Pair<String, Int>) = orderedChannels(names.map { chan(it.first, it.second) }, "g")

    private fun applied(group: List<Channel>, updates: List<ChannelPosition>): List<String> {
        val moved = group.map { c -> updates.firstOrNull { it.channelId == c.id }?.let { c.copy(position = it.position) } ?: c }
        return orderedChannels(moved, "g").map { it.name }
    }

    @Test
    fun dividersSitAmongChannelsByPositionThenName() {
        val all = listOf(
            chan("later", 4, ChannelKind.Divider),
            chan("general", 1),
            chan("Lobby", 0, ChannelKind.Divider),
            chan("voice", 2, ChannelKind.Voice),
            chan("clips", 2),
            chan("other", 0, guild = "h"),
        )
        assertEquals(listOf("Lobby", "general", "clips", "voice", "later"), orderedChannels(all, "g").map { it.name })
        assertEquals(emptyList<Channel>(), orderedChannels(all, null))
    }

    // The tests of `reorder_positions` in channels.rs.
    @Test
    fun draggingDownLandsOnTheTargetSlot() {
        val g = group("a" to 0, "b" to 1, "c" to 2, "d" to 3)
        assertEquals(listOf("b", "c", "a", "d"), applied(g, reorderPositions(g, g[0].id, g[2].id)))
    }

    @Test
    fun draggingUpLandsOnTheTargetSlot() {
        val g = group("a" to 0, "b" to 1, "c" to 2, "d" to 3)
        assertEquals(listOf("a", "d", "b", "c"), applied(g, reorderPositions(g, g[3].id, g[1].id)))
    }

    @Test
    fun aGroupThatNeverHadPositionsGetsThem() {
        val g = group("alpha" to 0, "beta" to 0, "gamma" to 0)
        val updates = reorderPositions(g, g[2].id, g[0].id)
        assertEquals(listOf("gamma", "alpha", "beta"), applied(g, updates))
        assertEquals("gamma is already at 0 and needs no update", 2, updates.size)
    }

    @Test
    fun onlyTheRowsThatMoveAreSent() {
        val g = group("a" to 0, "b" to 1, "c" to 2, "d" to 3, "e" to 4)
        val updates = reorderPositions(g, g[0].id, g[1].id)
        assertEquals(2, updates.size)
        assertEquals(listOf("b", "a", "c", "d", "e"), applied(g, updates))
    }

    @Test
    fun aMixedGuildNumbersAcrossBothKinds() {
        val guild = listOf(
            chan("general", 0),
            chan("random", 1),
            chan("Lobby", 2, ChannelKind.Voice),
            chan("Gaming", 3, ChannelKind.Voice),
        )
        assertEquals(
            listOf(ChannelPosition(guild[3].id, 2), ChannelPosition(guild[2].id, 3)),
            reorderPositions(guild, guild[3].id, guild[2].id),
        )
    }

    @Test
    fun aOneSlotMoveCostsTwoMessagesHoweverBigTheGuild() {
        val guild = (0 until 40).map { chan("c%02d".format(it), it * 3 + 5) }
        assertEquals(2, reorderPositions(guild, guild[20].id, guild[21].id).size)
        assertEquals(emptyList<ChannelPosition>(), reorderPositions(guild, guild[3].id, guild[3].id))
    }

    @Test
    fun moveUpAndDownNameTheNeighbours() {
        val g = group("a" to 0, "b" to 1, "c" to 2)
        assertEquals(null to g[1].id, neighbours(g, g[0].id))
        assertEquals(g[0].id to g[2].id, neighbours(g, g[1].id))
        assertEquals(g[1].id to null, neighbours(g, g[2].id))
    }

    @Test
    fun aMentionCountOutranksTheDot() {
        assertEquals(Badge.None, channelBadge(unread = false, mentions = 0))
        assertEquals(Badge.Dot, channelBadge(unread = true, mentions = 0))
        assertEquals(Badge.Count("3"), channelBadge(unread = true, mentions = 3))
        assertEquals(Badge.Count("120"), guildBadge(unread = false, mentions = 120))
        assertEquals(Badge.None, countBadge(0))
        assertEquals(Badge.Count("2"), countBadge(2))
    }

    @Test
    fun eachMenuItemUnderItsCondition() {
        val m = ChannelMenuItem.entries
        assertEquals(listOf(ChannelMenuItem.Mute), channelMenuItems(ChannelKind.Text, false, false, true, true))
        assertEquals(
            listOf(m[1], m[3], m[4], m[5], m[6], m[7], m[8]),
            channelMenuItems(ChannelKind.Text, canManage = true, canInviteToVoice = false, hasAbove = true, hasBelow = true),
        )
        assertEquals(
            listOf(ChannelMenuItem.InviteToVoice, ChannelMenuItem.WhoCanSee, ChannelMenuItem.Edit, ChannelMenuItem.MoveDown, ChannelMenuItem.Delete),
            channelMenuItems(ChannelKind.Voice, canManage = true, canInviteToVoice = true, hasAbove = false, hasBelow = true),
        )
        assertEquals(
            listOf(ChannelMenuItem.WhoCanSee, ChannelMenuItem.Edit, ChannelMenuItem.MoveUp, ChannelMenuItem.Delete),
            channelMenuItems(ChannelKind.Divider, canManage = true, canInviteToVoice = false, hasAbove = true, hasBelow = false),
        )
    }

    @Test
    fun onlySomeoneWithSomethingToDoGetsAMenu() {
        assertTrue(opensChannelMenu(ChannelKind.Text, canManage = false, canInviteToVoice = false))
        assertFalse(opensChannelMenu(ChannelKind.Divider, canManage = false, canInviteToVoice = true))
        assertFalse(opensChannelMenu(ChannelKind.Voice, canManage = false, canInviteToVoice = false))
        assertTrue(opensChannelMenu(ChannelKind.Voice, canManage = false, canInviteToVoice = true))
    }

    @Test
    fun aVoiceInviteComesOnlyFromInsideTheCall() {
        val voice = chan("v", 0, ChannelKind.Voice)
        assertTrue(canInviteToVoice(voice, voice.id, selfIsMember = true))
        assertFalse(canInviteToVoice(voice, "other", selfIsMember = true))
        assertFalse(canInviteToVoice(voice, voice.id, selfIsMember = false))
        assertFalse(canInviteToVoice(chan("t", 0), "g/t", selfIsMember = true))
    }

    private fun occupant(isSelf: Boolean = false, sharing: Boolean = false, camera: Boolean = false, watching: Boolean = false) =
        VoiceOccupant("c", "k", "n", isSelf, false, false, false, camera, sharing, watching, watching, false, 100, null, null)

    @Test
    fun aShareOrCameraIsWatchedOnlyFromInsideTheCall() {
        assertEquals("Watch their screen" to true, screenButton(occupant(sharing = true), inThisCall = true).let { it.first.source to it.second })
        assertEquals("Stop watching their screen", screenButton(occupant(sharing = true, watching = true), true).first.source)
        assertEquals("Sharing their screen" to false, screenButton(occupant(sharing = true), false).let { it.first.source to it.second })
        assertEquals("Your camera" to false, cameraButton(occupant(isSelf = true, camera = true), true).let { it.first.source to it.second })
        assertEquals("Their camera is on — join the channel to watch", cameraButton(occupant(camera = true), false).first.source)
        assertEquals("Hide their camera", cameraButton(occupant(camera = true, watching = true), true).first.source)
    }

    @Test
    fun keysAreShortenedAsIdentityDoes() {
        assertEquals("npub1td55d…7val", shortNpub("npub1td55dnw953wekmqyzqwq55np5f67w5me4e0wj8zflxmvdt360ydqrt7val"))
        assertEquals("npub1short", shortNpub("npub1short"))
        assertEquals("5b6946cd…791a", truncatePubkey("5b6946cdc5a45d9b6c04101c0a5261a275e75379ae5ee91c49f9b6c6ae3a791a"))
        assertEquals("abcdef", truncatePubkey("abcdef"))
    }
}
