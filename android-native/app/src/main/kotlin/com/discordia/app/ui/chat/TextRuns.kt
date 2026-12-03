package com.discordia.app.ui.chat

import java.text.BreakIterator

/** `protocol::MAX_SHORTCODE_LEN`. */
const val MAX_SHORTCODE_LEN = 32

/** `protocol::valid_shortcode`: lowercase only, so `:Tada:` and `:tada:` are not two emoji. */
fun validShortcode(s: String): Boolean =
    s.length in 2..MAX_SHORTCODE_LEN && s.all { it in 'a'..'z' || it in '0'..'9' || it == '_' }

/** `markup::web`. */
fun webAddress(word: String): Boolean = word.startsWith("https://") || word.startsWith("http://")

/** `emoji::needs_rendering`. */
fun needsRendering(text: String): Boolean {
    var i = 0
    while (i < text.length) {
        val cp = text.codePointAt(i)
        if (cp == ':'.code || cp in 0x1F000..0x1FAFF || cp in 0x2600..0x27BF || cp == 0x20E3 || cp == 0xFE0F) return true
        i += Character.charCount(cp)
    }
    return false
}

/** `markup::rich_word`: a word drawn as more than text. */
fun richWord(word: String): Boolean =
    webAddress(word) || (word.startsWith("@") && word.length > 1) || needsRendering(word)

/**
 * `protocol::mention_len`: the chars after `@` that spell [name] plus trailing ASCII punctuation,
 * or null when they spell something longer. Case is compared in ASCII only, as Rust does.
 */
fun mentionLength(afterAt: String, name: String): Int? {
    if (afterAt.length < name.length) return null
    if (!asciiEqualsIgnoreCase(afterAt.substring(0, name.length), name)) return null
    val tail = afterAt.substring(name.length).takeWhile { !it.isWhitespace() }
    if (!tail.all(::isAsciiPunctuation)) return null
    return name.length + tail.length
}

/** `markup::words`: split on spaces, except inside a mention of one of [names]. */
fun words(line: String, names: List<String>): List<String> {
    val out = mutableListOf<String>()
    var rest = line
    while (true) {
        val len = if (rest.startsWith("@")) {
            val after = rest.substring(1)
            names.mapNotNull { mentionLength(after, it) }.maxOrNull()?.plus(1) ?: 0
        } else {
            0
        }
        val space = rest.indexOf(' ', len)
        if (space < 0) {
            out.add(rest)
            return out
        }
        out.add(rest.substring(0, space))
        rest = rest.substring(space + 1)
    }
}

sealed interface Piece {
    data class Text(val text: String) : Piece
    data class Shortcode(val code: String) : Piece
}

/** `emoji::split_shortcodes`. */
fun splitShortcodes(s: String): List<Piece> {
    val out = mutableListOf<Piece>()
    var cursor = 0
    var i = 0
    while (i < s.length) {
        if (s[i] != ':') {
            i++
            continue
        }
        val close = s.indexOf(':', i + 1)
        if (close < 0) break
        val code = s.substring(i + 1, close)
        if (validShortcode(code)) {
            if (cursor < i) out.add(Piece.Text(s.substring(cursor, i)))
            out.add(Piece.Shortcode(code))
            cursor = close + 1
        }
        i = close
    }
    if (cursor < s.length) out.add(Piece.Text(s.substring(cursor)))
    return out
}

/**
 * `emoji::unicode_parts`, with adjacent emoji merged: a span boundary inside a sequence the
 * platform splits into several graphemes (a ZWJ family, a flag) would break its ligature.
 */
fun unicodeParts(text: String): List<Pair<String, Boolean>> {
    val parts = mutableListOf<Pair<String, Boolean>>()
    val graphemes = BreakIterator.getCharacterInstance()
    graphemes.setText(text)
    var start = graphemes.first()
    var end = graphemes.next()
    while (end != BreakIterator.DONE) {
        val grapheme = text.substring(start, end)
        val emoji = isEmojiGrapheme(grapheme)
        val last = parts.lastOrNull()
        if (last != null && last.second == emoji) {
            parts[parts.lastIndex] = (last.first + grapheme) to emoji
        } else {
            parts.add(grapheme to emoji)
        }
        start = end
        end = graphemes.next()
    }
    return parts
}

private fun isEmojiGrapheme(grapheme: String): Boolean {
    if (grapheme.contains('⃣')) return true
    val variation = grapheme.contains('️')
    var joinersOnly = true
    var i = 0
    while (i < grapheme.length) {
        val cp = grapheme.codePointAt(i)
        if (cp in 0x1F000..0x1FAFF || cp in 0x2600..0x27BF) return true
        if (variation && (cp == 0xA9 || cp == 0xAE || cp in 0x203C..0x3299)) return true
        if (cp != 0x200D && cp != 0xFE0F && cp !in 0xE0020..0xE007F) joinersOnly = false
        i += Character.charCount(cp)
    }
    return joinersOnly
}

private fun asciiEqualsIgnoreCase(a: String, b: String): Boolean =
    a.length == b.length && a.indices.all { asciiLower(a[it]) == asciiLower(b[it]) }

private fun asciiLower(c: Char): Char = if (c in 'A'..'Z') c + 32 else c

private fun isAsciiPunctuation(c: Char): Boolean = c in "!\"#$%&'()*+,-./:;<=>?@[\\]^_`{|}~"
