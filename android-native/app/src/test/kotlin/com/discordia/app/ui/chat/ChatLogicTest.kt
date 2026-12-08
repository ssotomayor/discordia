package com.discordia.app.ui.chat

import com.discordia.app.i18n.I18n
import com.discordia.app.model.ReplyPreview
import java.time.LocalDate
import java.time.ZoneId
import java.time.ZoneOffset
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

class ChatLogicTest {
    private val utc: ZoneId = ZoneOffset.UTC
    private val minute = 60_000L
    private val noon = LocalDate.of(2026, 11, 30).atStartOfDay(utc).toInstant().toEpochMilli() + 12 * 60 * minute

    @Test
    fun consecutiveRowsByOneAuthorWithinFiveMinutesGroup() {
        val quote = ReplyPreview("x", "b", "b", 0, "hi")
        val rows = listOf(
            rowOf("1", "a", noon),
            rowOf("2", "a", noon + 4 * minute),
            rowOf("3", "a", noon + 9 * minute),
            rowOf("4", "b", noon + 10 * minute),
            rowOf("5", "b", noon + 11 * minute, reply = quote),
            rowOf("6", "b", noon + 12 * 60 * minute),
        )
        val places = placeRows(rows, utc)
        assertEquals(listOf(false, true, false, false, false, false), places.map { it.grouped })
        assertEquals(LocalDate.of(2026, 11, 30), places[0].day)
        assertEquals(listOf(true, false, false, false, false, true), places.map { it.day != null })
    }

    @Test
    fun theGroupWindowIsExclusive() {
        assertTrue(groupsWith(rowOf("1", at = 0), rowOf("2", at = GROUP_WINDOW_MILLIS - 1)))
        assertFalse(groupsWith(rowOf("1", at = 0), rowOf("2", at = GROUP_WINDOW_MILLIS)))
    }

    @Test
    fun aDayChangeInTheLocalZoneBreaksAGroup() {
        val tokyo = ZoneId.of("Asia/Tokyo")
        val beforeMidnight = LocalDate.of(2026, 11, 30).atTime(23, 58).atZone(tokyo).toInstant().toEpochMilli()
        val places = placeRows(listOf(rowOf("1", at = beforeMidnight), rowOf("2", at = beforeMidnight + 3 * minute)), tokyo)
        assertFalse(places[1].grouped)
        assertEquals(LocalDate.of(2026, 12, 1), places[1].day)
    }

    @Test
    fun timesAreTwentyFourHourLocal() {
        assertEquals("12:00", clockTime(noon, utc))
        assertEquals("21:00", clockTime(noon, ZoneId.of("Asia/Tokyo")))
        assertEquals("2026-11-30 12:00", editedTime(noon, utc))
        assertEquals("Nov 30, 2026", fileExpiry(noon, utc))
    }

    @Test
    fun dayLabelsSayTodayYesterdayOrTheDate() {
        val today = LocalDate.of(2026, 12, 1)
        val i18n = I18n.English
        assertEquals("Today", dayLabel(today, today, english = true, i18n))
        assertEquals("Yesterday", dayLabel(today.minusDays(1), today, english = true, i18n))
        assertEquals("Fri, Nov 6, 2026", dayLabel(LocalDate.of(2026, 11, 6), today, english = true, i18n))
        assertEquals("06/11/2026", dayLabel(LocalDate.of(2026, 11, 6), today, english = false, i18n))
    }

    @Test
    fun typingNamesOneTwoOrSeveral() {
        val i18n = I18n.English
        assertNull(typingLabel(emptyList(), i18n))
        assertEquals("ana is typing…", typingLabel(listOf("ana"), i18n))
        assertEquals("ana and bo are typing…", typingLabel(listOf("ana", "bo"), i18n))
        assertEquals("several people are typing…", typingLabel(listOf("ana", "bo", "cy"), i18n))
    }

    @Test
    fun reactorsPutYouFirstAndCountTheRest() {
        val i18n = I18n.English
        assertEquals("You, ana", reactorsLabel(mine = true, others = listOf("ana"), count = 2, i18n))
        val others = List(11) { "p$it" }
        assertEquals("You, " + others.joinToString(", ") + " and 3 others", reactorsLabel(true, others + "p11", 15, i18n))
    }

    @Test
    fun anEditUnchangedClosesAndAnEmptyOneNeedsMedia() {
        assertEquals(EditOutcome.Cancel, editOutcome(" same ", "same", hasMedia = false))
        assertEquals(EditOutcome.Keep, editOutcome("  ", "was", hasMedia = false))
        assertEquals(EditOutcome.Save(""), editOutcome("  ", "was", hasMedia = true))
        assertEquals(EditOutcome.Save("new"), editOutcome(" new\n", "was", hasMedia = false))
    }

    @Test
    fun imagesFitFourHundredByThreeHundredWithoutUpscaling() {
        assertEquals(400 to 1600f / 900f, imageFrame(1600, 900))
        assertEquals(200 to 2f, imageFrame(200, 100))
        assertEquals(150 to 0.5f, imageFrame(1000, 2000))
        assertNull(imageFrame(null, 100))
        assertNull(imageFrame(0, 100))
    }

    @Test
    fun aPictureIsDrawnAtADpPerPixelAndShrunkOnlyToFit() {
        // A 160 px sticker in its 160 dp frame on a 2.625× screen fills the frame, as on the desktop.
        assertEquals(2.625f, scaleDown(160f, 160f, 420f, 420f, density = 2.625f), 1e-4f)
        // A tiny picture with no stored size is a dp per pixel, not stretched to the box.
        assertEquals(2.625f, scaleDown(20f, 20f, 735f, 630f, density = 2.625f), 1e-4f)
        // A 640 px preview in a 400 dp frame (1050 px) grows to the frame and no further.
        assertEquals(1050f / 640f, scaleDown(640f, 480f, 1050f, 788f, density = 2.625f), 1e-4f)
        // Larger than the frame: shrunk to fit.
        assertEquals(0.5f, scaleDown(2000f, 1000f, 1000f, 1000f, density = 3f), 1e-4f)
        assertEquals(1f, scaleDown(0f, 10f, 100f, 100f, density = 3f), 1e-4f)
    }

    @Test
    fun fileSizesAndTypes() {
        assertEquals("999 B", fileSize(999))
        assertEquals("245.0 KB", fileSize(245_000))
        assertEquals("1.5 MB", fileSize(1_500_000))
        assertEquals("PDF", fileType("notes.pdf"))
        assertEquals("GZ", fileType("a.tar.gz"))
        assertEquals("FILE", fileType(".bashrc"))
        assertEquals("FILE", fileType("archive.toolong"))
        assertEquals("FILE", fileType("noext"))
    }

    @Test
    fun typingIsSentAtMostEveryTwoSeconds() {
        assertTrue(shouldSendTyping(null, 0))
        assertFalse(shouldSendTyping(1_000, 2_999))
        assertTrue(shouldSendTyping(1_000, 3_000))
    }
}
