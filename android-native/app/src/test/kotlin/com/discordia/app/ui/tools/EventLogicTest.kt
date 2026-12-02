package com.discordia.app.ui.tools

import com.discordia.app.i18n.I18n
import com.discordia.app.model.Channel
import com.discordia.app.model.ChannelKind
import com.discordia.app.model.EventDraft
import com.discordia.app.model.EventRepeat
import com.discordia.app.model.GuildEvent
import java.time.LocalDate
import java.time.ZoneId
import java.time.ZoneOffset
import java.time.ZonedDateTime
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

class EventLogicTest {
    private val madrid: ZoneId = ZoneId.of("Europe/Madrid")
    private val utc: ZoneId = ZoneOffset.UTC
    private val hour = 3_600_000L
    private val day = 24 * hour

    private fun at(text: String): Long = ZonedDateTime.parse(text).toInstant().toEpochMilli()

    private fun event(start: Long, length: Long, repeat: EventRepeat = EventRepeat.Never, allDay: Boolean = false) =
        GuildEvent("e", "g", "Raid", "", start, start + length, null, repeat, null, "k", allDay)

    private fun draft(length: Long, repeat: EventRepeat = EventRepeat.Never, allDay: Boolean = false, name: String = "Raid") =
        EventDraft(name, "", 0, length, null, repeat, null, allDay)

    @Test
    fun aLongEventNameIsCutToFitBesideTheCommunityName() {
        assertEquals("Raid", shortened("Raid", 24))
        val short = shortened("The very long weekly community game night", 24)
        assertEquals(24, charCount(short))
        assertTrue(short.endsWith("…"))
    }

    @Test
    fun aPickedLocalTimeRoundTripsThroughUtc() {
        val day = LocalDate.of(2026, 11, 20)
        val instant = localInstant(day, TimeOfDay(20, 30), madrid)!!
        assertEquals(day, localDate(instant, madrid))
        assertEquals(TimeOfDay(20, 30), localTime(instant, madrid))
        assertNull(localInstant(day, TimeOfDay(24, 0), madrid))
    }

    @Test
    fun aSkippedTimeIsNoneAndARepeatedOneIsItsEarlierInstant() {
        assertNull(localInstant(LocalDate.of(2026, 3, 29), TimeOfDay(2, 30), madrid))
        assertEquals(at("2026-10-25T00:30:00Z"), localInstant(LocalDate.of(2026, 10, 25), TimeOfDay(2, 30), madrid))
    }

    @Test
    fun anAllDaySpanCoversItsDaysFromLocalMidnight() {
        val first = LocalDate.of(2026, 11, 20)
        val (start, end) = daySpan(first, first, madrid)!!
        assertEquals(first, localDate(start, madrid))
        assertEquals(TimeOfDay(0, 0), localTime(start, madrid))
        assertEquals(first.plusDays(1), localDate(end, madrid))
        assertEquals("the end is the next midnight, the last day is the first", first, lastDay(end, madrid))
        val last = LocalDate.of(2026, 11, 22)
        assertEquals(last, lastDay(daySpan(first, last, madrid)!!.second, madrid))
    }

    @Test
    fun aOneOffHasOneRunAndThenNone() {
        val e = event(at("2026-11-20T18:00:00Z"), 2 * hour)
        assertEquals(e.startsAtMillis to e.endsAtMillis, occurrence(e, e.startsAtMillis - day))
        assertTrue(isLive(e, e.startsAtMillis + hour))
        assertNull(occurrence(e, e.endsAtMillis))
        assertFalse(isLive(e, e.endsAtMillis))
    }

    @Test
    fun aRepeatingEventMovesOnToItsCurrentOrNextRun() {
        val start = at("2026-11-02T18:00:00Z")
        val weekly = event(start, hour, EventRepeat.Weekly)
        assertEquals(start + 7 * day to start + 7 * day + hour, occurrence(weekly, start + 7 * day + 30 * 60_000))
        assertEquals(start + 14 * day to start + 14 * day + hour, occurrence(weekly, start + 7 * day + hour))
        val daily = event(start, hour, EventRepeat.Daily)
        assertEquals(start + 40 * day to start + 40 * day + hour, occurrence(daily, start + 39 * day + 2 * hour))
    }

    @Test
    fun aMonthlyRunOnTheThirtyFirstFallsOnAShorterMonthsLastDay() {
        val monthly = event(at("2026-01-31T10:00:00Z"), hour, EventRepeat.Monthly)
        assertEquals(at("2026-02-28T10:00:00Z"), occurrence(monthly, at("2026-02-15T00:00:00Z"))?.first)
        assertEquals(at("2026-03-31T10:00:00Z"), occurrence(monthly, at("2026-03-01T00:00:00Z"))?.first)
        val yearly = event(at("2024-02-29T10:00:00Z"), hour, EventRepeat.Yearly)
        assertEquals(at("2025-02-28T10:00:00Z"), occurrence(yearly, at("2024-06-01T00:00:00Z"))?.first)
    }

    @Test
    fun anEventEndsAfterItStartsAndLastsAtMostAWeekOrADay() {
        assertTrue(validateEvent(draft(168 * hour)).isSuccess)
        assertEquals("an event ends after it starts and lasts at most 168 hours", validateEvent(draft(169 * hour)).exceptionOrNull()?.message)
        assertTrue(validateEvent(draft(0)).isFailure)
        assertEquals("an event ends after it starts and lasts at most 24 hours", validateEvent(draft(25 * hour, EventRepeat.Daily)).exceptionOrNull()?.message)
        assertTrue("a whole day crossing a clock change", validateEvent(draft(25 * hour, EventRepeat.Daily, allDay = true)).isSuccess)
        assertEquals("Game night", validateEvent(draft(hour, name = "  Game \n night ")).getOrNull()?.name)
        assertTrue(validateEvent(draft(hour, name = "   ")).isFailure)
    }

    @Test
    fun theListSaysLiveNextOrEnded() {
        val i18n = I18n.English
        val start = at("2026-11-20T18:00:00Z")
        val e = event(start, 2 * hour)
        assertEquals("20 November 2026 · 18:00", eventWhen(e, start to start + 2 * hour, start - day, utc, i18n))
        assertEquals("Happening now · until 20:00", eventWhen(e, start to start + 2 * hour, start, utc, i18n))
        assertEquals("Ended", eventWhen(e, null, start + day, utc, i18n))
        val midnight = at("2026-11-20T00:00:00Z")
        val allDay = event(midnight, 3 * day, allDay = true)
        assertEquals("All day · 20 November 2026 – 22 November 2026", eventWhen(allDay, midnight to midnight + 3 * day, midnight - day, utc, i18n))
        assertEquals("All day · 20 November 2026", eventWhen(allDay, midnight to midnight + day, midnight - day, utc, i18n))
        assertEquals("Happening now · all day", eventWhen(allDay, midnight to midnight + 3 * day, midnight + hour, utc, i18n))
    }

    @Test
    fun runsComeFirstByStartAndEndedOnesLast() {
        val now = at("2026-11-20T12:00:00Z")
        val past = event(now - 3 * day, hour).copy(id = "past")
        val later = event(now + 2 * day, hour).copy(id = "later")
        val soon = event(now + hour, hour).copy(id = "soon")
        assertEquals(listOf("soon", "later", "past"), eventOrder(listOf(past, later, soon), now).map { it.first.id })
    }

    @Test
    fun aHostIsNamedByItsKindAndAChannelIDoNotSeeIsNone() {
        val channels = listOf(
            Channel("v", "g", "Hangout", ChannelKind.Voice, null, 0),
            Channel("t", "g", "general", ChannelKind.Text, null, 1),
            Channel("d", "g", "Lobby", ChannelKind.Divider, null, 2),
        )
        assertEquals("🔊 Hangout", hostLabel(channels, "v"))
        assertEquals("# general", hostLabel(channels, "t"))
        assertNull(hostLabel(channels, "hidden"))
        assertEquals(listOf("v", "t"), eventHosts(channels, "g").map { it.id })
    }

    @Test
    fun aNewEventStartsOnTheNextWholeHourForAnHour() {
        val (start, end) = defaultSpan(at("2026-11-20T18:42:10Z"), utc)
        assertEquals(at("2026-11-20T19:00:00Z"), start)
        assertEquals(start + hour, end)
    }
}
