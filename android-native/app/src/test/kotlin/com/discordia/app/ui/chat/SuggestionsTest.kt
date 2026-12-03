package com.discordia.app.ui.chat

import com.discordia.app.model.CustomEmoji
import com.discordia.app.model.EmojiGroup
import com.discordia.app.model.MentionCandidate
import com.discordia.app.model.UnicodeEmoji
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

class SuggestionsTest {
    // `at_opens_immediately_and_matches_unicode_without_matching_emails`.
    @Test
    fun atOpensAtOnceAndMatchesUnicodeButNotAddresses() {
        assertEquals("@", mentionToken("@"))
        assertEquals("@ál", mentionToken("hola @Ál"))
        assertEquals("@alex_2", mentionToken("\n@alex_2"))
        for (text in listOf("a@b", "@alex ", "@@alex", "@alex!", "https://a/@alex")) {
            assertNull(text, mentionToken(text))
        }
    }

    @Test
    fun aColonOpensEmojiOnlyAtAWordStartWithTwoNameCharacters() {
        assertEquals("fi", emojiToken("hot :fi"))
        assertEquals("fire_2", emojiToken(":FIRE_2"))
        for (text in listOf(":f", "12:30", "http://x", ":fi ", "a:fi", ":fi-")) {
            assertNull(text, emojiToken(text))
        }
        assertEquals("@an", completionToken("hi :x @an"))
    }

    // `suggestions_are_guild_scoped_ranked_deduplicated_and_bounded`: the core scopes, this ranks.
    @Test
    fun mentionsRankPrefixFirstDeduplicateAndStopAtEight() {
        val members = listOf(
            MentionCandidate("a", "Calex", "Calex"),
            MentionCandidate("b", "Alex", "Alex"),
            MentionCandidate("b", "Alex", "Alex"),
        )
        assertEquals(listOf("Alex", "Calex"), rankMentions(members, "al").map { it.name })
        assertTrue(rankMentions(members, "missing").isEmpty())
        val crowd = members + List(20) { MentionCandidate("key$it", "Alex$it", "Alex$it") }
        assertEquals(MAX_SUGGESTIONS, rankMentions(crowd, "").size)
    }

    @Test
    fun aMentionMatchesTheDisplayNameOrTheUsername() {
        val members = listOf(MentionCandidate("k", "dmitri_k", "Dima"))
        assertEquals(listOf("Dima"), rankMentions(members, "dmi").map { it.name })
        assertEquals(listOf("Dima"), rankMentions(members, "dim").map { it.name })
        val pick = rankMentions(members, "").single()
        assertEquals("@dmitri_k ", pickText(pick, space = true))
    }

    @Test
    fun emojiRankPrefixThenSubstringCustomFirstShortestFirst() {
        val custom = listOf(CustomEmoji("firefly", "media:f"), CustomEmoji("bonfire", "media:b"))
        val unicode = listOf(
            UnicodeEmoji("✊", "fist_raised", EmojiGroup.PeopleAndBody),
            UnicodeEmoji("🔥", "fire", EmojiGroup.TravelAndPlaces),
            UnicodeEmoji("🚒", "fire_engine", EmojiGroup.TravelAndPlaces),
        )
        assertEquals(
            listOf("firefly", "fire", "fire_engine", "fist_raised", "bonfire"),
            rankEmoji("fi", custom, unicode).map { it.name },
        )
        assertEquals(listOf("firefly", "fire", "fire_engine", "bonfire"), rankEmoji("fire", custom, unicode).map { it.name })
        val many = List(20) { UnicodeEmoji("x", "ab$it", EmojiGroup.Symbols) }
        assertEquals(MAX_SUGGESTIONS, rankEmoji("ab", emptyList(), many).size)
    }

    @Test
    fun aPickIsTheGlyphOrTheCode() {
        assertEquals("🔥", recentKey(Suggestion.Unicode("🔥", "fire")))
        assertEquals(":party:", recentKey(Suggestion.Custom("party", "media:p")))
        assertNull(recentKey(Suggestion.Mention("k", "ana", "Ana")))
    }
}
