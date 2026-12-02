package com.discordia.app.ui.tools

import com.discordia.app.i18n.I18n
import com.discordia.app.i18n.StringKey
import com.discordia.app.model.Channel
import com.discordia.app.model.ChannelKind
import com.discordia.app.model.EventDraft
import com.discordia.app.model.EventRepeat
import com.discordia.app.model.GuildEvent
import java.time.Instant
import java.time.LocalDate
import java.time.LocalDateTime
import java.time.ZoneId
import java.time.ZoneOffset

const val EVENT_NAME_CHARS = 100
const val EVENT_DESCRIPTION_CHARS = 1000

/** The live badge's room beside the community name. */
const val LIVE_NAME_CHARS = 24

private const val HOUR_MILLIS = 3_600_000L
private const val DAY_MILLIS = 86_400_000L
private const val EVENT_MAX_HOURS = 7 * 24L

val REPEATS: List<Pair<EventRepeat, StringKey>> = listOf(
    EventRepeat.Never to StringKey("Does not repeat"),
    EventRepeat.Daily to StringKey("Every day"),
    EventRepeat.Weekly to StringKey("Every week"),
    EventRepeat.Monthly to StringKey("Every month"),
    EventRepeat.Yearly to StringKey("Every year"),
)

fun repeatLabel(repeat: EventRepeat): StringKey = REPEATS.first { it.first == repeat }.second

/** `GuildEvent::run_start`: months as chrono adds them, clamped to the month's last day. */
private fun runStart(event: GuildEvent, n: Long): Long? = when (event.repeat) {
    EventRepeat.Never -> if (n == 0L) event.startsAtMillis else null
    EventRepeat.Daily -> event.startsAtMillis + n * DAY_MILLIS
    EventRepeat.Weekly -> event.startsAtMillis + n * 7 * DAY_MILLIS
    EventRepeat.Monthly -> plusMonths(event.startsAtMillis, n)
    EventRepeat.Yearly -> plusMonths(event.startsAtMillis, n * 12)
}

private fun plusMonths(atMillis: Long, months: Long): Long =
    Instant.ofEpochMilli(atMillis).atZone(ZoneOffset.UTC).plusMonths(months).toInstant().toEpochMilli()

/** `GuildEvent::occurrence`: the run happening at [nowMillis], else the next; none once a one-off is over. */
fun occurrence(event: GuildEvent, nowMillis: Long): Pair<Long, Long>? {
    val length = event.endsAtMillis - event.startsAtMillis
    val days = (nowMillis - event.endsAtMillis) / DAY_MILLIS
    var n = when (event.repeat) {
        EventRepeat.Never -> 0L
        EventRepeat.Daily -> days
        EventRepeat.Weekly -> days / 7
        EventRepeat.Monthly -> days / 31
        EventRepeat.Yearly -> days / 366
    }.coerceAtLeast(0)
    while (true) {
        val start = runStart(event, n) ?: return null
        if (nowMillis < start + length) return start to start + length
        n += 1
    }
}

fun isLive(event: GuildEvent, nowMillis: Long): Boolean =
    occurrence(event, nowMillis)?.let { (start, end) -> start <= nowMillis && nowMillis < end } == true

/** `EventDraft::validated`: trimmed, or why it cannot be saved, in the core's English. */
fun validateEvent(draft: EventDraft): Result<EventDraft> {
    val name = foldWhitespace(draft.name)
    val description = draft.description.trim()
    if (name.isEmpty() || charCount(name) > EVENT_NAME_CHARS) {
        return Result.failure(IllegalArgumentException("an event name is 1..=$EVENT_NAME_CHARS characters"))
    }
    if (charCount(description) > EVENT_DESCRIPTION_CHARS) {
        return Result.failure(IllegalArgumentException("an event description is at most $EVENT_DESCRIPTION_CHARS characters"))
    }
    val length = draft.endsAtMillis - draft.startsAtMillis
    // A whole day crossing a clock change is 25 hours long.
    val slack = if (draft.allDay) HOUR_MILLIS else 0L
    val cap = if (draft.repeat == EventRepeat.Daily) 24 * HOUR_MILLIS + slack else EVENT_MAX_HOURS * HOUR_MILLIS
    if (length <= 0 || length > cap) {
        return Result.failure(IllegalArgumentException("an event ends after it starts and lasts at most ${cap / HOUR_MILLIS} hours"))
    }
    return Result.success(draft.copy(name = name, description = description))
}

fun localDate(atMillis: Long, zone: ZoneId): LocalDate = Instant.ofEpochMilli(atMillis).atZone(zone).toLocalDate()

fun localTime(atMillis: Long, zone: ZoneId): TimeOfDay {
    val at = Instant.ofEpochMilli(atMillis).atZone(zone)
    return TimeOfDay(at.hour, at.minute)
}

/** `local_instant`: a time the clock skips is none, one it repeats is its earlier instant. */
fun localInstant(date: LocalDate, time: TimeOfDay, zone: ZoneId): Long? {
    if (time.hour !in 0..23 || time.minute !in 0..59) return null
    val local = LocalDateTime.of(date, java.time.LocalTime.of(time.hour, time.minute))
    val offset = zone.rules.getValidOffsets(local).firstOrNull() ?: return null
    return local.toInstant(offset).toEpochMilli()
}

/** An all-day span: local midnight of its first day to that of the day after its last. */
fun daySpan(first: LocalDate, last: LocalDate, zone: ZoneId): Pair<Long, Long>? {
    val start = localInstant(first, TimeOfDay(0, 0), zone) ?: return null
    val end = localInstant(last.plusDays(1), TimeOfDay(0, 0), zone) ?: return null
    return start to end
}

/** The last day an all-day event covers: its end is the next day's midnight. */
fun lastDay(endsAtMillis: Long, zone: ZoneId): LocalDate = localDate(endsAtMillis - 1000, zone)

/** `EventForm`'s new event: the next whole hour, for an hour. */
fun defaultSpan(nowMillis: Long, zone: ZoneId): Pair<Long, Long> {
    val start = Instant.ofEpochMilli(nowMillis).atZone(zone).plusHours(1).withMinute(0).withSecond(0).withNano(0)
    val startMillis = start.toInstant().toEpochMilli()
    return startMillis to startMillis + HOUR_MILLIS
}

/** `shortened`: at most [chars] characters, the last of them an ellipsis. */
fun shortened(text: String, chars: Int): String {
    if (charCount(text) <= chars) return text
    val end = text.offsetByCodePoints(0, (chars - 1).coerceAtLeast(0))
    return text.substring(0, end).trimEnd() + "…"
}

/** The list's order: current or next run first by its start, ended ones last by their first start. */
fun eventOrder(events: List<GuildEvent>, nowMillis: Long): List<Pair<GuildEvent, Pair<Long, Long>?>> =
    events.map { it to occurrence(it, nowMillis) }
        .sortedWith(compareBy({ it.second == null }, { it.second?.first ?: it.first.startsAtMillis }))

/** What the list says about when: live, the next run, or ended. */
fun eventWhen(event: GuildEvent, run: Pair<Long, Long>?, nowMillis: Long, zone: ZoneId, i18n: I18n): String {
    if (run == null) return i18n.t("Ended")
    val (start, end) = run
    if (start <= nowMillis) {
        return if (event.allDay) i18n.t("Happening now · all day") else i18n.t("Happening now · until {0}", shownTime(localTime(end, zone)))
    }
    val first = localDate(start, zone)
    if (!event.allDay) return shownDate(first, i18n) + " · " + shownTime(localTime(start, zone))
    val last = lastDay(end, zone)
    val days = if (last > first) shownDate(first, i18n) + " – " + shownDate(last, i18n) else shownDate(first, i18n)
    return i18n.t("All day · {0}", days)
}

/** `host_label`; null when the channel is not one I can see. */
fun hostLabel(channels: List<Channel>, channelId: String?): String? {
    val channel = channels.firstOrNull { it.id == channelId } ?: return null
    return if (channel.kind == ChannelKind.Voice) "🔊 ${channel.name}" else "# ${channel.name}"
}

/** The form's Where: the guild's text and voice channels, in list order. */
fun eventHosts(channels: List<Channel>, guildId: String): List<Channel> =
    channels.filter { it.guildId == guildId && (it.kind == ChannelKind.Text || it.kind == ChannelKind.Voice) }
