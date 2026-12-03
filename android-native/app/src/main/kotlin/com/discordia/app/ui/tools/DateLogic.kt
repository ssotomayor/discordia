package com.discordia.app.ui.tools

import com.discordia.app.i18n.I18n
import com.discordia.app.i18n.StringKey
import java.time.LocalDate
import java.time.format.DateTimeFormatter
import java.time.format.DateTimeParseException

/** `date_picker.rs`: English month names, translated where shown. */
val MONTHS: List<StringKey> = listOf(
    "January", "February", "March", "April", "May", "June",
    "July", "August", "September", "October", "November", "December",
).map(::StringKey)

/** Monday first, whatever the locale: the grid is `month_grid`'s. */
val WEEKDAYS: List<StringKey> = listOf("Mo", "Tu", "We", "Th", "Fr", "Sa", "Su").map(::StringKey)

const val MINUTE_STEP = 5

/** An hour and minute of local time. */
data class TimeOfDay(val hour: Int, val minute: Int)

fun firstOf(date: LocalDate): LocalDate = date.withDayOfMonth(1)

fun shiftMonth(first: LocalDate, by: Int): LocalDate = first.plusMonths(by.toLong()).withDayOfMonth(1)

/** Six weeks from the Monday on or before the 1st, so every month fits the same grid. */
fun monthGrid(first: LocalDate): List<LocalDate> {
    val start = first.minusDays((first.dayOfWeek.value - 1).toLong())
    return List(42) { start.plusDays(it.toLong()) }
}

/** Day, month, year in the order the language writes them. */
fun shownDate(date: LocalDate, i18n: I18n): String =
    i18n.t("{0} {1} {2}", date.dayOfMonth.toString(), i18n.t(MONTHS[date.monthValue - 1]), date.year.toString())

fun shownMonth(first: LocalDate, i18n: I18n): String =
    i18n.t("{0} {1}", i18n.t(MONTHS[first.monthValue - 1]), first.year.toString())

fun twoDigits(value: Int): String = value.toString().padStart(2, '0')

fun shownTime(time: TimeOfDay): String = twoDigits(time.hour) + ":" + twoDigits(time.minute)

/** The minute column: every [MINUTE_STEP], so a time off the step shows no choice. */
val MINUTES: List<Int> = (0 until 60 step MINUTE_STEP).toList()

/** A day as the core's forms spell it, `YYYY-MM-DD`. */
fun isoDate(date: LocalDate): String = date.format(DateTimeFormatter.ISO_LOCAL_DATE)

/** Null for an empty field or anything not spelled `YYYY-MM-DD`. */
fun parseIsoDate(text: String): LocalDate? = try {
    LocalDate.parse(text, DateTimeFormatter.ISO_LOCAL_DATE)
} catch (error: DateTimeParseException) {
    null
}
