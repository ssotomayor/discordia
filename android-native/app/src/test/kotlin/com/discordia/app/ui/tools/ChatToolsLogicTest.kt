package com.discordia.app.ui.tools

import com.discordia.app.model.SearchQuery
import org.junit.Assert.assertEquals
import org.junit.Test

class ChatToolsLogicTest {
    @Test
    fun pagesStepByAHundredAndNewerStopsAtTheNewest() {
        assertEquals(100, olderOffset(0))
        assertEquals(100, newerOffset(200))
        assertEquals(0, newerOffset(50))
    }

    @Test
    fun theSearchFormSurvivesSavedState() {
        val query = SearchQuery("map", "k", "2026-11-20", "", hasAttachment = true, pinnedOnly = false)
        assertEquals(query, unpackSearch(packSearch(query)))
        assertEquals(SearchQuery(), unpackSearch(null))
        assertEquals("a stale shape starts empty", SearchQuery(), unpackSearch(listOf("map")))
    }
}
