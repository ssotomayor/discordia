package com.discordia.app.ui.chat

import androidx.compose.ui.text.TextRange
import androidx.compose.ui.text.input.TextFieldValue
import org.junit.Assert.assertEquals
import org.junit.Assert.assertSame
import org.junit.Assert.assertTrue
import org.junit.Test

class ComposerLogicTest {
    private fun caretAt(text: String, at: Int = text.length) = TextFieldValue(text, TextRange(at))

    @Test
    fun aPickReplacesTheWholeTokenTheCaretIsIn() {
        val mention = insertAt(caretAt("hi @an", 6), pickText(Suggestion.Mention("k", "ana", "Ana"), space = true), replaceToken = true)
        assertEquals("hi @ana ", mention.text)
        assertEquals(TextRange(8), mention.selection)
        val middle = insertAt(caretAt("say :pa!rt", 7), ":party: ", replaceToken = true)
        assertEquals("say :party: !rt", middle.text)
        val inside = insertAt(caretAt(":fi re", 3), "🔥 ", replaceToken = true)
        assertEquals("🔥  re", inside.text)
    }

    @Test
    fun withoutATokenAPickGoesInAtTheCaret() {
        val value = insertAt(caretAt("ab", 1), "x", replaceToken = true)
        assertEquals("axb", value.text)
        assertEquals(TextRange(2), value.selection)
        val selected = insertAt(TextFieldValue("hello", TextRange(1, 4)), "ip", replaceToken = false)
        assertEquals("hipo", selected.text)
    }

    // A chip and a mention serialise as COMPOSER_JS reports them: `:code:` and `@username`.
    @Test
    fun picksSerialiseAsTheComposerReportsThem() {
        assertEquals(":party:", pickText(Suggestion.Custom("party", "media:p"), space = false))
        assertEquals("🔥 ", pickText(Suggestion.Unicode("🔥", "fire"), space = true))
        assertEquals("@ana", pickText(Suggestion.Mention("k", "ana", "Ana"), space = false))
    }

    @Test
    fun formattingWrapsTheSelectionAndKeepsItSelected() {
        val bold = wrapSelection(TextFieldValue("say hi now", TextRange(4, 6)), Format.Bold)
        assertEquals("say **hi** now", bold.text)
        assertEquals(TextRange(6, 8), bold.selection)
        assertEquals("||x||", wrapSelection(TextFieldValue("x", TextRange(0, 1)), Format.Spoiler).text)
        val empty = wrapSelection(TextFieldValue("ab", TextRange(1)), Format.Italic)
        assertEquals("a**b", empty.text)
        assertEquals(TextRange(2), empty.selection)
    }

    @Test
    fun chipsAreTheCodesThisConversationHas() {
        assertEquals(listOf(3..9), chipRanges("hi :party: :nope:", setOf("party")))
        assertTrue(chipRanges("hi :party:", emptySet()).isEmpty())
    }

    @Test
    fun aBackspaceIntoAChipTakesTheWholeChip() {
        val codes = setOf("party")
        val old = caretAt("hi :party: x", 10)
        val typed = TextFieldValue("hi :party x", TextRange(9))
        val after = deleteWholeChip(old, typed, codes)
        assertEquals("hi  x", after.text)
        assertEquals(TextRange(3), after.selection)
        val plain = TextFieldValue("hi :party: ", TextRange(11))
        val other = TextFieldValue("hi :party:", TextRange(10))
        assertSame(other, deleteWholeChip(plain, other, codes))
        val unknown = TextFieldValue("hi :nope", TextRange(8))
        assertSame(unknown, deleteWholeChip(caretAt("hi :nope:"), unknown, codes))
    }
}
