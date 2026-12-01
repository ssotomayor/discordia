package com.discordia.app.ui.chat

import androidx.compose.ui.graphics.Color
import androidx.compose.ui.text.AnnotatedString
import androidx.compose.ui.text.LinkAnnotation
import androidx.compose.ui.text.SpanStyle
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontStyle
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextDecoration
import com.discordia.app.model.Node
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

class MarkupRenderTest {
    private val style = MarkupStyle(
        text = Color.White,
        muted = Color.Gray,
        dim = Color.DarkGray,
        accent = Color.Red,
        accentSoft = Color.Blue,
        panel2 = Color.Green,
        code = FontFamily.Monospace,
    )

    private fun context(
        revealed: Set<Int> = emptySet(),
        custom: Set<String> = emptySet(),
        mentions: List<String> = emptyList(),
        links: MutableList<String> = mutableListOf(),
    ) = MarkupContext(style, custom, mentions, INLINE_EMOJI_EM, revealed, "Spoiler, press to show", { links.add(it) }, {})

    private fun only(nodes: List<Node>, context: MarkupContext = context()): Rendered.Text =
        render(nodes, context).single() as Rendered.Text

    private fun AnnotatedString.spanAt(start: Int, end: Int, match: (SpanStyle) -> Boolean): Boolean =
        spanStyles.any { it.start == start && it.end == end && match(it.item) }

    @Test
    fun inlineMarksCoverTheirText() {
        val text = only(
            listOf(
                Node.Bold(listOf(Node.Text("bold"))), Node.Text(" "),
                Node.Italic(listOf(Node.Text("italic"))), Node.Text(" "),
                Node.Underline(listOf(Node.Text("under"))), Node.Text(" "),
                Node.Strike(listOf(Node.Text("gone"))),
            ),
        ).text
        assertEquals("bold italic under gone", text.text)
        assertTrue(text.spanAt(0, 4) { it.fontWeight == FontWeight.Bold })
        assertTrue(text.spanAt(5, 11) { it.fontStyle == FontStyle.Italic })
        assertTrue(text.spanAt(12, 17) { it.textDecoration == TextDecoration.Underline })
        assertTrue(text.spanAt(18, 22) { it.textDecoration == TextDecoration.LineThrough })
    }

    @Test
    fun nestedDecorationsCombine() {
        val text = only(listOf(Node.Underline(listOf(Node.Strike(listOf(Node.Text("both"))))))).text
        val both = TextDecoration.combine(listOf(TextDecoration.Underline, TextDecoration.LineThrough))
        assertTrue(text.spanAt(0, 4) { it.textDecoration == both })
    }

    @Test
    fun inlineCodeIsMonospaceOnThePanel() {
        val text = only(listOf(Node.Text("run "), Node.Code("dx serve"))).text
        assertTrue(text.spanAt(4, 12) { it.fontFamily == FontFamily.Monospace && it.background == style.panel2 })
    }

    @Test
    fun aLinkOpensItsTargetAndOneWithoutATargetIsText() {
        val opened = mutableListOf<String>()
        val text = only(
            listOf(
                Node.Link("https://a.example", listOf(Node.Text("site"))),
                Node.Text(" "),
                Node.Link(null, listOf(Node.Text("nowhere"))),
            ),
            context(links = opened),
        ).text
        val links = text.getLinkAnnotations(0, text.length)
        assertEquals(1, links.size)
        assertEquals(0, links[0].start)
        assertEquals(4, links[0].end)
        assertEquals("https://a.example", (links[0].item as LinkAnnotation.Url).url)
    }

    @Test
    fun aBareAddressAMentionAndEmojiAreFoundInText() {
        val text = only(listOf(Node.Text("@ana see https://b.example :party: 🔥")), context(custom = setOf("party"))).text
        val links = text.getLinkAnnotations(0, text.length)
        assertEquals("https://b.example", (links.single().item as LinkAnnotation.Url).url)
        assertEquals(9, links.single().start)
        val mention = text.getStringAnnotations(MENTION_TAG, 0, text.length).single()
        assertEquals("ana", mention.item)
        assertEquals(0 to 4, mention.start to mention.end)
        val inline = text.getStringAnnotations(INLINE_CONTENT_TAG, 0, text.length).single()
        assertEquals(emojiContentId("party"), inline.item)
        assertTrue(text.text.endsWith("🔥"))
        val fire = text.text.length - 2
        assertTrue(text.spanAt(fire, text.text.length) { it.fontSize.value == INLINE_EMOJI_EM })
    }

    @Test
    fun aShortcodeWithoutAPictureStaysText() {
        val rendered = only(listOf(Node.Text("hi :nope:")))
        assertEquals("hi :nope:", rendered.text.text)
        assertTrue(rendered.text.getStringAnnotations(INLINE_CONTENT_TAG, 0, rendered.text.length).isEmpty())
        assertTrue(rendered.emoji.isEmpty())
    }

    @Test
    fun aHiddenSpoilerIsVeiledAndTellsTalkBackNothingOfItsText() {
        val hidden = only(listOf(Node.Text("it was "), Node.Spoiler(listOf(Node.Text("him "), Node.Link("https://x.example", listOf(Node.Text("all")))))))
        val text = hidden.text
        val links = text.getLinkAnnotations(0, text.length)
        assertEquals(1, links.size)
        assertTrue(links[0].item is LinkAnnotation.Clickable)
        assertEquals(7 to text.length, links[0].start to links[0].end)
        assertEquals("it was Spoiler, press to show", hidden.spoken)
    }

    @Test
    fun aRevealedSpoilerShowsItsLinkAndNoLongerReplacesTheSpokenText() {
        val shown = only(listOf(Node.Spoiler(listOf(Node.Link("https://x.example", listOf(Node.Text("all")))))), context(revealed = setOf(0)))
        val links = shown.text.getLinkAnnotations(0, shown.text.length)
        assertTrue(links.single().item is LinkAnnotation.Url)
        assertNull(shown.spoken)
    }

    @Test
    fun anEmojiInAHiddenSpoilerIsABlankBox() {
        val hidden = only(listOf(Node.Spoiler(listOf(Node.Text("🔥")))))
        assertTrue(hidden.veiled)
        assertEquals(VEIL_ID, hidden.text.getStringAnnotations(INLINE_CONTENT_TAG, 0, hidden.text.length).single().item)
    }

    @Test
    fun blocksComeApartAndInlineRunsJoin() {
        val blocks = render(
            listOf(
                Node.Heading(2, listOf(Node.Text("Title"))),
                Node.Paragraph(listOf(Node.Text("body"))),
                Node.ListBlock(3, listOf(Node.Item(listOf(Node.Text("three"))), Node.Item(listOf(Node.Text("four"))))),
                Node.Quote(listOf(Node.Paragraph(listOf(Node.Text("quoted"))))),
                Node.CodeBlock("fn main() {}"),
                Node.Rule,
            ),
            context(),
        )
        assertEquals(6, blocks.size)
        assertEquals(2, (blocks[0] as Rendered.Text).heading)
        assertTrue((blocks[1] as Rendered.Text).paragraph)
        val list = blocks[2] as Rendered.Bullets
        assertEquals(3L, list.start)
        assertEquals("four", ((list.items[1].single()) as Rendered.Text).text.text)
        assertEquals("quoted", (((blocks[3] as Rendered.Quote).children.single()) as Rendered.Text).text.text)
        assertEquals(Rendered.Code("fn main() {}"), blocks[4])
        assertEquals(Rendered.Rule, blocks[5])
        val plain = render(listOf(Node.Text("a"), Node.Bold(listOf(Node.Text("b")))), context()).single() as Rendered.Text
        assertEquals("ab", plain.text.text)
        assertFalse(plain.paragraph)
    }

    @Test
    fun linesKeepTheirBreaks() {
        assertEquals("one\n@two", only(listOf(Node.Text("one\n@two"))).text.text)
    }

    private companion object {
        /** `appendInlineContent`'s annotation tag. */
        const val INLINE_CONTENT_TAG = "androidx.compose.foundation.text.inlineContent"
    }
}
