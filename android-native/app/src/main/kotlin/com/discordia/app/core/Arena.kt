package com.discordia.app.core

import com.discordia.app.model.Node
import kotlin.math.abs

/** `ffi::NodeKind`, so the tree builder needs no generated type and runs on the JVM. */
enum class ArenaKind { Text, Bold, Italic, Underline, Strike, Spoiler, Code, Link, Paragraph, Heading, Quote, List, Item, CodeBlock, Rule }

/** One `ffi::FlatNode`: its children are `firstChild until firstChild + childCount`. */
data class ArenaNode(
    val kind: ArenaKind,
    val text: String? = null,
    val href: String? = null,
    val level: Int? = null,
    val start: Long? = null,
    val firstChild: Int = 0,
    val childCount: Int = 0,
)

/** The core's breadth-first arena back into a tree: its first [roots] nodes are the top level. */
fun markupTree(arena: List<ArenaNode>, roots: Int): List<Node> {
    // A malformed arena draws nothing rather than looping: a child always sits after its parent.
    fun build(index: Int): Node? {
        val node = arena.getOrNull(index) ?: return null
        val children = if (node.childCount <= 0 || node.firstChild <= index) {
            emptyList()
        } else {
            (node.firstChild until node.firstChild + node.childCount).mapNotNull(::build)
        }
        return when (node.kind) {
            ArenaKind.Text -> Node.Text(node.text.orEmpty())
            ArenaKind.Code -> Node.Code(node.text.orEmpty())
            ArenaKind.CodeBlock -> Node.CodeBlock(node.text.orEmpty())
            ArenaKind.Rule -> Node.Rule
            ArenaKind.Bold -> Node.Bold(children)
            ArenaKind.Italic -> Node.Italic(children)
            ArenaKind.Underline -> Node.Underline(children)
            ArenaKind.Strike -> Node.Strike(children)
            ArenaKind.Spoiler -> Node.Spoiler(children)
            ArenaKind.Link -> Node.Link(node.href, children)
            ArenaKind.Paragraph -> Node.Paragraph(children)
            ArenaKind.Heading -> Node.Heading(node.level ?: 1, children)
            ArenaKind.Quote -> Node.Quote(children)
            ArenaKind.List -> Node.ListBlock(node.start, children)
            ArenaKind.Item -> Node.Item(children)
        }
    }
    return (0 until roots.coerceAtMost(arena.size)).mapNotNull(::build)
}

/** A CSS colour the core sends (`#rgb`, `#rrggbb`, `hsl(h, s%, l%)`) as ARGB; [fallback] for anything else. */
fun cssColor(css: String, fallback: Long): Long {
    val text = css.trim()
    if (text.startsWith("#")) {
        val hex = text.substring(1)
        val full = when (hex.length) {
            3 -> hex.map { "$it$it" }.joinToString("")
            6 -> hex
            else -> return fallback
        }
        val rgb = full.toLongOrNull(16) ?: return fallback
        return 0xFF00_0000L or rgb
    }
    val hsl = Regex("""hsl\(\s*([0-9.]+)\s*,\s*([0-9.]+)%\s*,\s*([0-9.]+)%\s*\)""").matchEntire(text) ?: return fallback
    val (h, s, l) = hsl.destructured
    return hslColor(h.toFloat() % 360f, s.toFloat() / 100f, l.toFloat() / 100f)
}

private fun hslColor(hue: Float, sat: Float, light: Float): Long {
    val c = (1 - abs(2 * light - 1)) * sat
    val x = c * (1 - abs((hue / 60f) % 2 - 1))
    val m = light - c / 2
    val (r, g, b) = when ((hue / 60f).toInt()) {
        0 -> Triple(c, x, 0f)
        1 -> Triple(x, c, 0f)
        2 -> Triple(0f, c, x)
        3 -> Triple(0f, x, c)
        4 -> Triple(x, 0f, c)
        else -> Triple(c, 0f, x)
    }
    fun channel(v: Float) = ((v + m) * 255f).toInt().coerceIn(0, 255).toLong()
    return (0xFFL shl 24) or (channel(r) shl 16) or (channel(g) shl 8) or channel(b)
}
