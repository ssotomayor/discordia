package com.discordia.app.ui.media

import com.discordia.app.model.Channel
import com.discordia.app.model.ChannelKind
import com.discordia.app.model.Selection
import com.discordia.app.model.VideoKind
import com.discordia.app.model.VideoTile
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

class MediaLogicTest {
    private val channels = listOf(
        Channel("voice", "guild", "Hangout", ChannelKind.Voice, null, 0),
        Channel("text", "guild", "general", ChannelKind.Text, null, 1),
        Channel("elsewhere", "other", "general", ChannelKind.Text, null, 0),
    )

    private fun at(guild: String?, channel: String?, dm: Boolean = false) = Selection(dm, guild, channel)

    private fun tile(pubkey: String, kind: VideoKind, watching: Boolean, self: Boolean = false) =
        VideoTile(pubkey, pubkey, kind, self, watching, hasTrack = true, stalled = false, width = 0, height = 0, fps = 0, frames = 0)

    @Test
    fun mediaStaysInItsGuildChatAndOpeningItReturnsToThatGuild() {
        val away = at("other", "elsewhere")
        assertFalse(mediaChatVisible("voice", away, channels))
        assertEquals("text", mediaChatTarget("voice", away, channels))
        assertTrue(mediaChatVisible("voice", at("guild", "text"), channels))
        assertNull(mediaChatTarget("voice", at("guild", "text"), channels))
        assertFalse(mediaChatVisible("voice", at(null, "text"), channels))
        assertFalse(mediaChatVisible("voice", at("guild", "elsewhere"), channels))
        assertFalse(mediaChatVisible(null, at("guild", "text"), channels))
        assertFalse(mediaChatVisible("voice", at("guild", "dm-1", dm = true), channels))
    }

    @Test
    fun aGuildWithoutTextChannelsOpensTheCallsOwnChannel() {
        val voiceOnly = listOf(Channel("voice", "guild", "Hangout", ChannelKind.Voice, null, 0))
        assertEquals("voice", mediaChatTarget("voice", at("other", "elsewhere"), voiceOnly))
    }

    @Test
    fun theRoomIsToldTheStripIsShownOnlyOnTheChatPage() {
        assertTrue(mediaPanelVisible(onChat = true, "voice", at("guild", "text"), channels))
        assertFalse(mediaPanelVisible(onChat = false, "voice", at("guild", "text"), channels))
        assertFalse(mediaPanelVisible(onChat = true, "voice", at("other", "elsewhere"), channels))
    }

    @Test
    fun startingMediaOrWatchingSomeoneNewOpensTheChatButStoppingDoesNot() {
        val none = MediaKeys()
        assertTrue(mediaStarted(none, none.copy(sharing = true)))
        assertTrue(mediaStarted(none, none.copy(camera = true)))
        assertTrue(mediaStarted(none, none.copy(screens = setOf("a"))))
        assertTrue(mediaStarted(none.copy(cameras = setOf("a")), none.copy(cameras = setOf("a", "b"))))
        assertFalse(mediaStarted(none.copy(sharing = true, screens = setOf("a")), none))
        assertFalse(mediaStarted(none.copy(cameras = setOf("a", "b")), none.copy(cameras = setOf("a"))))
        assertFalse(mediaStarted(none, none))
    }

    @Test
    fun onlyOthersWatchedVideoCountsAsWatching() {
        val keys = mediaKeys(
            sharing = true,
            camera = false,
            tiles = listOf(
                tile("a", VideoKind.Screen, watching = true),
                tile("b", VideoKind.Screen, watching = false),
                tile("c", VideoKind.Camera, watching = true),
                tile("me", VideoKind.Screen, watching = true, self = true),
            ),
        )
        assertEquals(MediaKeys(sharing = true, camera = false, screens = setOf("a"), cameras = setOf("c")), keys)
    }

    @Test
    fun theInlineViewNamesOnlyAWatchedStream() {
        val cases = listOf(
            Triple(InlineView.Focused("A"), listOf("A", "B"), InlineView.Focused("A")),
            Triple(InlineView.Focused("A"), listOf("A"), InlineView.Mosaic),
            Triple(InlineView.Focused("A"), listOf("B", "C"), InlineView.Mosaic),
            Triple(InlineView.Fullscreen("A"), listOf("A"), InlineView.Fullscreen("A")),
            Triple(InlineView.Fullscreen("A"), listOf("B"), InlineView.Mosaic),
            Triple(InlineView.Fullscreen("A"), emptyList<String>(), InlineView.Mosaic),
            Triple(InlineView.Mosaic, listOf("A", "B"), InlineView.Mosaic),
        )
        for ((view, watched, expected) in cases) assertEquals("$view with $watched", expected, view.reconciled(watched))
    }

    @Test
    fun togglesReturnToTheMosaic() {
        assertEquals(InlineView.Focused("A"), InlineView.Mosaic.toggleFocus("A"))
        assertEquals(InlineView.Mosaic, InlineView.Focused("A").toggleFocus("A"))
        assertEquals(InlineView.Focused("B"), InlineView.Focused("A").toggleFocus("B"))
        assertEquals(InlineView.Fullscreen("A"), InlineView.Focused("A").toggleFullscreen("A"))
        assertEquals(InlineView.Mosaic, InlineView.Fullscreen("A").toggleFullscreen("A"))
        assertEquals(InlineView.Focused("A"), InlineView.Fullscreen("A").toggleFocus("A"))
        assertEquals("B", InlineView.Fullscreen("B").selected())
        assertNull(InlineView.Mosaic.selected())
    }

    @Test
    fun twoStreamsFitSideBySideOnAWideWindow() {
        assertEquals(2, streamGrid(2, 1500f, 650f).first)
    }

    @Test
    fun aNarrowWindowStacksTwoStreams() {
        assertEquals(1, streamGrid(2, 500f, 1000f).first)
    }

    @Test
    fun fourStreamsUseATwoByTwoMosaic() {
        assertEquals(2 to 2, streamGrid(4, 1200f, 800f))
    }

    @Test
    fun camerasFillASquareishGridColumnsFirst() {
        assertEquals(1 to 1, cameraGrid(0))
        assertEquals(1 to 1, cameraGrid(1))
        assertEquals(2 to 1, cameraGrid(2))
        assertEquals(2 to 2, cameraGrid(3))
        assertEquals(3 to 2, cameraGrid(5))
        assertEquals(3 to 3, cameraGrid(9))
    }

    @Test
    fun cameraQualityKeepsOnlyWhatTheDialogOffers() {
        assertEquals(1080, normalizedCameraHeight(1080))
        assertEquals(720, normalizedCameraHeight(900))
        assertEquals(15, normalizedCameraFps(15))
        assertEquals(30, normalizedCameraFps(24))
    }

    @Test
    fun anAnswerForAnotherCallStartsNothing() {
        assertTrue(sameCall("voice", "voice"))
        assertFalse(sameCall("voice", "other"))
        assertFalse(sameCall("voice", null))
        assertFalse(sameCall(null, null))
    }
}
