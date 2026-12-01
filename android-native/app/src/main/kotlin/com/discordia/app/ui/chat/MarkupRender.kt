@file:OptIn(ExperimentalTextApi::class)

package com.discordia.app.ui.chat

import androidx.compose.foundation.text.appendInlineContent
import androidx.compose.runtime.Immutable
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.text.AnnotatedString
import androidx.compose.ui.text.ExperimentalTextApi
import androidx.compose.ui.text.LinkAnnotation
import androidx.compose.ui.text.SpanStyle
import androidx.compose.ui.text.TextLinkStyles
import androidx.compose.ui.text.buildAnnotatedString
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontStyle
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextDecoration
import androidx.compose.ui.text.withLink
import androidx.compose.ui.text.withStyle
import androidx.compose.ui.unit.em
import com.discordia.app.model.Node

/** `INLINE_EMOJI_EM` and `JUMBO_EMOJI_EM`: emoji against 14 px text. */
const val INLINE_EMOJI_EM = 22f / 14f
const val JUMBO_EMOJI_EM = 48f / 14f

/** The string annotation a mention carries; as in `chat.rs`, a tap on one opens nothing. */
const val MENTION_TAG = "mention"

/** The inline content id a custom emoji's placeholder is drawn under. */
fun emojiContentId(code: String) = "emoji:$code"

/** A colour emoji ignores the text colour, so in a hidden spoiler one is a blank box instead. */
const val VEIL_ID = "veil"

/** The theme's part in the spans, passed in so the spans can be built without resources. */
@Immutable
data class MarkupStyle(
    val text: Color,
    val muted: Color,
    val dim: Color,
    val accent: Color,
    val accentSoft: Color,
    val panel2: Color,
    val code: FontFamily,
)

/** What a message's nodes render with besides themselves. */
class MarkupContext(
    val style: MarkupStyle,
    /** Shortcodes that have a picture here; any other `:code:` stays text, as `EmojiText` leaves it. */
    val customEmoji: Set<String>,
    val mentions: List<String>,
    val emojiEm: Float,
    val revealed: Set<Int>,
    val spoilerLabel: String,
    val onLink: (String) -> Unit,
    val onSpoiler: (Int) -> Unit,
)

/** A block as drawn: inline runs become one [Text]; the rest only come from a markdown channel. */
@Immutable
sealed interface Rendered {
    /** [spoken] replaces the text for TalkBack while a spoiler in it is hidden. */
    data class Text(
        val text: AnnotatedString,
        val spoken: String?,
        val emoji: Set<String>,
        val veiled: Boolean,
        val heading: Int,
        val paragraph: Boolean,
    ) : Rendered

    data class Quote(val children: List<Rendered>) : Rendered
    data class Bullets(val start: Long?, val items: List<List<Rendered>>) : Rendered
    data class Code(val text: String) : Rendered
    data object Rule : Rendered
}

/** `markup::Nodes`. Spoilers are numbered in document order, which [MarkupContext.revealed] names. */
fun render(nodes: List<Node>, context: MarkupContext): List<Rendered> = Renderer(context).blocks(nodes)

private class Renderer(private val ctx: MarkupContext) {
    private var spoilers = 0

    fun blocks(nodes: List<Node>): List<Rendered> {
        val out = mutableListOf<Rendered>()
        val pending = mutableListOf<Node>()
        fun flush() {
            if (pending.isNotEmpty()) out.add(text(pending.toList(), heading = 0, paragraph = false))
            pending.clear()
        }
        for (node in nodes) {
            when (node) {
                is Node.Paragraph -> { flush(); out.add(text(node.children, 0, paragraph = true)) }
                is Node.Heading -> { flush(); out.add(text(node.children, node.level.coerceIn(1, 3), paragraph = true)) }
                is Node.Quote -> { flush(); out.add(Rendered.Quote(blocks(node.children))) }
                is Node.ListBlock -> {
                    flush()
                    out.add(Rendered.Bullets(node.start, node.children.map { if (it is Node.Item) blocks(it.children) else blocks(listOf(it)) }))
                }
                is Node.Item -> { flush(); out.add(Rendered.Bullets(null, listOf(blocks(node.children)))) }
                is Node.CodeBlock -> { flush(); out.add(Rendered.Code(node.text)) }
                Node.Rule -> { flush(); out.add(Rendered.Rule) }
                else -> pending.add(node)
            }
        }
        flush()
        return out
    }

    private fun text(nodes: List<Node>, heading: Int, paragraph: Boolean): Rendered.Text {
        val run = Run()
        val annotated = buildAnnotatedString { run.drawAll(this, nodes, Marks()) }
        return Rendered.Text(annotated, run.spoken.toString().takeIf { run.hid }, run.pictures, run.veiled, heading, paragraph)
    }

    /** What the spans in force say about the text inside them. */
    private data class Marks(
        val decorations: List<TextDecoration> = emptyList(),
        val inLink: Boolean = false,
        val hidden: Boolean = false,
    ) {
        fun decorate(with: TextDecoration) = SpanStyle(textDecoration = TextDecoration.combine(decorations + with))
    }

    private inner class Run {
        val spoken = StringBuilder()
        val pictures = mutableSetOf<String>()
        var hid = false
        var veiled = false

        fun drawAll(b: AnnotatedString.Builder, nodes: List<Node>, marks: Marks) {
            for (node in nodes) drawNode(b, node, marks)
        }

        private fun say(text: String, marks: Marks) {
            if (!marks.hidden) spoken.append(text)
        }

        private fun drawNode(b: AnnotatedString.Builder, node: Node, marks: Marks) {
            when (node) {
                is Node.Text -> plain(b, node.text, marks)
                is Node.Bold -> b.withStyle(SpanStyle(fontWeight = FontWeight.Bold)) { drawAll(this, node.children, marks) }
                is Node.Italic -> b.withStyle(SpanStyle(fontStyle = FontStyle.Italic)) { drawAll(this, node.children, marks) }
                is Node.Underline -> {
                    val inner = marks.copy(decorations = marks.decorations + TextDecoration.Underline)
                    b.withStyle(marks.decorate(TextDecoration.Underline)) { drawAll(this, node.children, inner) }
                }
                is Node.Strike -> {
                    val inner = marks.copy(decorations = marks.decorations + TextDecoration.LineThrough)
                    b.withStyle(marks.decorate(TextDecoration.LineThrough)) { drawAll(this, node.children, inner) }
                }
                is Node.Spoiler -> spoiler(b, node.children, marks)
                is Node.Code -> {
                    val style = SpanStyle(fontFamily = ctx.style.code, fontSize = 0.9.em, background = if (marks.hidden) Color.Unspecified else ctx.style.panel2)
                    b.withStyle(style) { append(node.text) }
                    say(node.text, marks)
                }
                is Node.Link -> {
                    val href = node.href
                    if (href == null || marks.inLink || marks.hidden) {
                        drawAll(b, node.children, marks)
                    } else {
                        b.withLink(url(href, marks)) { drawAll(this, node.children, marks.copy(inLink = true)) }
                    }
                }
                is Node.CodeBlock -> { b.append(node.text); say(node.text, marks) }
                is Node.Paragraph -> drawAll(b, node.children, marks)
                is Node.Heading -> drawAll(b, node.children, marks)
                is Node.Quote -> drawAll(b, node.children, marks)
                is Node.ListBlock -> drawAll(b, node.children, marks)
                is Node.Item -> drawAll(b, node.children, marks)
                Node.Rule -> Unit
            }
        }

        private fun url(href: String, marks: Marks) = LinkAnnotation.Url(
            href,
            TextLinkStyles(marks.decorate(TextDecoration.Underline).merge(SpanStyle(color = ctx.style.accent))),
        ) { ctx.onLink(href) }

        /** The inner text is what is hidden, so a link or a picture inside cannot be reached early. */
        private fun spoiler(b: AnnotatedString.Builder, children: List<Node>, marks: Marks) {
            val id = spoilers++
            if (marks.hidden || id in ctx.revealed) {
                val shown = if (marks.hidden) SpanStyle() else SpanStyle(background = ctx.style.dim.copy(alpha = 0.22f))
                b.withStyle(shown) { drawAll(this, children, marks) }
                return
            }
            hid = true
            spoken.append(ctx.spoilerLabel)
            val veil = TextLinkStyles(SpanStyle(color = ctx.style.dim, background = ctx.style.dim))
            b.withLink(LinkAnnotation.Clickable("spoiler:$id", veil) { ctx.onSpoiler(id) }) {
                drawAll(this, children, marks.copy(hidden = true))
            }
        }

        /** `PlainRun`: a line with a link, a mention or an emoji in it is drawn word by word. */
        private fun plain(b: AnnotatedString.Builder, text: String, marks: Marks) {
            val lines = text.split('\n')
            lines.forEachIndexed { li, line ->
                if (line.split(' ').none(::richWord)) {
                    b.append(line)
                    say(line, marks)
                } else {
                    val list = words(line, ctx.mentions)
                    list.forEachIndexed { wi, word ->
                        drawWord(b, word, marks)
                        if (wi < list.lastIndex) {
                            b.append(' ')
                            say(" ", marks)
                        }
                    }
                }
                if (li < lines.lastIndex) {
                    b.append('\n')
                    say("\n", marks)
                }
            }
        }

        private fun drawWord(b: AnnotatedString.Builder, word: String, marks: Marks) {
            when {
                webAddress(word) && !marks.inLink && !marks.hidden -> {
                    b.withLink(url(word, marks)) { append(word) }
                    say(word, marks)
                }
                word.startsWith("@") && word.length > 1 -> {
                    b.pushStringAnnotation(MENTION_TAG, word.substring(1))
                    val style = if (marks.hidden) SpanStyle() else SpanStyle(color = ctx.style.accent, background = ctx.style.accentSoft)
                    b.withStyle(style) { append(word) }
                    b.pop()
                    say(word, marks)
                }
                needsRendering(word) -> drawEmoji(b, word, marks)
                else -> {
                    b.append(word)
                    say(word, marks)
                }
            }
        }

        /** `EmojiText`: a custom emoji with a picture is a placeholder for it, the rest text at emoji size. */
        private fun drawEmoji(b: AnnotatedString.Builder, word: String, marks: Marks) {
            for (piece in splitShortcodes(word)) {
                when (piece) {
                    is Piece.Shortcode -> {
                        val alt = ":${piece.code}:"
                        if (piece.code in ctx.customEmoji && !marks.hidden) {
                            b.appendInlineContent(emojiContentId(piece.code), alt)
                            pictures.add(piece.code)
                        } else {
                            b.append(alt)
                        }
                        say(alt, marks)
                    }
                    is Piece.Text -> for ((part, isEmoji) in unicodeParts(piece.text)) {
                        when {
                            !isEmoji -> b.append(part)
                            marks.hidden -> {
                                b.appendInlineContent(VEIL_ID, part)
                                veiled = true
                            }
                            else -> b.withStyle(SpanStyle(fontSize = ctx.emojiEm.em)) { append(part) }
                        }
                        say(part, marks)
                    }
                }
            }
        }
    }
}
