package com.discordia.app.ui.tools

import com.discordia.app.i18n.StringKey
import com.discordia.app.model.Poll

const val POLL_QUESTION_CHARS = 300
const val POLL_OPTION_CHARS = 80
const val POLL_MIN_OPTIONS = 2
const val POLL_MAX_OPTIONS = 10

/** `DURATIONS`: seconds, null for "Until I end it". */
val POLL_DURATIONS: List<Pair<Int?, StringKey>> = listOf(
    60 * 60 to StringKey("1 hour"),
    4 * 60 * 60 to StringKey("4 hours"),
    24 * 60 * 60 to StringKey("1 day"),
    3 * 24 * 60 * 60 to StringKey("3 days"),
    7 * 24 * 60 * 60 to StringKey("1 week"),
    null to StringKey("Until I end it"),
)
const val DEFAULT_DURATION = 2

/** `split_whitespace` joined by one space. */
fun foldWhitespace(text: String): String {
    val out = StringBuilder(text.length)
    var gap = false
    for (c in text) {
        if (c.isWhitespace()) {
            gap = out.isNotEmpty()
            continue
        }
        if (gap) out.append(' ')
        gap = false
        out.append(c)
    }
    return out.toString()
}

fun charCount(text: String): Int = text.codePointCount(0, text.length)

/** `protocol::validate_poll`: the question and answers as stored, or why not, in the core's English. */
fun validatePoll(question: String, options: List<String>): Result<Pair<String, List<String>>> {
    val trimmed = question.trim()
    if (trimmed.isEmpty() || charCount(trimmed) > POLL_QUESTION_CHARS) {
        return failure("a poll question is 1..=$POLL_QUESTION_CHARS characters")
    }
    val folded = options.map(::foldWhitespace)
    if (folded.size !in POLL_MIN_OPTIONS..POLL_MAX_OPTIONS) {
        return failure("a poll has $POLL_MIN_OPTIONS to $POLL_MAX_OPTIONS answers")
    }
    if (folded.any { it.isEmpty() || charCount(it) > POLL_OPTION_CHARS }) {
        return failure("each answer is 1..=$POLL_OPTION_CHARS characters")
    }
    val seen = HashSet<String>()
    if (!folded.all { seen.add(it.lowercase()) }) return failure("two answers are the same")
    return Result.success(trimmed to folded)
}

/** `PollForm`'s submit: blank answers are dropped before the check. */
fun pollToPost(question: String, answers: List<String>): Result<Pair<String, List<String>>> =
    validatePoll(question, answers.filter { it.isNotBlank() })

private fun failure(message: String): Result<Pair<String, List<String>>> = Result.failure(IllegalArgumentException(message))

/** `next_choices`: what a press on [option] makes my choices. */
fun nextChoices(poll: Poll, option: Int): List<Int> {
    if (poll.multiple) {
        return if (option in poll.mine) poll.mine - option else (poll.mine + option).sorted()
    }
    return if (poll.mine == listOf(option)) emptyList() else listOf(option)
}

/** `choose`: my vote shown before the server confirms it; [me] is my name as [Poll.voters] hold it. */
fun choose(poll: Poll, me: String, next: List<Int>): Poll {
    val counts = poll.counts.toMutableList()
    for (old in poll.mine) if (old in counts.indices) counts[old] = (counts[old] - 1).coerceAtLeast(0)
    val voters = poll.voters.map { list -> list.filter { it != me }.toMutableList() }
    for (new in next) {
        if (new in counts.indices) counts[new] += 1
        if (!poll.anonymous) voters.getOrNull(new)?.add(me)
    }
    return poll.copy(counts = counts, voters = voters, mine = next)
}

/** The bar's width and the label's number: whole percent, rounded down. */
fun pollPercent(count: Int, total: Int): Int = if (total == 0) 0 else count * 100 / total.coerceAtLeast(1)

/** Closed, or a vote that may not change. */
fun pollLocked(poll: Poll, nowMillis: Long): Boolean = !poll.isOpen(nowMillis) || (!poll.changeable && poll.mine.isNotEmpty())

/** The footer's status: a key and its number, if any. */
fun pollStatus(poll: Poll, nowMillis: Long): Pair<StringKey, String?> {
    if (!poll.isOpen(nowMillis)) return StringKey("Poll ended") to null
    val until = poll.closesAtMillis ?: return StringKey("Open until ended") to null
    return timeLeft(until, nowMillis)
}

/** `time_left`. */
fun timeLeft(untilMillis: Long, nowMillis: Long): Pair<StringKey, String?> {
    val secs = ((untilMillis - nowMillis) / 1000).coerceAtLeast(0)
    return when {
        secs < 60 -> StringKey("Ends in under a minute") to null
        secs < 3600 -> StringKey("Ends in {0} min") to (secs / 60).toString()
        secs < 86_400 -> StringKey("Ends in {0} h") to (secs / 3600).toString()
        else -> StringKey("Ends in {0} d") to (secs / 86_400).toString()
    }
}
