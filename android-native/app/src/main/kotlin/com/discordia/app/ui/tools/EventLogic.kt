package com.discordia.app.ui.tools

import com.discordia.app.model.EventForm
import com.discordia.app.model.EventRepeat
import java.time.LocalDate

/** A start moved past the end takes the end with it. */
fun withStartDate(form: EventForm, date: LocalDate): EventForm {
    val start = isoDate(date)
    val end = parseIsoDate(form.endDate)
    return form.copy(startDate = start, endDate = if (end == null || end < date) start else form.endDate)
}

/** The form as saved state holds it. */
fun packEventForm(form: EventForm): ArrayList<String> = arrayListOf(
    form.name,
    form.description,
    form.allDay.toString(),
    form.startDate,
    form.startHour.toString(),
    form.startMinute.toString(),
    form.endDate,
    form.endHour.toString(),
    form.endMinute.toString(),
    form.repeat.name,
    form.hostChannelId.orEmpty(),
    // A picked cover's `data:` URL can outgrow what a saved-state bundle may carry.
    form.cover?.takeIf { !it.startsWith("data:") }.orEmpty(),
)

fun unpackEventForm(packed: List<String>?): EventForm? {
    val f = packed?.takeIf { it.size == 12 } ?: return null
    return EventForm(
        name = f[0],
        description = f[1],
        allDay = f[2].toBoolean(),
        startDate = f[3],
        startHour = f[4].toIntOrNull() ?: return null,
        startMinute = f[5].toIntOrNull() ?: return null,
        endDate = f[6],
        endHour = f[7].toIntOrNull() ?: return null,
        endMinute = f[8].toIntOrNull() ?: return null,
        repeat = EventRepeat.entries.firstOrNull { it.name == f[9] } ?: return null,
        hostChannelId = f[10].ifEmpty { null },
        cover = f[11].ifEmpty { null },
    )
}
