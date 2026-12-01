package com.discordia.app.ui.chat

import androidx.compose.ui.text.TextRange
import androidx.compose.ui.text.input.TextFieldValue

// The field holds the serialised draft itself: a custom emoji chip is its `:code:` and a
// mention its `@username`, which is what `COMPOSER_JS` `serialize` reports for each.

/** The text a pick inserts, as `insert_pick` spells it; [space] follows a pick from the list. */
fun pickText(pick: Suggestion, space: Boolean): String {
    val tail = if (space) " " else ""
    return when (pick) {
        is Suggestion.Mention -> "@${pick.username}$tail"
        is Suggestion.Unicode -> "${pick.glyph}$tail"
        is Suggestion.Custom -> ":${pick.code}:$tail"
    }
}

private val TOKEN_BEFORE = Regex("(^|\\s)[@:]([\\p{L}\\p{N}_.-]*)$")
private val TOKEN_AFTER = Regex("^[\\p{L}\\p{N}_.-]*")

/**
 * `COMPOSER_JS` `insert`: replaces the selection, and with [replaceToken] the whole `@…` or
 * `:…` word the caret is in (`tokenRange`), leaving the caret after what went in.
 */
fun insertAt(value: TextFieldValue, insertion: String, replaceToken: Boolean): TextFieldValue {
    val text = value.text
    var start = value.selection.min
    var end = value.selection.max
    if (replaceToken && value.selection.collapsed) {
        TOKEN_BEFORE.find(text.substring(0, start))?.let { match ->
            val name = match.groupValues[2].length
            val after = TOKEN_AFTER.find(text.substring(end))?.value?.length ?: 0
            start -= name + 1
            end += after
        }
    }
    val next = text.substring(0, start) + insertion + text.substring(end)
    return TextFieldValue(next, TextRange(start + insertion.length))
}

/** `COMPOSER_JS` `FORMATS`. */
enum class Format(val mark: String) { Bold("**"), Italic("*"), Underline("__"), Strike("~~"), Spoiler("||") }

/** `COMPOSER_JS` `wrap`: marks, not styling, around the selection, which stays on what they hold. */
fun wrapSelection(value: TextFieldValue, format: Format): TextFieldValue {
    val mark = format.mark
    val start = value.selection.min
    val end = value.selection.max
    val text = value.text
    val next = text.substring(0, start) + mark + text.substring(start, end) + mark + text.substring(end)
    return TextFieldValue(next, TextRange(start + mark.length, end + mark.length))
}

/** Where the draft spells a custom emoji this conversation has: the ranges drawn as chips. */
fun chipRanges(text: String, codes: Set<String>): List<IntRange> {
    if (codes.isEmpty() || ':' !in text) return emptyList()
    val out = mutableListOf<IntRange>()
    var at = 0
    for (piece in splitShortcodes(text)) {
        when (piece) {
            is Piece.Text -> at += piece.text.length
            is Piece.Shortcode -> {
                val length = piece.code.length + 2
                if (piece.code in codes) out.add(at until at + length)
                at += length
            }
        }
    }
    return out
}

/** A chip is one thing, as the `<img>` it stands for is: a backspace into it takes all of it. */
fun deleteWholeChip(old: TextFieldValue, new: TextFieldValue, codes: Set<String>): TextFieldValue {
    val caret = old.selection.start
    val deletedOne = old.selection.collapsed && new.selection.collapsed &&
        new.text.length == old.text.length - 1 && new.selection.start == caret - 1 &&
        caret > 0 && new.text == old.text.removeRange(caret - 1, caret)
    if (!deletedOne) return new
    val chip = chipRanges(old.text, codes).firstOrNull { caret - 1 in it } ?: return new
    return TextFieldValue(old.text.removeRange(chip), TextRange(chip.first))
}
