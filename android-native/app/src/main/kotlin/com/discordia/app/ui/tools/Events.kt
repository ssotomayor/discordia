package com.discordia.app.ui.tools

import androidx.compose.ui.semantics.contentDescription
import androidx.compose.foundation.layout.sizeIn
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
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.saveable.Saver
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
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import com.discordia.app.core.Core
import com.discordia.app.i18n.LocalI18n
import com.discordia.app.i18n.t
import com.discordia.app.media.PictureSource
import com.discordia.app.model.EventForm
import com.discordia.app.model.EventFormChoices
import com.discordia.app.model.EventList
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
import kotlinx.coroutines.launch

/** The header's button for [guildId]'s events. */
@Composable
fun GuildEventsButton(core: Core, guildId: String, onOpen: () -> Unit) {
    val events by remember(core, guildId) { core.guildEvents(guildId) }.collectAsStateWithLifecycle()
    EventsButton(events, onOpen)
}

/** `EventsButton`: a chip with a dot while one is live, and how many have a run to come. */
@Composable
fun EventsButton(events: EventList, onOpen: () -> Unit) {
    if (!events.enabled) return
    val colors = Ember.colors
    val upcoming = events.upcoming
    val live = events.live
    val label = t("This community's events")
    val busy = live || upcoming > 0
    Box(
        Modifier
            .sizeIn(minWidth = TouchTarget, minHeight = TouchTarget)
            .clip(CircleShape)
            .clickable(role = Role.Button, onClickLabel = label, onClick = onOpen)
            .semantics(mergeDescendants = true) { contentDescription = if (upcoming > 0) "$label: $upcoming" else label },
        contentAlignment = Alignment.Center,
    ) {
        Row(
            Modifier
                .heightIn(min = 36.dp)
                .clip(CircleShape)
                .then(if (busy) Modifier.background(colors.accentSoft) else Modifier)
                .padding(horizontal = 10.dp),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(5.dp),
        ) {
            if (live) Box(Modifier.size(7.dp).clip(CircleShape).background(colors.accent))
            Icon(DxIcons.Calendar, contentDescription = null, tint = if (busy) colors.accentStrong else colors.textMuted, modifier = Modifier.size(18.dp))
            if (upcoming > 0) Text(upcoming.toString(), color = colors.accentStrong, fontSize = 12.sp, fontWeight = FontWeight.SemiBold)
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
    val loadForm: suspend (eventId: String?) -> Result<EventFormChoices>,
    val onSave: suspend (eventId: String?, form: EventForm) -> Result<Unit>,
    val onDelete: (eventId: String) -> Unit,
    /** The cover's `data:` URL; null when the person cancelled. */
    val pickCover: suspend () -> Result<String>?,
    val onClose: () -> Unit,
)

/** `EventsPanel`: the list, or the form for a new or an existing event. */
@Composable
fun EventsDialog(events: EventList, pane: EventPane, actions: EventActions) {
    val colors = Ember.colors
    val missing = pane is EventPane.Edit && events.events.none { it.id == pane.eventId }
    val shown = if (missing) EventPane.Listing else pane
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
            EventPane.Listing -> EventListing(events, actions)
            EventPane.New -> EventFormPane(null, actions)
            is EventPane.Edit -> EventFormPane(shown.eventId, actions)
        }
    }
}

@OptIn(ExperimentalLayoutApi::class)
@Composable
private fun ColumnScope.EventListing(events: EventList, actions: EventActions) {
    val colors = Ember.colors
    var confirmDelete by rememberSaveable { mutableStateOf<String?>(null) }
    Column(
        Modifier
            .weight(1f, fill = false)
            .verticalScroll(rememberScrollState())
            .padding(horizontal = 16.dp, vertical = 12.dp),
        verticalArrangement = Arrangement.spacedBy(12.dp),
    ) {
        if (events.events.isEmpty()) {
            Text(
                t("No events scheduled."),
                color = colors.textDim,
                fontSize = 12.sp,
                modifier = Modifier.fillMaxWidth().padding(vertical = 24.dp),
                textAlign = TextAlign.Center,
            )
        }
        for (event in events.events) {
            val live = event.live
            val shape = RoundedCornerShape(8.dp)
            Column(Modifier.fillMaxWidth().clip(shape).background(colors.panel2).border(1.dp, colors.border, shape)) {
                remember(event.cover) { PictureSource.of(event.cover) }?.let { cover ->
                    Picture(cover, null, Modifier.fillMaxWidth().height(96.dp), contentScale = ContentScale.Crop)
                }
                Column(Modifier.padding(horizontal = 12.dp, vertical = 10.dp), verticalArrangement = Arrangement.spacedBy(4.dp)) {
                    Text(event.name, color = colors.text, fontSize = 14.sp, fontWeight = FontWeight.SemiBold, modifier = Modifier.semantics { heading() })
                    Text(
                        event.whenText,
                        color = if (live) colors.accent else colors.textMuted,
                        fontSize = 11.sp,
                        fontWeight = if (live) FontWeight.Medium else FontWeight.Normal,
                    )
                    val details = listOfNotNull(event.repeatLabel, event.hostLabel)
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

private val EventFormSaver = Saver<EventForm?, ArrayList<String>>(
    save = { form -> form?.let(::packEventForm) },
    restore = { packed -> unpackEventForm(packed) },
)

/** `EventForm`: the core's form in local time; Save is its check, and its refusal is shown here. */
@Composable
private fun ColumnScope.EventFormPane(eventId: String?, actions: EventActions) {
    val colors = Ember.colors
    val i18n = LocalI18n.current
    val scope = rememberCoroutineScope()
    val target = eventId.orEmpty()
    var choices by remember(target) { mutableStateOf<EventFormChoices?>(null) }
    var form by rememberSaveable(target, stateSaver = EventFormSaver) { mutableStateOf<EventForm?>(null) }
    var error by rememberSaveable(target) { mutableStateOf<String?>(null) }
    var saving by remember(target) { mutableStateOf(false) }
    LaunchedEffect(target) {
        actions.loadForm(eventId)
            .onSuccess { loaded ->
                choices = loaded
                if (form == null) form = loaded.form
            }
            .onFailure { error = it.message ?: it.toString() }
    }
    val update: (EventForm) -> Unit = { next ->
        form = next
        error = null
    }
    val save: () -> Unit = save@{
        val draft = form ?: return@save
        if (saving) return@save
        saving = true
        scope.launch {
            actions.onSave(eventId, draft)
                .onSuccess { actions.onPane(EventPane.Listing) }
                .onFailure { error = it.message ?: it.toString() }
            saving = false
        }
    }

    Column(
        Modifier
            .weight(1f, fill = false)
            .verticalScroll(rememberScrollState())
            .padding(horizontal = 16.dp, vertical = 12.dp),
        verticalArrangement = Arrangement.spacedBy(12.dp),
    ) {
        val f = form
        val c = choices
        if (f == null || c == null) {
            if (error == null) Text(t("Loading…"), color = colors.textDim, fontSize = 12.sp)
        } else {
            val startDate = parseIsoDate(f.startDate) ?: LocalDate.now()
            val endDate = parseIsoDate(f.endDate) ?: startDate
            ToolField(f.name, { update(f.copy(name = it)) }, t("Event name"), maxChars = c.nameChars)
            ToolField(
                f.description,
                { update(f.copy(description = it)) },
                t("What's happening? (optional)"),
                maxChars = c.descriptionChars,
                singleLine = false,
                minLines = 3,
            )
            HintlessCheck(f.allDay, t("All day")) { update(f.copy(allDay = it)) }
            When(
                if (f.allDay) t("Date") else t("Starts"),
                f.allDay,
                startDate,
                TimeOfDay(f.startHour, f.startMinute),
                min = null,
                onDate = { update(withStartDate(f, it)) },
            ) { update(f.copy(startHour = it.hour, startMinute = it.minute)) }
            if (!f.allDay) {
                When(
                    t("Ends"),
                    false,
                    endDate,
                    TimeOfDay(f.endHour, f.endMinute),
                    min = startDate,
                    onDate = { update(f.copy(endDate = isoDate(it))) },
                ) { update(f.copy(endHour = it.hour, endMinute = it.minute)) }
            }
            LabelledSelect(
                t("Repeats"),
                c.repeats.firstOrNull { it.repeat == f.repeat }?.label.orEmpty(),
                c.repeats.map { it.repeat to it.label },
            ) { update(f.copy(repeat = it)) }
            val noChannel = t("No channel")
            LabelledSelect(
                t("Where"),
                c.hosts.firstOrNull { it.channelId == f.hostChannelId }?.label ?: noChannel,
                listOf<Pair<String?, String>>(null to noChannel) + c.hosts.map { it.channelId to it.label },
            ) { update(f.copy(hostChannelId = it)) }
            Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                remember(f.cover) { PictureSource.of(f.cover) }?.let { source ->
                    Picture(source, null, Modifier.width(64.dp).height(40.dp).clip(RoundedCornerShape(4.dp)), contentScale = ContentScale.Crop)
                }
                SecondaryAction(t("Cover image…"), {
                    scope.launch {
                        actions.pickCover()
                            ?.onSuccess { url ->
                                form = form?.copy(cover = url)
                                error = null
                            }
                            ?.onFailure { error = it.message ?: it.toString() }
                    }
                })
                if (f.cover != null) SecondaryAction(t("Remove"), { update(f.copy(cover = null)) })
            }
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
