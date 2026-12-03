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
 * What typing or pasting [text] into slot [index] does. A whole phrase replaces every slot
 * wherever it lands; a shorter run fills forward from this slot; a space ends a word.
 */
fun typeInSlot(slots: List<String>, index: Int, text: String): SlotEdit {
    if (index !in slots.indices) return SlotEdit(slots, null)
    val before = slots[index]
    val appended = text.removePrefix(before)
    // A paste lands after what the slot already held, which is not part of the phrase.
    val pasted = if (before.isNotEmpty() && text.startsWith(before) && phraseWords(appended).size >= PHRASE_SLOTS) appended else text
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
