package com.discordia.app.ui.tools

import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Icon
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableLongStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.semantics.LiveRegionMode
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.liveRegion
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.em
import androidx.compose.ui.unit.sp
import com.discordia.app.i18n.LocalI18n
import com.discordia.app.i18n.t
import com.discordia.app.media.PictureSource
import com.discordia.app.model.Channel
import com.discordia.app.model.CroppedImage
import com.discordia.app.model.EventDraft
import com.discordia.app.model.EventRepeat
import com.discordia.app.model.GuildEvent
import com.discordia.app.model.GuildEvents
import com.discordia.app.theme.Ember
import com.discordia.app.ui.components.DxIcons
import com.discordia.app.ui.components.IconAction
import com.discordia.app.ui.components.ModalButton
import com.discordia.app.ui.components.ModalCard
import com.discordia.app.ui.components.ModalFooter
import com.discordia.app.ui.components.ModalHeading
import com.discordia.app.ui.components.Picture
import com.discordia.app.ui.components.TouchTarget
import com.discordia.app.ui.settings.CheckRow
import com.discordia.app.ui.settings.SelectField
import java.time.LocalDate
import java.time.ZoneId
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch

/** `use_clock`: now, again every 30 s, so live state changes without a message. */
@Composable
fun rememberClock(): Long {
    var now by remember { mutableLongStateOf(System.currentTimeMillis()) }
    LaunchedEffect(Unit) {
        while (true) {
            delay(30_000)
            now = System.currentTimeMillis()
        }
    }
    return now
}

/** `EventsButton`: a pulsing dot while one is live, and how many have a run to come. */
@Composable
fun EventsButton(events: GuildEvents, onOpen: () -> Unit) {
    if (!events.available) return
    val colors = Ember.colors
    val now = rememberClock()
    val upcoming = events.events.count { occurrence(it, now) != null }
    val live = events.events.any { isLive(it, now) }
    val label = t("This community's events")
    val shape = RoundedCornerShape(8.dp)
    Box(
        Modifier
            .heightIn(min = TouchTarget)
            .clickable(role = Role.Button, onClickLabel = label, onClick = onOpen)
            .padding(horizontal = 2.dp),
        contentAlignment = Alignment.Center,
    ) {
        Row(
            Modifier
                .height(32.dp)
                .clip(shape)
                .background(colors.panel2)
                .border(1.dp, colors.border, shape)
                .padding(horizontal = 8.dp),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(6.dp),
        ) {
            if (live) Box(Modifier.size(8.dp).clip(CircleShape).background(colors.accent))
            Icon(DxIcons.Calendar, contentDescription = null, tint = colors.textMuted, modifier = Modifier.size(14.dp))
            Text(t("Events"), color = colors.textMuted, fontSize = 11.sp)
            if (upcoming > 0) {
                Text(
                    upcoming.toString(),
                    color = colors.accent,
                    fontSize = 10.sp,
                    modifier = Modifier
                        .clip(RoundedCornerShape(6.dp))
                        .background(colors.accentSoft)
                        .padding(horizontal = 6.dp, vertical = 2.dp),
                )
            }
        }
    }
}

/** A start notice: the server posts it, each client says it in its own language. */
@Composable
fun EventNoticeCard(name: String, host: String?) {
    val colors = Ember.colors
    val shape = RoundedCornerShape(8.dp)
    Row(
        Modifier
            .padding(top = 4.dp)
            .widthIn(max = 448.dp)
            .fillMaxWidth()
            .clip(shape)
            .background(colors.accentSoft)
            .border(1.dp, colors.accent, shape)
            .padding(horizontal = 12.dp, vertical = 8.dp),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(12.dp),
    ) {
        Icon(DxIcons.Calendar, contentDescription = null, tint = colors.accent, modifier = Modifier.size(20.dp))
        Column {
            Text(t("Event starting now").uppercase(), color = colors.accent, fontSize = 11.sp, letterSpacing = 0.05.em)
            Text(name, color = colors.text, fontSize = 14.sp, fontWeight = FontWeight.SemiBold)
            host?.let { Text(it, color = colors.textMuted, fontSize = 11.sp) }
        }
    }
}

/** What the events dialog asks of the page. */
class EventActions(
    val onPane: (EventPane) -> Unit,
    val onSave: (eventId: String?, draft: EventDraft) -> Unit,
    val onDelete: (eventId: String) -> Unit,
    val pickCover: suspend () -> Result<CroppedImage>?,
    val onClose: () -> Unit,
)

/** `EventsPanel`: the list, or the form for a new or an existing event. */
@Composable
fun EventsDialog(events: GuildEvents, channels: List<Channel>, pane: EventPane, actions: EventActions) {
    val colors = Ember.colors
    val editing = (pane as? EventPane.Edit)?.let { edit -> events.events.firstOrNull { it.id == edit.eventId } }
    val shown = if (pane is EventPane.Edit && editing == null) EventPane.Listing else pane
    ModalCard(onDismiss = actions.onClose, maxWidth = 480.dp) {
        val title = when (shown) {
            EventPane.Listing -> t("Events")
            EventPane.New -> t("New event")
            is EventPane.Edit -> t("Edit event")
        }
        ModalHeading(title, color = colors.text) {
            IconAction(DxIcons.Close, t("Close"), onClick = actions.onClose, tint = colors.textDim, iconSize = 16.dp)
        }
        when (shown) {
            EventPane.Listing -> EventList(events, channels, actions)
            EventPane.New, is EventPane.Edit -> {
                val guildId = events.guildId ?: return@ModalCard
                EventForm(guildId, editing, channels, actions)
            }
        }
    }
}

@OptIn(ExperimentalLayoutApi::class)
@Composable
private fun ColumnScope.EventList(events: GuildEvents, channels: List<Channel>, actions: EventActions) {
    val colors = Ember.colors
    val i18n = LocalI18n.current
    val zone = remember { ZoneId.systemDefault() }
    val now = rememberClock()
    var confirmDelete by rememberSaveable { mutableStateOf<String?>(null) }
    val rows = remember(events.events, now) { eventOrder(events.events, now) }
    Column(
        Modifier
            .weight(1f, fill = false)
            .verticalScroll(rememberScrollState())
            .padding(horizontal = 16.dp, vertical = 12.dp),
        verticalArrangement = Arrangement.spacedBy(12.dp),
    ) {
        if (rows.isEmpty()) {
            Text(
                t("No events scheduled."),
                color = colors.textDim,
                fontSize = 12.sp,
                modifier = Modifier.fillMaxWidth().padding(vertical = 24.dp),
                textAlign = TextAlign.Center,
            )
        }
        for ((event, run) in rows) {
            val live = run != null && run.first <= now
            val shape = RoundedCornerShape(8.dp)
            Column(Modifier.fillMaxWidth().clip(shape).background(colors.panel2).border(1.dp, colors.border, shape)) {
                event.cover?.let { cover ->
                    Picture(PictureSource.of(cover), null, Modifier.fillMaxWidth().height(96.dp), contentScale = ContentScale.Crop)
                }
                Column(Modifier.padding(horizontal = 12.dp, vertical = 10.dp), verticalArrangement = Arrangement.spacedBy(4.dp)) {
                    Text(event.name, color = colors.text, fontSize = 14.sp, fontWeight = FontWeight.SemiBold, modifier = Modifier.semantics { heading() })
                    Text(
                        eventWhen(event, run, now, zone, i18n),
                        color = if (live) colors.accent else colors.textMuted,
                        fontSize = 11.sp,
                        fontWeight = if (live) FontWeight.Medium else FontWeight.Normal,
                    )
                    val details = listOfNotNull(
                        event.repeat.takeIf { it != EventRepeat.Never }?.let { i18n.t(repeatLabel(it)) },
                        hostLabel(channels, event.channelId),
                    )
                    if (details.isNotEmpty()) {
                        FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                            for (detail in details) Text(detail, color = colors.textDim, fontSize = 10.5.sp)
                        }
                    }
                    if (event.description.isNotEmpty()) Text(event.description, color = colors.textMuted, fontSize = 12.sp)
                    if (events.canManage) {
                        Row(
                            Modifier.fillMaxWidth().padding(top = 4.dp),
                            verticalAlignment = Alignment.CenterVertically,
                            horizontalArrangement = Arrangement.spacedBy(8.dp, Alignment.End),
                        ) {
                            if (confirmDelete == event.id) {
                                Text(t("Delete this event?"), color = colors.danger, fontSize = 11.sp, modifier = Modifier.weight(1f))
                                SecondaryAction(t("Cancel"), { confirmDelete = null })
                                SecondaryAction(t("Delete"), {
                                    actions.onDelete(event.id)
                                    confirmDelete = null
                                }, color = colors.danger, border = colors.danger)
                            } else {
                                SecondaryAction(t("Delete"), { confirmDelete = event.id })
                                SecondaryAction(t("Edit"), { actions.onPane(EventPane.Edit(event.id)) })
                            }
                        }
                    }
                }
            }
        }
    }
    if (events.canManage) {
        ModalFooter {
            ModalButton(t("New event"), colors.accent, outlined = true, uppercase = false) { actions.onPane(EventPane.New) }
        }
    }
}

/** `EventForm`: local dates and times, turned into instants with this device's zone. */
@Composable
private fun ColumnScope.EventForm(guildId: String, event: GuildEvent?, channels: List<Channel>, actions: EventActions) {
    val colors = Ember.colors
    val i18n = LocalI18n.current
    val zone = remember { ZoneId.systemDefault() }
    val scope = rememberCoroutineScope()
    val key = event?.id
    val (startDefault, endDefault) = remember(key) { event?.let { it.startsAtMillis to it.endsAtMillis } ?: defaultSpan(System.currentTimeMillis(), zone) }
    var name by rememberSaveable(key) { mutableStateOf(event?.name.orEmpty()) }
    var description by rememberSaveable(key) { mutableStateOf(event?.description.orEmpty()) }
    var allDay by rememberSaveable(key) { mutableStateOf(event?.allDay == true) }
    var startDay by rememberSaveable(key) { mutableLongStateOf(localDate(startDefault, zone).toEpochDay()) }
    var startMinutes by rememberSaveable(key) { mutableIntStateOf(localTime(startDefault, zone).let { it.hour * 60 + it.minute }) }
    var endDay by rememberSaveable(key) {
        mutableLongStateOf((if (event?.allDay == true) lastDay(endDefault, zone) else localDate(endDefault, zone)).toEpochDay())
    }
    var endMinutes by rememberSaveable(key) { mutableIntStateOf(localTime(endDefault, zone).let { it.hour * 60 + it.minute }) }
    var repeat by rememberSaveable(key) { mutableStateOf(event?.repeat ?: EventRepeat.Never) }
    var host by rememberSaveable(key) { mutableStateOf(event?.channelId) }
    var cover by rememberSaveable(key) { mutableStateOf(event?.cover) }
    var error by rememberSaveable(key) { mutableStateOf<String?>(null) }
    val startDate = LocalDate.ofEpochDay(startDay)
    val endDate = LocalDate.ofEpochDay(endDay)
    val startTime = TimeOfDay(startMinutes / 60, startMinutes % 60)
    val endTime = TimeOfDay(endMinutes / 60, endMinutes % 60)
    val hosts = remember(channels, guildId) { eventHosts(channels, guildId) }

    val save: () -> Unit = save@{
        val span = if (allDay) {
            daySpan(startDate, endDate, zone)
        } else {
            val start = localInstant(startDate, startTime, zone)
            val end = localInstant(endDate, endTime, zone)
            if (start != null && end != null) start to end else null
        }
        if (span == null) {
            error = "Pick a start and an end time."
            return@save
        }
        validateEvent(EventDraft(name, description, span.first, span.second, host, repeat, cover, allDay))
            .onSuccess {
                actions.onSave(event?.id, it)
                actions.onPane(EventPane.Listing)
            }
            .onFailure { error = it.message }
    }

    Column(
        Modifier
            .weight(1f, fill = false)
            .verticalScroll(rememberScrollState())
            .padding(horizontal = 16.dp, vertical = 12.dp),
        verticalArrangement = Arrangement.spacedBy(12.dp),
    ) {
        ToolField(name, { name = it; error = null }, t("Event name"), maxChars = EVENT_NAME_CHARS)
        ToolField(description, { description = it }, t("What's happening? (optional)"), maxChars = EVENT_DESCRIPTION_CHARS, singleLine = false, minLines = 3)
        HintlessCheck(allDay, t("All day")) {
            allDay = it
            error = null
        }
        When(t("Starts"), allDay, startDate, startTime, min = null, onDate = { date ->
            startDay = date.toEpochDay()
            if (endDate < date) endDay = date.toEpochDay()
            error = null
        }) {
            startMinutes = it.hour * 60 + it.minute
            error = null
        }
        When(t("Ends"), allDay, endDate, endTime, min = startDate, onDate = { date ->
            endDay = date.toEpochDay()
            error = null
        }) {
            endMinutes = it.hour * 60 + it.minute
            error = null
        }
        LabelledSelect(
            t("Repeats"),
            i18n.t(repeatLabel(repeat)),
            REPEATS.map { (value, label) -> value to i18n.t(label) },
        ) { repeat = it }
        LabelledSelect(
            t("Where"),
            hostLabel(channels, host) ?: t("No channel"),
            listOf<Pair<String?, String>>(null to t("No channel")) + hosts.map { it.id to (hostLabel(channels, it.id) ?: it.name) },
        ) { host = it }
        Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            cover?.let { picked ->
                val source = PictureSource.of(picked) ?: PictureSource.Local(picked)
                Picture(source, null, Modifier.width(64.dp).height(40.dp).clip(RoundedCornerShape(4.dp)), contentScale = ContentScale.Crop)
            }
            SecondaryAction(t("Cover image…"), {
                scope.launch {
                    actions.pickCover()
                        ?.onSuccess {
                            cover = it.path
                            error = null
                        }
                        ?.onFailure { error = it.message }
                }
            })
            if (cover != null) SecondaryAction(t("Remove"), { cover = null })
        }
        error?.let {
            Text(i18n.message(it), color = colors.danger, fontSize = 11.sp, modifier = Modifier.semantics { liveRegion = LiveRegionMode.Assertive })
        }
    }
    ModalFooter {
        ModalButton(t("Cancel"), colors.textMuted, outlined = false) { actions.onPane(EventPane.Listing) }
        ModalButton(t("Save event"), colors.accent, outlined = true, uppercase = false) { save() }
    }
}

/** A start or an end: the day, and its time unless the event is all day. */
@Composable
private fun When(
    label: String,
    allDay: Boolean,
    date: LocalDate,
    time: TimeOfDay,
    min: LocalDate?,
    onDate: (LocalDate) -> Unit,
    onTime: (TimeOfDay) -> Unit,
) {
    Column(verticalArrangement = Arrangement.spacedBy(4.dp)) {
        Text(label, color = Ember.colors.textMuted, fontSize = 11.sp)
        Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            Box(Modifier.weight(1f)) { DateField(date, label, onDate, min) }
            if (!allDay) Box(Modifier.width(112.dp)) { TimeField(time, label, onTime) }
        }
    }
}

@Composable
private fun <T> LabelledSelect(label: String, current: String, options: List<Pair<T, String>>, onPick: (T) -> Unit) {
    Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(8.dp)) {
        Text(label, color = Ember.colors.text, fontSize = 12.sp, modifier = Modifier.weight(1f))
        SelectField(label, current, options, onPick, Modifier.weight(1.5f))
    }
}

@Composable
private fun HintlessCheck(checked: Boolean, label: String, onChange: (Boolean) -> Unit) {
    CheckRow(label, checked, onChange, size = 12f)
}
