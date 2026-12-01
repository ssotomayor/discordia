package com.discordia.app.ui.chat

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

class TextRunsTest {
    // `links_mentions_and_emoji_keep_their_rich_rendering` in markup.rs.
    @Test
    fun linksMentionsAndEmojiAreRich() {
        for (word in listOf("http://example.com", "https://example.com", "@someone", ":fire:", "🔥")) {
            assertTrue(word, richWord(word))
        }
        for (word in listOf("ordinary", "chat", "text", "@", "someone@example.com", "")) {
            assertFalse(word, richWord(word))
        }
    }

    // `a_mention_keeps_the_spaces_of_a_known_name`.
    @Test
    fun aMentionKeepsTheSpacesOfAKnownName() {
        val names = listOf("John Doe", "John Doe Jr")
        assertEquals(
            listOf("hi", "@john doe,", "and", "@John Doe Jr!", "@John", "Smith"),
            words("hi @john doe, and @John Doe Jr! @John Smith", names),
        )
        assertEquals(listOf("@John", "Doer"), words("@John Doer", names))
        assertEquals(listOf("a", "", "b", ""), words("a  b ", names))
    }

    @Test
    fun mentionLengthTakesTrailingPunctuationOnly() {
        assertEquals(9, mentionLength("john doe, and", "John Doe"))
        assertNull(mentionLength("john doer", "John Doe"))
        assertNull(mentionLength("jo", "John"))
        assertEquals(4, mentionLength("ana", "ana")?.plus(1))
    }

    // The `split_shortcodes` cases in emoji.rs.
    @Test
    fun shortcodesSplitOutOfText() {
        assertEquals(listOf(Piece.Text("hello")), splitShortcodes("hello"))
        assertEquals(
            listOf(Piece.Text("hi "), Piece.Shortcode("tada"), Piece.Text(" there")),
            splitShortcodes("hi :tada: there"),
        )
        fun codes(s: String) = splitShortcodes(s).filterIsInstance<Piece.Shortcode>().map { it.code }
        assertEquals(listOf("tada"), codes(":tada:!"))
        assertEquals(listOf("a1", "b2"), codes(":a1::b2:"))
        assertEquals(listOf("xx", "yy"), codes(":xx:,:yy:"))
        assertTrue(codes("http://example.com").isEmpty())
        assertTrue(codes("https://x.dev/a:b").isEmpty())
        assertTrue(codes(":Tada:").isEmpty())
        assertTrue(codes(":not-ok:").isEmpty())
        assertTrue(codes("::").isEmpty())
        assertTrue(codes(":a:").isEmpty())
        assertTrue(codes(":" + "x".repeat(33) + ":").isEmpty())
        assertEquals(1, codes(":" + "x".repeat(32) + ":").size)
    }

    // `emoji_sequences_remain_whole_without_changing_text`.
    @Test
    fun emojiSequencesStayWholeWithoutChangingText() {
        val text = "Hi 👨‍👩‍👧‍👦 👍🏽 🇦🇷 1️⃣ café"
        val parts = unicodeParts(text)
        assertEquals(text, parts.joinToString("") { it.first })
        assertEquals(4, parts.count { it.second })
        assertEquals(listOf("123 abc é" to false), unicodeParts("123 abc é"))
    }

    @Test
    fun needsRenderingSeesColonsAndEmojiRanges() {
        assertTrue(needsRendering("a:b"))
        assertTrue(needsRendering("☕"))
        assertFalse(needsRendering("plain"))
    }
}
