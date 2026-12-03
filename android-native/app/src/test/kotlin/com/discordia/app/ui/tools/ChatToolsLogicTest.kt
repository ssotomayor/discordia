package com.discordia.app.ui.tools

import com.discordia.app.model.FileLimits
import com.discordia.app.model.SearchQuery
import org.junit.Assert.assertArrayEquals
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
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

    private val limits = FileLimits(
        filesKb = 8000,
        avatarsKb = 2000,
        stickersKb = 500,
        days = 30,
        maxFilesKb = 25_000,
        maxAvatarsKb = 4000,
        maxStickersKb = 1000,
        maxDays = 365,
        canEdit = true,
    )

    @Test
    fun theFormStartsOnTheGuildsLimits() {
        assertEquals(FileLimitsForm("8000", "2000", "500", "30"), FileLimitsForm.of(limits))
    }

    @Test
    fun onlyWholeNumbersGoToTheCore() {
        assertEquals(FileLimitValues(10, 20, 30, 7), fileLimitValues(FileLimitsForm(" 10", "20", "30 ", "7")))
        assertNull(fileLimitValues(FileLimitsForm("10", "lots", "30", "7")))
        assertNull(fileLimitValues(FileLimitsForm("10", "20", "30", "")))
    }

    @Test
    fun theRefusalNamesTheServersCeilingsInOrder() {
        assertArrayEquals(arrayOf("25000", "4000", "1000", "365"), limitArguments(limits))
    }
}
