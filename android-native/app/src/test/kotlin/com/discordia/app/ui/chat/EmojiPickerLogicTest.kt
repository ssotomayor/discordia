package com.discordia.app.ui.chat

import com.discordia.app.model.CustomEmoji
import com.discordia.app.model.EmojiGroup
import com.discordia.app.model.UnicodeEmoji
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

class EmojiPickerLogicTest {
    private val unicode = listOf(
        UnicodeEmoji("😀", "grinning", EmojiGroup.SmileysAndEmotion),
        UnicodeEmoji("😂", "joy", EmojiGroup.SmileysAndEmotion),
        UnicodeEmoji("👍", "thumbsup", EmojiGroup.PeopleAndBody),
        UnicodeEmoji("🔥", "fire", EmojiGroup.TravelAndPlaces),
        UnicodeEmoji("🚒", "fire_engine", EmojiGroup.TravelAndPlaces),
    )
    private val groups = emojiGroups(unicode)
    private val custom = listOf(CustomEmoji("party", "media:p"), CustomEmoji("firefly", "media:f"))

    @Test
    fun groupsAreTheRunsTheListHolds() {
        assertEquals(listOf(EmojiGroup.SmileysAndEmotion, EmojiGroup.PeopleAndBody, EmojiGroup.TravelAndPlaces), groups.map { it.first })
        assertEquals(listOf("fire", "fire_engine"), groups[2].second.map { it.name })
    }

    // `emoji_matches`: `:fi` and `fi` both find `fire`.
    @Test
    fun aSearchIgnoresColonsCaseAndSpace() {
        assertTrue(emojiMatches(":fi", "fire"))
        assertTrue(emojiMatches(" FIRE: ", "fire_engine"))
        assertTrue(emojiMatches("::", "anything"))
        assertFalse(emojiMatches("ice", "fire"))
    }

    // `recent_picks`: a picture from another conversation has no place here.
    @Test
    fun recentKeepsOnlyWhatThisConversationCanSend() {
        val picks = recentPicks(listOf(":party:", "🔥", ":elsewhere:", "🦄", "::", ":"), custom, unicode)
        assertEquals(listOf(Suggestion.Custom("party", "media:p"), Suggestion.Unicode("🔥", "fire")), picks)
    }

    @Test
    fun browsingShowsRecentThenOwnThenEveryGroup() {
        val content = pickerContent("", listOf("😂"), custom, groups)
        assertEquals(listOf("recent", "custom", "g0", "g1", "g2"), content.sections.map { it.key })
        assertEquals(listOf("recent", "custom", "g0", "g1", "g2"), content.rail.map { it.key })
        assertEquals(SectionKind.Custom, content.sections[1].kind)
        // As in `EmojiPicker`: with nothing typed, Enter still picks the first of the guild's own.
        assertEquals(Suggestion.Custom("party", "media:p"), content.first)
        assertFalse(content.nothing)
    }

    @Test
    fun searchingHidesRecentAndGroupsButTheRailKeepsThem() {
        val content = pickerContent("fi", listOf("😂"), custom, groups)
        assertEquals(listOf("custom", "found"), content.sections.map { it.key })
        assertEquals(listOf("firefly"), content.sections[0].cells.map { it.name })
        assertEquals(listOf("fire", "fire_engine"), content.sections[1].cells.map { it.name })
        assertEquals(listOf("recent", "custom", "g0", "g1", "g2"), content.rail.map { it.key })
        assertEquals(Suggestion.Custom("firefly", "media:f"), content.first)
    }

    @Test
    fun nothingFoundSaysSoAndEnterPicksNothing() {
        val content = pickerContent("zzz", emptyList(), custom, groups)
        assertTrue(content.sections.isEmpty())
        assertTrue(content.nothing)
        assertNull(content.first)
        val glyphOnly = pickerContent("joy", emptyList(), emptyList(), groups)
        assertEquals(Suggestion.Unicode("😂", "joy"), glyphOnly.first)
        assertEquals(listOf("g0", "g1", "g2"), glyphOnly.rail.map { it.key })
    }

    @Test
    fun linesPutHeadingsBeforeRowsOfSixAndFoundHasNone() {
        val many = List(13) { UnicodeEmoji("x$it", "n$it", EmojiGroup.Objects) }
        val lines = pickerLines(pickerContent("", emptyList(), emptyList(), emojiGroups(many)).sections)
        assertEquals(4, lines.size)
        assertTrue(lines[0] is PickerLine.Heading)
        assertEquals(listOf(6, 6, 1), lines.drop(1).map { (it as PickerLine.Cells).cells.size })
        val found = pickerLines(pickerContent("n1", emptyList(), emptyList(), emojiGroups(many)).sections)
        assertTrue(found.all { it is PickerLine.Cells })
    }

    // `EMOJI_RAIL_JS` `mark`: the last section starting at or above the top.
    @Test
    fun theRailMarksTheSectionAtTheTop() {
        val lines = pickerLines(pickerContent("", listOf("😀"), custom, groups).sections)
        val starts = sectionStarts(lines)
        assertEquals(0, starts["recent"])
        assertEquals(2, starts["custom"])
        assertEquals(4, starts["g0"])
        assertEquals("recent", activeSection(starts, 0))
        assertEquals("recent", activeSection(starts, 1))
        assertEquals("custom", activeSection(starts, 3))
        assertEquals("g0", activeSection(starts, 4))
        assertEquals("g2", activeSection(starts, lines.lastIndex))
        assertNull(activeSection(emptyMap(), 0))
    }

    @Test
    fun aLongPressFindsTheCustomEmojiBehindACell() {
        assertEquals(custom[0], customOf(Suggestion.Custom("party", "media:p"), custom))
        assertNull(customOf(Suggestion.Unicode("🔥", "fire"), custom))
        assertNull(customOf(Suggestion.Custom("gone", "media:g"), custom))
    }
}
