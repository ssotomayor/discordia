package com.discordia.app.ui.tools

import com.discordia.app.i18n.StringKey
import com.discordia.app.model.Poll
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

class PollLogicTest {
    private fun poll(multiple: Boolean, anonymous: Boolean) = Poll(
        options = listOf("a", "b", "c"),
        anonymous = anonymous,
        multiple = multiple,
        changeable = true,
        closesAtMillis = null,
        closedAtMillis = null,
        counts = listOf(0, 0, 0),
        voters = if (anonymous) emptyList() else List(3) { emptyList<String>() },
        mine = emptyList(),
        canEnd = false,
    )

    @Test
    fun aPressPicksMovesOrTakesBackASingleChoice() {
        val p = poll(multiple = false, anonymous = false)
        assertEquals(listOf(1), nextChoices(p, 1))
        val voted = p.copy(mine = listOf(1))
        assertEquals(listOf(2), nextChoices(voted, 2))
        assertEquals(emptyList<Int>(), nextChoices(voted, 1))
    }

    @Test
    fun aPressTogglesOneAnswerOfAMultipleChoice() {
        val p = poll(multiple = true, anonymous = false)
        assertEquals(listOf(0, 2), nextChoices(p.copy(mine = listOf(2)), 0))
        assertEquals(listOf(0), nextChoices(p.copy(mine = listOf(0, 2)), 2))
    }

    @Test
    fun anEarlyVoteMovesCountsAndNamesOnlyOnAPublicPoll() {
        var p = choose(poll(multiple = false, anonymous = false), "me", listOf(1))
        assertEquals(listOf(0, 1, 0), p.counts)
        assertEquals(listOf("me"), p.voters[1])
        p = choose(p, "me", listOf(2))
        assertEquals(listOf(0, 0, 1), p.counts)
        assertTrue(p.voters[1].isEmpty())

        val hidden = choose(poll(multiple = false, anonymous = true), "me", listOf(0))
        assertEquals(listOf(1, 0, 0), hidden.counts)
        assertTrue(hidden.voters.isEmpty())
        assertEquals(listOf(0), hidden.mine)
    }

    @Test
    fun percentagesRoundDownAndAnEmptyPollIsZero() {
        assertEquals(0, pollPercent(0, 0))
        assertEquals(33, pollPercent(1, 3))
        assertEquals(66, pollPercent(2, 3))
        assertEquals(100, pollPercent(3, 3))
        assertEquals(14, pollPercent(1, 7))
    }

    @Test
    fun aPollIsTrimmedBoundedAndHasNoTwoAnswersAlike() {
        assertEquals("Lunch?" to listOf("Pizza night", "Tacos"), validatePoll("  Lunch?  ", listOf(" Pizza\n night ", "Tacos")).getOrNull())
        assertTrue(validatePoll("", listOf("a", "b")).isFailure)
        assertTrue(validatePoll("q", listOf("only")).isFailure)
        assertTrue(validatePoll("q", listOf("a", " ")).isFailure)
        assertTrue(validatePoll("q", listOf("Yes", "yes")).isFailure)
        assertTrue(validatePoll("q", List(11) { it.toString() }).isFailure)
        assertTrue(validatePoll("q", listOf("x".repeat(POLL_OPTION_CHARS + 1), "b")).isFailure)
        assertTrue(validatePoll("é".repeat(POLL_QUESTION_CHARS), listOf("a", "b")).isSuccess)
        assertEquals("two answers are the same", validatePoll("q", listOf("Yes", "yes")).exceptionOrNull()?.message)
    }

    @Test
    fun theFormDropsBlankAnswersBeforeTheCheck() {
        assertEquals("q" to listOf("a", "b"), pollToPost("q", listOf("a", "  ", "b", "")).getOrNull())
        assertEquals("a poll has 2 to 10 answers", pollToPost("q", listOf("a", " ")).exceptionOrNull()?.message)
    }

    @Test
    fun theTimeLeftStepsFromMinutesToDays() {
        assertEquals(StringKey("Ends in under a minute") to null, timeLeft(59_999, 0))
        assertEquals(StringKey("Ends in {0} min") to "1", timeLeft(60_000, 0))
        assertEquals(StringKey("Ends in {0} h") to "1", timeLeft(3_600_000, 0))
        assertEquals(StringKey("Ends in {0} d") to "3", timeLeft(3 * 86_400_000L + 5, 0))
        assertEquals(StringKey("Ends in under a minute") to null, timeLeft(0, 10_000))
    }

    @Test
    fun aClosedPollOrAFinalVoteIsLocked() {
        val open = poll(multiple = false, anonymous = false)
        assertFalse(pollLocked(open, 0))
        assertTrue(pollLocked(open.copy(closedAtMillis = 5), 10))
        assertTrue(pollLocked(open.copy(closesAtMillis = 10), 10))
        assertTrue(pollLocked(open.copy(changeable = false, mine = listOf(0)), 0))
        assertEquals(StringKey("Poll ended") to null, pollStatus(open.copy(closesAtMillis = 10), 10))
        assertEquals(StringKey("Open until ended") to null, pollStatus(open, 10))
    }
}
