package com.discordia.app.ui.tools

import com.discordia.app.model.SavedMessage
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Test

class BookmarkLogicTest {
    private fun saved(conversation: String, id: String) =
        SavedMessage(conversation, "label $conversation", null, id, "ana", "hi", 0, null, hasImage = false, attachmentName = null)

    @Test
    fun conversationsAreListedInTheOrderTheirNewestBookmarkWasSaved() {
        val groups = bookmarkGroups(listOf(saved("b", "3"), saved("a", "2"), saved("b", "1")))
        assertEquals(listOf("b" to 2, "a" to 1), groups.map { it.conversation to it.count })
        assertEquals("label b", groups[0].label)
    }

    @Test
    fun thePickedConversationHoldsUntilItHasNoBookmarksLeft() {
        val groups = bookmarkGroups(listOf(saved("b", "3"), saved("a", "2")))
        assertEquals("a", activeGroup(groups, "a"))
        assertEquals("b", activeGroup(groups, "gone"))
        assertEquals("b", activeGroup(groups, null))
        assertNull(activeGroup(emptyList(), "a"))
    }
}
