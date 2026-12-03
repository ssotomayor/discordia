package com.discordia.app.ui.tools

import androidx.compose.ui.unit.IntOffset
import androidx.compose.ui.unit.IntRect
import androidx.compose.ui.unit.IntSize
import com.discordia.app.i18n.I18n
import java.time.LocalDate
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

class DateLogicTest {
    private fun date(y: Int, m: Int, d: Int) = LocalDate.of(y, m, d)

    @Test
    fun aMonthGridStartsOnMondayAndHoldsSixWeeks() {
        val grid = monthGrid(date(2026, 11, 1))
        assertEquals(42, grid.size)
        assertEquals("1 Nov 2026 is a Sunday", date(2026, 10, 26), grid[0])
        assertTrue(date(2026, 11, 30) in grid)
        assertEquals("a month starting on Monday starts the grid", date(2026, 6, 1), monthGrid(date(2026, 6, 1))[0])
    }

    @Test
    fun monthsStepAcrossYears() {
        assertEquals(date(2027, 1, 1), shiftMonth(date(2026, 12, 1), 1))
        assertEquals(date(2025, 12, 1), shiftMonth(date(2026, 1, 1), -1))
        assertEquals(date(2026, 3, 1), firstOf(date(2026, 3, 31)))
    }

    @Test
    fun datesAndTimesAreWrittenAsTheLanguageOrdersThem() {
        assertEquals("5 March 2026", shownDate(date(2026, 3, 5), I18n.English))
        assertEquals("March 2026", shownMonth(date(2026, 3, 1), I18n.English))
        assertEquals("07:05", shownTime(TimeOfDay(7, 5)))
        assertEquals(12, MINUTES.size)
        assertEquals(55, MINUTES.last())
    }

    @Test
    fun aPopoverOpensUnderItsTriggerAndFlipsAboveWhenItDoesNotFit() {
        val window = IntSize(400, 800)
        assertEquals(IntOffset(20, 106), anchoredOrigin(IntRect(20, 60, 200, 100), IntSize(200, 300), window, 8, 6))
        assertEquals(IntOffset(20, 394), anchoredOrigin(IntRect(20, 700, 200, 740), IntSize(200, 300), window, 8, 6))
        assertEquals("kept inside on the right", IntOffset(192, 106), anchoredOrigin(IntRect(300, 60, 380, 100), IntSize(200, 300), window, 8, 6))
        assertEquals("never above the top margin", IntOffset(20, 8), anchoredOrigin(IntRect(20, 300, 200, 340), IntSize(200, 600), window, 8, 6))
    }

    @Test
    fun theCoresDaysAreSpelledYearMonthDay() {
        assertEquals("2026-03-05", isoDate(date(2026, 3, 5)))
        assertEquals(date(2026, 3, 5), parseIsoDate("2026-03-05"))
        assertNull(parseIsoDate(""))
        assertNull(parseIsoDate("5 March 2026"))
        assertNull(parseIsoDate("2026-02-30"))
    }
}
