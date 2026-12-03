package com.discordia.app.core.mapping

import com.discordia.app.model.CommandFieldKind
import com.discordia.app.model.CommandInput
import com.discordia.app.model.EventRepeat
import com.discordia.app.model.SearchQuery
import com.discordia.app.model.StreamAudio
import org.junit.Assert.assertArrayEquals
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test
import com.discordia.app.ffi.BotCommandRow as FfiBotCommandRow
import com.discordia.app.ffi.BotCommands as FfiBotCommands
import com.discordia.app.ffi.CameraPreview as FfiCameraPreview
import com.discordia.app.ffi.CommandChoice as FfiCommandChoice
import com.discordia.app.ffi.CommandDialog as FfiCommandDialog
import com.discordia.app.ffi.CommandField as FfiCommandField
import com.discordia.app.ffi.CommandFieldKind as FfiCommandFieldKind
import com.discordia.app.ffi.CommandInput as FfiCommandInput
import com.discordia.app.ffi.EventForm as FfiEventForm
import com.discordia.app.ffi.EventFormChoices as FfiEventFormChoices
import com.discordia.app.ffi.EventHost as FfiEventHost
import com.discordia.app.ffi.EventList as FfiEventList
import com.discordia.app.ffi.EventRepeat as FfiEventRepeat
import com.discordia.app.ffi.EventRow as FfiEventRow
import com.discordia.app.ffi.FieldShownWhen as FfiFieldShownWhen
import com.discordia.app.ffi.FileLimits as FfiFileLimits
import com.discordia.app.ffi.InviteCandidate as FfiInviteCandidate
import com.discordia.app.ffi.MessageJump as FfiMessageJump
import com.discordia.app.ffi.PollAnswer as FfiPollAnswer
import com.discordia.app.ffi.PollCard as FfiPollCard
import com.discordia.app.ffi.PollDuration as FfiPollDuration
import com.discordia.app.ffi.PollRules as FfiPollRules
import com.discordia.app.ffi.RepeatChoice as FfiRepeatChoice
import com.discordia.app.ffi.SavedGroup as FfiSavedGroup
import com.discordia.app.ffi.SavedMessages as FfiSavedMessages
import com.discordia.app.ffi.SavedRow as FfiSavedRow
import com.discordia.app.ffi.SearchResults as FfiSearchResults
import com.discordia.app.ffi.StreamAudio as FfiStreamAudio
import com.discordia.app.ffi.Video as FfiVideo
import com.discordia.app.ffi.VideoKind as FfiVideoKind
import com.discordia.app.ffi.VideoTile as FfiVideoTile
import com.discordia.app.ffi.VoiceInviteCard as FfiVoiceInviteCard
import com.discordia.app.ffi.VoiceInviteDialog as FfiVoiceInviteDialog

class ToolsMappingTest {
    @Test
    fun aSearchGoesAsTypedAndItsPageSaysWhereItIs() {
        val query = ffiSearchQuery(SearchQuery(text = "rules", author = "ab", after = "2026-01-01", pinnedOnly = true))
        assertEquals("2026-01-01", query.after)
        assertEquals("", query.before)
        assertTrue(query.pinnedOnly && !query.hasAttachment)
        val page = searchResults(FfiSearchResults(emptyList(), 100u, hasNewer = true, hasOlder = false))
        assertEquals(100, page.offset)
        assertTrue(page.hasNewer && !page.hasOlder)
        val limits = fileLimits(FfiFileLimits(10_000uL, 2_048uL, 512uL, 7u, 50_000uL, 10_000uL, 10_000uL, 365u, canEdit = true))
        assertEquals(512L, limits.stickersKb)
        assertEquals(365, limits.maxDays)
        assertTrue(limits.canEdit)
    }

    @Test
    fun aPollIsTheCardsReadingAndItsRulesCarryTheDurations() {
        val card = poll(
            FfiPollCard(
                answers = listOf(FfiPollAnswer("Saturday", 2u, 66u, true, "Ana, Bo"), FfiPollAnswer("Sunday", 1u, 33u, false, "Cy")),
                multiple = false, anonymous = false, changeable = false, total = 3u, open = true, locked = true,
                canEnd = false, status = "Ends in 3 h", finalNote = false, closesAtMillis = 9_000L,
            ),
        )
        assertEquals(66, card.answers[0].percent)
        assertTrue(card.answers[0].chosen && card.locked)
        assertEquals("Ana, Bo", card.answers[0].voters)
        assertEquals("Ends in 3 h", card.status)
        val rules = pollRules(FfiPollRules(300u, 80u, 2u, 10u, listOf(FfiPollDuration(5u, "Until I end it", null, false), FfiPollDuration(2u, "1 day", 86_400u, true))))
        assertNull(rules.durations[0].seconds)
        assertEquals(2, rules.durations.single { it.default }.index)
    }

    @Test
    fun anEventIsWordedByTheCoreAndItsFormGoesBackAsTyped() {
        val row = eventRow(
            FfiEventRow(
                "e1", "Catan", "", "Happening now · until 21:00", live = true, upcoming = true, repeat = FfiEventRepeat.WEEKLY,
                repeatLabel = "Every week", hostChannelId = "v1", hostLabel = "🔊 Hangout", cover = null, allDay = false, createdBy = "ab",
            ),
        )
        assertEquals("Happening now · until 21:00", row.whenText)
        assertEquals(EventRepeat.Weekly, row.repeat)
        val list = eventList(FfiEventList(enabled = true, canManage = false, events = emptyList(), upcoming = 4u, live = true))
        assertEquals(4, list.upcoming)
        val form = FfiEventForm(
            "Catan", "Bring snacks", false, "2026-12-03", 20u, 30u, "2026-12-03", 23u, 0u, FfiEventRepeat.NEVER, "v1", "data:image/png;base64,AAAA",
        )
        val choices = eventFormChoices(
            FfiEventFormChoices(form, listOf(FfiEventHost("v1", "🔊 Hangout")), listOf(FfiRepeatChoice(FfiEventRepeat.DAILY, "Every day")), 2_097_152uL, 100u, 1000u),
        )
        assertEquals(30, choices.form.startMinute)
        assertEquals(EventRepeat.Daily, choices.repeats.single().repeat)
        assertEquals(form, ffiEventForm(choices.form))
        for (r in EventRepeat.entries) assertEquals(r, eventRepeat(ffiEventRepeat(r)))
    }

    @Test
    fun savedMessagesComeGroupedByConversation() {
        val saved = savedMessages(
            FfiSavedMessages(
                loaded = true, busy = false, error = false,
                groups = listOf(
                    FfiSavedGroup(
                        "dm:ab", "@Ana", 1u, "c1", null,
                        listOf(FfiSavedRow("m1", "ab", "Ana", "hi", 1_000L, null, "notes.pdf")),
                    ),
                ),
            ),
        )
        val group = saved.groups.single()
        assertEquals("dm:ab", group.key)
        assertEquals("c1", group.jumpChannelId)
        assertEquals("notes.pdf", group.messages.single().attachmentName)
    }

    @Test
    fun aBotsCommandsAndItsDialogKeepEveryFieldKind() {
        val field = FfiCommandField(
            "rounds", "Rounds", "", required = false, kind = FfiCommandFieldKind.Integer(1, 9),
            `when` = FfiFieldShownWhen("game", listOf("smash")),
        )
        val choice = FfiCommandField(
            "game", "Game", "", required = true,
            kind = FfiCommandFieldKind.Choice(listOf(FfiCommandChoice("smash", "Smash"))), `when` = null,
        )
        val members = FfiCommandField("players", "Players", "", required = true, kind = FfiCommandFieldKind.Members(2u.toUByte(), 6u.toUByte()), `when` = null)
        val text = FfiCommandField("note", "Note", "", required = false, kind = FfiCommandFieldKind.Text(80u.toUShort()), `when` = null)
        val row = FfiBotCommandRow("teams", "Teams", "Split people.", listOf(choice, members, field, text))
        val set = botCommands(FfiBotCommands("bot", online = true, channelId = "c1", channelName = "general", usable = true, commands = listOf(row)))
        val fields = set.commands.single().fields
        assertEquals(CommandFieldKind.Integer(1, 9), fields[2].kind)
        assertEquals(CommandFieldKind.Members(2, 6), fields[1].kind)
        assertEquals(CommandFieldKind.Text(80), fields[3].kind)
        assertEquals(listOf("smash"), fields[2].shownWhen?.anyOf)
        val dialog = commandDialog(
            FfiCommandDialog(
                "dice", row, shown = listOf("game", "players", "rounds"), defaults = listOf(FfiCommandInput("game", "smash", emptyList())),
                online = true, channelId = "c1", channelName = "general", runnable = false,
            ),
        )
        assertEquals(listOf("game", "players", "rounds"), dialog.shown)
        assertEquals(CommandInput("game", "smash"), dialog.defaults.single())
        assertFalse(dialog.runnable)
        assertEquals(FfiCommandInput("players", "", listOf("ab", "cd")), ffiCommandInput(CommandInput("players", members = listOf("ab", "cd"))))
        assertEquals("p1", messageJump(FfiMessageJump("c1", "m9", "p1", loading = false)).pageFirstId)
    }

    @Test
    fun aVoiceInvitationsDialogAndCardAreTheCores() {
        val dialog = voiceInviteDialog(
            FfiVoiceInviteDialog(
                available = true, channelName = "Hangout", restricted = true,
                people = listOf(FfiInviteCandidate("ab", "Ana", "#1234", null, canSend = true, queued = false)),
                address = null, code = "XYZ", needsAddress = true, fetchingCode = false, anyQueued = false, error = false,
            ),
        )
        assertTrue(dialog.restricted && dialog.needsAddress)
        assertTrue(dialog.people.single().canSend)
        val card = voiceInviteCard(FfiVoiceInviteCard("g1", "v1", "Community", "Voice channel", "quic://k@h:1", 5_000L, connected = true))
        assertEquals("quic://k@h:1", card.server)
        assertTrue(card.connected)
    }

    @Test
    fun aStreamsAudioAndMyShareComeWithTheStrip() {
        val tile = FfiVideoTile("ab", "Ana", FfiVideoKind.SCREEN, false, true, true, false, 1280u, 720u, 30.0, 9uL, null, null, listOf("Bo"))
        val video = FfiVideo(
            tiles = listOf(tile, tile.copy(kind = FfiVideoKind.CAMERA)), cameraOn = false, cameraStarting = false, cameraAvailable = true,
            cameraDevice = null, cameraHeight = 720u, cameraFps = 30u, sharing = true, shareAvailable = true, shareQuality = "medium",
            shareAudio = true, shareWidth = 1280u, shareHeight = 720u, shareFps = 30u, error = null,
        )
        val heard = FfiStreamAudio("ab", "Ana", 150u, muted = true, hasAudio = true, gain = 0f)
        val state = videoState(video, listOf(heard))
        val screen = state.tiles[0]
        assertTrue(screen.hasAudio)
        assertEquals(StreamAudio("ab", "Ana", 150, true, 0f), streamAudio(heard))
        assertEquals(listOf("Bo"), screen.viewers)
        assertFalse(state.tiles[1].hasAudio)
        val share = state.share!!
        assertEquals(1280, share.selectedWidth)
        assertNull(share.captureFps)
        assertNull(videoState(video.copy(sharing = false)).share)
    }

    @Test
    fun aPreviewFrameIsItsJpeg() {
        val bytes = byteArrayOf(-1, -40, -1)
        val frame = cameraPreview(FfiCameraPreview(bytes, 270u, 480u, null))
        assertArrayEquals(bytes, frame.image)
        assertEquals(480, frame.height)
        assertEquals("No camera", cameraPreview(FfiCameraPreview(null, null, null, "No camera")).error)
    }
}
