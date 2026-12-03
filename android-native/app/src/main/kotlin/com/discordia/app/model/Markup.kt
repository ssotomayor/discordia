package com.discordia.app.model

import androidx.compose.runtime.Immutable

/**
 * `markup::Node`, as the core parses a message: `inline` for a plain channel, `markdown` for one
 * with markdown on. Mentions, bare links and emoji are not nodes: they are found in [Text] at render.
 */
@Immutable
sealed interface Node {
    data class Text(val text: String) : Node
    data class Bold(val children: List<Node>) : Node
    data class Italic(val children: List<Node>) : Node
    data class Underline(val children: List<Node>) : Node
    data class Strike(val children: List<Node>) : Node

    /** Hidden until the reader asks for it. */
    data class Spoiler(val children: List<Node>) : Node
    data class Code(val text: String) : Node

    /** [href] is null when the target is not a web address: the text shows, nothing opens. */
    data class Link(val href: String?, val children: List<Node>) : Node
    data class Paragraph(val children: List<Node>) : Node
    data class Heading(val level: Int, val children: List<Node>) : Node
    data class Quote(val children: List<Node>) : Node

    /** `Node::List`: [start] is an ordered list's first number, null for bullets. */
    data class ListBlock(val start: Long?, val children: List<Node>) : Node
    data class Item(val children: List<Node>) : Node
    data class CodeBlock(val text: String) : Node
    data object Rule : Node
}
