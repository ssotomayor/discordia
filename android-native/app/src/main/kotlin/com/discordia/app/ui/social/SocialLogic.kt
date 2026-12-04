package com.discordia.app.ui.social

import com.discordia.app.i18n.StringKey
import com.discordia.app.model.CallOutcome
import com.discordia.app.model.CallRecord
import com.discordia.app.model.DmLast
import com.discordia.app.model.DmRow
import java.time.Instant
import java.time.ZoneId
import java.time.format.DateTimeFormatter

/** `dms_by_recency`: newest message first, a conversation with none last, ties as they came. */
fun byRecency(rows: List<DmRow>): List<DmRow> =
    rows.sortedWith(compareByDescending<DmRow, Long?>(nullsFirst()) { it.last?.atMillis })

/** `Row::matches`: an empty box keeps everyone; otherwise the name or any part of the key. */
fun matchesFilter(row: DmRow, filter: String): Boolean {
    val needle = filter.trim().lowercase()
    if (needle.isEmpty()) return true
    return row.name.lowercase().contains(needle) || row.peerPubkey.lowercase().contains(needle)
}

/** `dm_unread_total`: what the Social button counts, inbox only. */
fun unreadTotal(inbox: List<DmRow>): Int = inbox.sumOf { it.unread }

/** `Record::label`. */
fun callLabel(record: CallRecord): StringKey = when (record.outcome) {
    CallOutcome.Started -> StringKey("Voice call")
    CallOutcome.Missed -> if (record.outgoing) StringKey("Voice call not answered") else StringKey("Missed voice call")
    CallOutcome.Failed -> StringKey("Voice call failed")
    CallOutcome.Busy -> StringKey("Voice call: busy")
    CallOutcome.Declined -> StringKey("Voice call declined")
    CallOutcome.Answered -> StringKey("Voice call answered")
}

/** A redial is offered for every entry but a call still ringing. */
fun offersCallBack(record: CallRecord): Boolean = record.outcome != CallOutcome.Started

/** The second line of a conversation in the list. */
sealed interface DmPreview {
    data class Call(val label: StringKey) : DmPreview
    data class Image(val mine: Boolean) : DmPreview
    data class Text(val body: String, val mine: Boolean) : DmPreview
}

fun previewOf(last: DmLast): DmPreview {
    last.call?.let { return DmPreview.Call(callLabel(it)) }
    return if (last.content.isBlank() && last.image) DmPreview.Image(last.mine) else DmPreview.Text(last.plain, last.mine)
}

private val CLOCK = DateTimeFormatter.ofPattern("HH:mm")

/** `%H:%M` on the local clock. */
fun clockTime(atMillis: Long, zone: ZoneId): String = CLOCK.format(Instant.ofEpochMilli(atMillis).atZone(zone))

/** A typed name is not a failed key; only something shaped like one earns the key's error. */
fun looksLikeKey(typed: String): Boolean =
    typed.startsWith("npub1") || (typed.length == 64 && typed.all { it in '0'..'9' || it in 'a'..'f' || it in 'A'..'F' })
