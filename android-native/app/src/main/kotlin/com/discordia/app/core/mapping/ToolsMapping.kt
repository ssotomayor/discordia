package com.discordia.app.core.mapping

import com.discordia.app.model.BotCommandRow
import com.discordia.app.model.BotCommands
import com.discordia.app.model.CommandChoice
import com.discordia.app.model.CommandDialog
import com.discordia.app.model.CommandField
import com.discordia.app.model.CommandFieldKind
import com.discordia.app.model.CommandInput
import com.discordia.app.model.CommandNoteRow
import com.discordia.app.model.CommandPerson
import com.discordia.app.model.EventForm
import com.discordia.app.model.EventFormChoices
import com.discordia.app.model.EventHost
import com.discordia.app.model.EventList
import com.discordia.app.model.EventRepeat
import com.discordia.app.model.EventRow
import com.discordia.app.model.FieldShownWhen
import com.discordia.app.model.FileLimits
import com.discordia.app.model.MessageJump
import com.discordia.app.model.Poll
import com.discordia.app.model.PollAnswer
import com.discordia.app.model.PollDuration
import com.discordia.app.model.PollRules
import com.discordia.app.model.RepeatChoice
import com.discordia.app.model.SavedGroup
import com.discordia.app.model.SavedMessage
import com.discordia.app.model.SavedMessages
import com.discordia.app.model.SearchQuery
import com.discordia.app.model.SearchResults
import com.discordia.app.ffi.BotCommandRow as FfiBotCommandRow
import com.discordia.app.ffi.BotCommands as FfiBotCommands
import com.discordia.app.ffi.CommandDialog as FfiCommandDialog
import com.discordia.app.ffi.CommandField as FfiCommandField
import com.discordia.app.ffi.CommandFieldKind as FfiCommandFieldKind
import com.discordia.app.ffi.CommandInput as FfiCommandInput
import com.discordia.app.ffi.CommandNoteRow as FfiCommandNoteRow
import com.discordia.app.ffi.CommandPerson as FfiCommandPerson
import com.discordia.app.ffi.EventForm as FfiEventForm
import com.discordia.app.ffi.EventFormChoices as FfiEventFormChoices
import com.discordia.app.ffi.EventList as FfiEventList
import com.discordia.app.ffi.EventRepeat as FfiEventRepeat
import com.discordia.app.ffi.EventRow as FfiEventRow
import com.discordia.app.ffi.FileLimits as FfiFileLimits
import com.discordia.app.ffi.MessageJump as FfiMessageJump
import com.discordia.app.ffi.PollCard as FfiPollCard
import com.discordia.app.ffi.PollRules as FfiPollRules
import com.discordia.app.ffi.SavedMessages as FfiSavedMessages
import com.discordia.app.ffi.SearchQuery as FfiSearchQuery
import com.discordia.app.ffi.SearchResults as FfiSearchResults

// Chat tools: `model/Tools.kt` mirrors these records field for field.

fun ffiSearchQuery(q: SearchQuery) = FfiSearchQuery(q.text, q.author, q.after, q.before, q.hasAttachment, q.pinnedOnly)

fun searchResults(r: FfiSearchResults) = SearchResults(r.rows.map(::messageRow), r.offset.toInt(), r.hasNewer, r.hasOlder)

fun fileLimits(l: FfiFileLimits) = FileLimits(
    filesKb = l.filesKb.toLong(),
    avatarsKb = l.avatarsKb.toLong(),
    stickersKb = l.stickersKb.toLong(),
    days = l.days.toInt(),
    maxFilesKb = l.maxFilesKb.toLong(),
    maxAvatarsKb = l.maxAvatarsKb.toLong(),
    maxStickersKb = l.maxStickersKb.toLong(),
    maxDays = l.maxDays.toInt(),
    canEdit = l.canEdit,
)

fun poll(p: FfiPollCard) = Poll(
    answers = p.answers.map { PollAnswer(it.text, it.count.toInt(), it.percent.toInt(), it.chosen, it.voters) },
    multiple = p.multiple,
    anonymous = p.anonymous,
    changeable = p.changeable,
    total = p.total.toInt(),
    open = p.open,
    locked = p.locked,
    canEnd = p.canEnd,
    status = p.status,
    finalNote = p.finalNote,
    closesAtMillis = p.closesAtMillis,
)

fun pollRules(r: FfiPollRules) = PollRules(
    questionChars = r.questionChars.toInt(),
    answerChars = r.answerChars.toInt(),
    minAnswers = r.minAnswers.toInt(),
    maxAnswers = r.maxAnswers.toInt(),
    durations = r.durations.map { PollDuration(it.index.toInt(), it.label, it.seconds?.toInt(), it.default) },
)

fun eventRepeat(r: FfiEventRepeat) = when (r) {
    FfiEventRepeat.NEVER -> EventRepeat.Never
    FfiEventRepeat.DAILY -> EventRepeat.Daily
    FfiEventRepeat.WEEKLY -> EventRepeat.Weekly
    FfiEventRepeat.MONTHLY -> EventRepeat.Monthly
    FfiEventRepeat.YEARLY -> EventRepeat.Yearly
}

fun ffiEventRepeat(r: EventRepeat) = when (r) {
    EventRepeat.Never -> FfiEventRepeat.NEVER
    EventRepeat.Daily -> FfiEventRepeat.DAILY
    EventRepeat.Weekly -> FfiEventRepeat.WEEKLY
    EventRepeat.Monthly -> FfiEventRepeat.MONTHLY
    EventRepeat.Yearly -> FfiEventRepeat.YEARLY
}

fun eventRow(e: FfiEventRow) = EventRow(
    id = e.id,
    name = e.name,
    description = e.description,
    whenText = e.`when`,
    live = e.live,
    upcoming = e.upcoming,
    repeat = eventRepeat(e.repeat),
    repeatLabel = e.repeatLabel,
    hostChannelId = e.hostChannelId,
    hostLabel = e.hostLabel,
    cover = e.cover,
    allDay = e.allDay,
    createdBy = e.createdBy,
)

fun eventList(l: FfiEventList) = EventList(l.enabled, l.canManage, l.events.map(::eventRow), l.upcoming.toInt(), l.live)

fun eventForm(f: FfiEventForm) = EventForm(
    name = f.name,
    description = f.description,
    allDay = f.allDay,
    startDate = f.startDate,
    startHour = f.startHour.toInt(),
    startMinute = f.startMinute.toInt(),
    endDate = f.endDate,
    endHour = f.endHour.toInt(),
    endMinute = f.endMinute.toInt(),
    repeat = eventRepeat(f.repeat),
    hostChannelId = f.hostChannelId,
    cover = f.cover,
)

fun ffiEventForm(f: EventForm) = FfiEventForm(
    name = f.name,
    description = f.description,
    allDay = f.allDay,
    startDate = f.startDate,
    startHour = f.startHour.coerceAtLeast(0).toUInt(),
    startMinute = f.startMinute.coerceAtLeast(0).toUInt(),
    endDate = f.endDate,
    endHour = f.endHour.coerceAtLeast(0).toUInt(),
    endMinute = f.endMinute.coerceAtLeast(0).toUInt(),
    repeat = ffiEventRepeat(f.repeat),
    hostChannelId = f.hostChannelId,
    cover = f.cover,
)

fun eventFormChoices(c: FfiEventFormChoices) = EventFormChoices(
    form = eventForm(c.form),
    hosts = c.hosts.map { EventHost(it.channelId, it.label) },
    repeats = c.repeats.map { RepeatChoice(eventRepeat(it.repeat), it.label) },
    coverLimitBytes = c.coverLimitBytes.toLong(),
    nameChars = c.nameChars.toInt(),
    descriptionChars = c.descriptionChars.toInt(),
)

fun savedMessages(s: FfiSavedMessages) = SavedMessages(
    loaded = s.loaded,
    busy = s.busy,
    error = s.error,
    groups = s.groups.map { g ->
        SavedGroup(
            key = g.key,
            label = g.label,
            count = g.count.toInt(),
            jumpChannelId = g.jumpChannelId,
            origin = g.origin,
            messages = g.messages.map { SavedMessage(it.id, it.authorPubkey, it.authorName, it.content, it.createdAtMillis, it.image, it.attachmentName) },
        )
    },
)

fun commandFieldKind(k: FfiCommandFieldKind): CommandFieldKind = when (k) {
    is FfiCommandFieldKind.Text -> CommandFieldKind.Text(k.maxLen.toInt())
    is FfiCommandFieldKind.Integer -> CommandFieldKind.Integer(k.min, k.max)
    is FfiCommandFieldKind.Choice -> CommandFieldKind.Choice(k.choices.map { CommandChoice(it.value, it.label) })
    is FfiCommandFieldKind.Members -> CommandFieldKind.Members(k.min.toInt(), k.max.toInt())
}

fun commandField(f: FfiCommandField) = CommandField(
    id = f.id,
    label = f.label,
    description = f.description,
    required = f.required,
    kind = commandFieldKind(f.kind),
    shownWhen = f.`when`?.let { FieldShownWhen(it.option, it.anyOf) },
)

fun botCommandRow(c: FfiBotCommandRow) = BotCommandRow(c.id, c.label, c.description, c.fields.map(::commandField))

fun botCommands(b: FfiBotCommands) = BotCommands(
    botPubkey = b.botPubkey,
    online = b.online,
    channelId = b.channelId,
    channelName = b.channelName,
    usable = b.usable,
    commands = b.commands.map(::botCommandRow),
)

fun commandInput(i: FfiCommandInput) = CommandInput(i.id, i.value, i.members)

fun ffiCommandInput(i: CommandInput) = FfiCommandInput(i.id, i.value, i.members)

fun commandDialog(d: FfiCommandDialog) = CommandDialog(
    botName = d.botName,
    command = botCommandRow(d.command),
    shown = d.shown,
    defaults = d.defaults.map(::commandInput),
    online = d.online,
    channelId = d.channelId,
    channelName = d.channelName,
    runnable = d.runnable,
)

fun commandPerson(p: FfiCommandPerson) = CommandPerson(p.pubkey, p.name, p.npub)

fun commandNote(n: FfiCommandNoteRow) = CommandNoteRow(n.invocationId, n.botPubkey, n.botName, n.content)

fun messageJump(j: FfiMessageJump) = MessageJump(j.channelId, j.messageId, j.pageFirstId, j.loading)
