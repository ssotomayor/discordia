package com.discordia.app.ui.tools

import com.discordia.app.model.SavedGroup
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Test

class BookmarkLogicTest {
    private fun group(key: String) = SavedGroup(key, "label $key", 1, null, null, emptyList())

    @Test
    fun thePickedConversationHoldsUntilItHasNoBookmarksLeft() {
        val groups = listOf(group("b"), group("a"))
        assertEquals("a", activeGroup(groups, "a"))
        assertEquals("b", activeGroup(groups, "gone"))
        assertEquals("b", activeGroup(groups, null))
        assertNull(activeGroup(emptyList(), "a"))
    }
}
