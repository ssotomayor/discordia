package com.discordia.app.ui.identity

/** The slots a restore starts with: the length of a phrase this app makes. */
const val PHRASE_SLOTS = 12

/** The longest phrase a Nostr wallet hands out; a pasted one grows the grid up to this. */
const val MAX_PHRASE_SLOTS = 24

private val GAP = Regex("\\s+")

fun phraseWords(text: String): List<String> = text.trim().split(GAP).filter { it.isNotEmpty() }

fun emptySlots(): List<String> = List(PHRASE_SLOTS) { "" }

/** What the core receives: the filled slots in order, one space between them. */
fun joinSlots(slots: List<String>): String = slots.map { it.trim() }.filter { it.isNotEmpty() }.joinToString(" ")

fun filledSlots(slots: List<String>): Int = slots.count { it.isNotBlank() }

/** A whole phrase, one word per slot from the first. */
fun fillSlots(text: String): List<String> = placeWords(emptyList(), 0, phraseWords(text))

/** [slots] after an edit, and the slot the cursor moves to, if it moves. */
data class SlotEdit(val slots: List<String>, val focus: Int?)

/**
 * What was put into a field: [new] less what stood either side of the selection in [old]. Null
 * when [new] is not [old] with its selection replaced, as after an autocorrect.
 */
fun insertedText(old: String, selectionStart: Int, selectionEnd: Int, new: String): String? {
    val from = minOf(selectionStart, selectionEnd).coerceIn(0, old.length)
    val to = maxOf(selectionStart, selectionEnd).coerceIn(0, old.length)
    val head = old.substring(0, from)
    val tail = old.substring(to)
    if (new.length < head.length + tail.length || !new.startsWith(head) || !new.endsWith(tail)) return null
    return new.substring(head.length, new.length - tail.length)
}

/**
 * What typing or pasting into slot [index] does, [text] being the field afterwards and [inserted]
 * what went in. A whole phrase replaces every slot; a shorter run fills forward; a space ends a word.
 */
fun typeInSlot(slots: List<String>, index: Int, text: String, inserted: String? = null): SlotEdit {
    if (index !in slots.indices) return SlotEdit(slots, null)
    // A pasted phrase stands alone: what the slot held around it is not part of it.
    val pasted = inserted?.takeIf { phraseWords(it).size >= PHRASE_SLOTS } ?: text
    val words = phraseWords(pasted)
    return when {
        words.size >= PHRASE_SLOTS -> placeWords(emptyList(), 0, words).let { SlotEdit(it, firstEmpty(it)) }
        words.size >= 2 -> placeWords(slots, index, words).let { SlotEdit(it, firstEmpty(it, from = index)) }
        words.size == 1 && text.last().isWhitespace() ->
            SlotEdit(slots.replaced(index, words[0]), (index + 1).takeIf { it < slots.size })
        else -> SlotEdit(slots.replaced(index, words.firstOrNull().orEmpty()), null)
    }
}

/** How many words fit side by side in [widthDp] at the person's text size: three on a phone held upright. */
fun phraseColumns(widthDp: Float, fontScale: Float): Int {
    val cell = CELL_DP * fontScale.coerceAtLeast(0.5f)
    return listOf(6, 4, 3).firstOrNull { widthDp >= it * cell + (it - 1) * CELL_GAP_DP } ?: 2
}

const val CELL_GAP_DP = 6f

/** The widest word of the list, eight letters, with its number, at the grid's type size. */
private const val CELL_DP = 102f

private fun placeWords(slots: List<String>, from: Int, words: List<String>): List<String> {
    val size = maxOf(slots.size, from + words.size, PHRASE_SLOTS).coerceAtMost(MAX_PHRASE_SLOTS)
    val next = MutableList(size) { slots.getOrElse(it) { "" } }
    for ((offset, word) in words.withIndex()) {
        if (from + offset >= size) break
        next[from + offset] = word
    }
    return next
}

private fun firstEmpty(slots: List<String>, from: Int = 0): Int? =
    (from until slots.size).firstOrNull { slots[it].isBlank() }

private fun List<String>.replaced(index: Int, word: String): List<String> =
    toMutableList().also { it[index] = word }

/** `01`…`12`: two digits, so the numbers line up down a column. */
fun slotNumber(number: Int): String = number.toString().padStart(2, '0')
