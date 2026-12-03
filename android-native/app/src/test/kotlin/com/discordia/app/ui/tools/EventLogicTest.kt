package com.discordia.app.ui.tools

import com.discordia.app.model.EventForm
import com.discordia.app.model.EventRepeat
import java.time.LocalDate
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Test

class EventLogicTest {
    private val sentinel = "media:" + "a".repeat(64) + ".png"
    private val form = EventForm(
        name = "Raid",
        description = "bring snacks",
        allDay = false,
        startDate = "2026-11-20",
        startHour = 20,
        startMinute = 30,
        endDate = "2026-11-21",
        endHour = 1,
        endMinute = 0,
        repeat = EventRepeat.Weekly,
        hostChannelId = "c1",
        cover = sentinel,
    )

    @Test
    fun aStartMovedPastTheEndTakesTheEndWithIt() {
        assertEquals("2026-11-25", withStartDate(form, LocalDate.of(2026, 11, 25)).endDate)
        val earlier = withStartDate(form, LocalDate.of(2026, 11, 19))
        assertEquals("2026-11-19", earlier.startDate)
        assertEquals("an end still after the start stays", "2026-11-21", earlier.endDate)
        assertEquals("2026-11-19", withStartDate(form.copy(endDate = ""), LocalDate.of(2026, 11, 19)).endDate)
    }

    @Test
    fun theFormSurvivesSavedStateExceptAPickedPicture() {
        assertEquals(form, unpackEventForm(packEventForm(form)))
        val unhosted = form.copy(hostChannelId = null, cover = null)
        assertEquals(unhosted, unpackEventForm(packEventForm(unhosted)))
        assertNull(unpackEventForm(packEventForm(form.copy(cover = "data:image/png;base64,AA==")))?.cover)
        assertNull(unpackEventForm(listOf("Raid")))
        assertNull(unpackEventForm(null))
    }
}
