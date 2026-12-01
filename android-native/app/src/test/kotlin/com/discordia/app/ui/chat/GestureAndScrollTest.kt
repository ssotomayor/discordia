package com.discordia.app.ui.chat

import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.unit.IntOffset
import androidx.compose.ui.unit.IntSize
import com.discordia.app.model.MessageRow
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

class GestureAndScrollTest {
    @Test
    fun aSwipeIsDecidedPastTheSlopAndTracksOnlyLeftward() {
        assertEquals(SwipeReply.Decision.Undecided, SwipeReply.decide(-9f, 3f))
        assertEquals(SwipeReply.Decision.Track, SwipeReply.decide(-12f, 4f))
        assertEquals(SwipeReply.Decision.Abandon, SwipeReply.decide(12f, 0f))
        assertEquals(SwipeReply.Decision.Abandon, SwipeReply.decide(-11f, 14f))
        assertEquals(SwipeReply.Decision.Track, SwipeReply.decide(-9.5f, 0f, slop = 8f))
    }

    @Test
    fun theRowFollowsToTheArmPointThenAThirdAsFast() {
        assertEquals(0f, SwipeReply.pull(20f))
        assertEquals(40f, SwipeReply.pull(-40f))
        assertEquals(SwipeReply.LIMIT, SwipeReply.pull(-200f))
        assertEquals(40f, SwipeReply.shown(40f))
        assertEquals(56f + 28f * 0.35f, SwipeReply.shown(84f), 0.001f)
        assertFalse(SwipeReply.armed(55.9f))
        assertTrue(SwipeReply.armed(56f))
        assertEquals(0.5f, SwipeReply.progress(28f))
        assertEquals(1f, SwipeReply.progress(80f))
    }

    @Test
    fun aConversationOpensOnItsFirstUnreadThenWhereItWasLeftThenTheBottom() {
        val keys = listOf("9", "8", "7", "6")
        assertEquals(Opening.Unread(2), opening(keys, "7", ScrollAnchor("6", 10)))
        assertEquals(Opening.Kept(3, 10), opening(keys, null, ScrollAnchor("6", 10)))
        assertEquals(Opening.Kept(3, 10), opening(keys, "gone", ScrollAnchor("6", 10)))
        assertEquals(Opening.Bottom, opening(keys, null, ScrollAnchor("gone", 10)))
        assertEquals(Opening.Bottom, opening(keys, null, null))
    }

    @Test
    fun onlyThePersonLeavesTheBottom() {
        assertTrue(stillFollowing(wasFollowing = true, atBottom = false, personScrolling = false))
        assertFalse(stillFollowing(wasFollowing = true, atBottom = false, personScrolling = true))
        assertFalse(stillFollowing(wasFollowing = false, atBottom = false, personScrolling = false))
        assertTrue(stillFollowing(wasFollowing = false, atBottom = true, personScrolling = true))
    }

    @Test
    fun theUnreadRowSitsAQuarterDown() {
        assertEquals(550, unreadLift(viewport = 800, rowHeight = 50))
        assertEquals(0, unreadLift(viewport = 100, rowHeight = 90))
    }

    @Test
    fun theMenuStaysInsideItsBounds() {
        val bounds = IntSize(400, 800)
        val menu = IntSize(200, 300)
        assertEquals(IntOffset(50, 60), menuOrigin(Offset(50f, 60f), menu, bounds, margin = 8))
        assertEquals(IntOffset(192, 492), menuOrigin(Offset(390f, 790f), menu, bounds, margin = 8))
        assertEquals(IntOffset(8, 8), menuOrigin(Offset(-5f, -5f), menu, bounds, margin = 8))
        assertEquals(IntOffset(8, 8), menuOrigin(Offset(100f, 100f), IntSize(500, 900), bounds, margin = 8))
    }

    @Test
    fun theMenuOffersWhatTheRowAllows() {
        fun shape(row: MessageRow) = menuEntries(row).map {
            when (it) {
                MenuEntry.Separator -> "-"
                is MenuEntry.Item -> it.action.name
            }
        }
        assertEquals(listOf("Reply", "React", "-", "CopyMessage"), shape(rowOf("1")))
        assertEquals(listOf("Reply", "React"), shape(rowOf("1", content = "")))
        assertEquals(
            listOf("Reply", "React", "-", "CopyMessage", "Edit", "Bookmark", "Pin", "-", "Delete"),
            shape(rowOf("1", canEdit = true, canDelete = true, canPin = true, canBookmark = true)),
        )
        assertEquals(listOf("Reply", "React", "-", "Delete"), shape(rowOf("1", content = "", canDelete = true)))
    }
}
