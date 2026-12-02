package com.discordia.app.ui.tools

import com.discordia.app.model.FilePolicy
import com.discordia.app.model.FileRef
import com.discordia.app.model.MessageSearch
import com.discordia.app.model.ServerLimits
import com.discordia.app.ui.chat.rowOf
import java.time.LocalDate
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

class ChatToolsLogicTest {
    private val day = 86_400_000L
    private val nov20 = LocalDate.of(2026, 11, 20)
    private val nov20Millis = 1_795_132_800_000L

    @Test
    fun datesAreUtcDaysAndTheEndIsInclusive() {
        assertEquals(nov20Millis, dateMillis(nov20, nextDay = false))
        assertEquals(nov20Millis + day, dateMillis(nov20, nextDay = true))
        assertNull(dateMillis(null, nextDay = true))
        val query = searchQuery(SearchForm(text = "map", author = "k", after = nov20, before = nov20, files = true), onlyPins = false).getOrThrow()
        assertEquals(MessageSearch("map", "k", nov20Millis, nov20Millis + day, hasAttachment = true, pinnedOnly = false), query)
    }

    @Test
    fun anEndBeforeTheStartIsRefusedEvenForThePins() {
        val backwards = SearchForm(after = nov20, before = nov20.minusDays(1))
        assertEquals("The end date must follow the start date.", searchQuery(backwards, onlyPins = false).exceptionOrNull()?.message)
        assertTrue(searchQuery(backwards, onlyPins = true).isFailure)
    }

    @Test
    fun thePinsListIgnoresTheRestOfTheForm() {
        val form = SearchForm(text = "map", author = "k", after = nov20, files = true)
        assertEquals(MessageSearch(pinnedOnly = true), searchQuery(form, onlyPins = true).getOrThrow())
        assertNull("an empty author is any author", searchQuery(SearchForm(author = ""), onlyPins = false).getOrThrow().author)
    }

    @Test
    fun aFullPageOffersOlderAndAnOffsetOffersNewer() {
        assertFalse(hasNewer(0))
        assertTrue(hasNewer(100))
        assertTrue(hasOlder(SEARCH_PAGE))
        assertFalse(hasOlder(99))
        assertEquals(0, newerOffset(100))
        assertEquals(100, newerOffset(200))
    }

    @Test
    fun resultsAreNewestFirstAndMatchTextInAnyCase() {
        val rows = listOf(
            rowOf("1", author = "a", at = 10, content = "Map night"),
            rowOf("2", author = "b", at = 30, content = "the MAP is up"),
            rowOf("3", author = "a", at = 20, content = "nothing here"),
            rowOf("4", author = "a", at = 30, content = "map v2").copy(pinned = true),
        )
        assertEquals(listOf("4", "2", "1"), searchPage(rows, MessageSearch("map"), 0).map { it.id })
        assertEquals(listOf("4", "1"), searchPage(rows, MessageSearch("map", author = "a"), 0).map { it.id })
        assertEquals(listOf("4"), searchPage(rows, MessageSearch(pinnedOnly = true), 0).map { it.id })
        assertEquals(listOf("4", "2", "3"), searchPage(rows, MessageSearch(afterMillis = 20, beforeMillis = 31), 0).map { it.id })
        assertEquals(listOf("3"), searchPage(rows, MessageSearch(afterMillis = 20, beforeMillis = 30), 0).map { it.id })
        assertEquals(listOf("1"), searchPage(rows, MessageSearch("map"), 2).map { it.id })
        val file = rows[2].copy(attachment = FileRef("a.pdf", "media:x", 1, null))
        assertEquals(listOf("3"), searchPage(rows - rows[2] + file, MessageSearch(hasAttachment = true), 0).map { it.id })
    }

    @Test
    fun fileLimitsAreWholeKilobytesWithinTheServersCeilings() {
        val limits = ServerLimits(maxUploadBytes = 10_000_000, maxAvatarBytes = 2_000_000, maxStickerBytes = 500_000, maxFileRetentionDays = 30)
        val form = FileLimitsForm.of(FilePolicy(maxBytes = 8_000_000, retentionDays = 7, maxAvatarBytes = 1_000_000, maxStickerBytes = 256_000))
        assertEquals(FileLimitsForm("8000", "1000", "256", "7"), form)
        assertEquals(FilePolicy(8_000_000, 7, 1_000_000, 256_000), filePolicyOf(form, limits))
        assertNull(filePolicyOf(form.copy(days = "31"), limits))
        assertNull(filePolicyOf(form.copy(stickersKb = "0"), limits))
        assertNull(filePolicyOf(form.copy(filesKb = "lots"), limits))
        assertEquals(listOf("10000", "2000", "500", "30"), limitArguments(limits).toList())
    }
}
