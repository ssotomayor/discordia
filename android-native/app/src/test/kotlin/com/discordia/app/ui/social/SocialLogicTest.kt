package com.discordia.app.ui.social

import com.discordia.app.i18n.StringKey
import com.discordia.app.model.CallOutcome
import com.discordia.app.model.CallRecord
import com.discordia.app.model.DmLast
import com.discordia.app.model.DmRow
import java.time.ZoneOffset
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

class SocialLogicTest {
    private fun row(name: String, pubkey: String, at: Long? = null, unread: Int = 0) =
        DmRow("dm-$name", pubkey, name, unread, muted = false, last = at?.let { DmLast(it, mine = false, content = "hi", plain = "hi", image = false) })

    @Test
    fun theNewestConversationComesFirstAndOneWithNoMessageLast() {
        val quiet = row("quiet", "aa")
        val old = row("old", "bb", at = 1_000)
        val new = row("new", "cc", at = 5_000)
        val tie = row("tie", "dd", at = 1_000)
        assertEquals(listOf("new", "old", "tie", "quiet"), byRecency(listOf(quiet, old, new, tie)).map { it.name })
    }

    /** Typing nothing must not hide the list the field is meant to narrow. */
    @Test
    fun anEmptySearchKeepsEveryone() = assertTrue(matchesFilter(row("malvina", "ab12"), ""))

    @Test
    fun aNameMatchesCaseInsensitively() {
        assertTrue(matchesFilter(row("Malvina", "ab12"), "malv"))
        assertFalse(matchesFilter(row("Malvina", "ab12"), "jotace"))
    }

    @Test
    fun partOfAKeyFindsTheConversation() = assertTrue(matchesFilter(row("malvina", "ab12cd34"), " CD34 "))

    @Test
    fun theSocialButtonCountsEveryUnread() = assertEquals(5, unreadTotal(listOf(row("a", "1", unread = 2), row("b", "2", unread = 3), row("c", "3"))))

    @Test
    fun aCallLabelSaysWhoMissedIt() {
        assertEquals(StringKey("Voice call"), callLabel(CallRecord(CallOutcome.Started, outgoing = true)))
        assertEquals(StringKey("Voice call not answered"), callLabel(CallRecord(CallOutcome.Missed, outgoing = true)))
        assertEquals(StringKey("Missed voice call"), callLabel(CallRecord(CallOutcome.Missed, outgoing = false)))
        assertEquals(StringKey("Voice call failed"), callLabel(CallRecord(CallOutcome.Failed, outgoing = false)))
        assertEquals(StringKey("Voice call: busy"), callLabel(CallRecord(CallOutcome.Busy, outgoing = true)))
        assertEquals(StringKey("Voice call declined"), callLabel(CallRecord(CallOutcome.Declined, outgoing = false)))
        assertEquals(StringKey("Voice call answered"), callLabel(CallRecord(CallOutcome.Answered, outgoing = true)))
    }

    @Test
    fun onlyACallStillRingingOffersNoRedial() {
        assertFalse(offersCallBack(CallRecord(CallOutcome.Started, outgoing = false)))
        for (outcome in CallOutcome.entries.filter { it != CallOutcome.Started }) assertTrue(offersCallBack(CallRecord(outcome, outgoing = false)))
    }

    @Test
    fun thePreviewSaysWhatTheLastMessageWas() {
        val call = DmLast(0, mine = true, content = "", plain = "", image = false, call = CallRecord(CallOutcome.Missed, outgoing = false))
        assertEquals(DmPreview.Call(StringKey("Missed voice call")), previewOf(call))
        assertEquals(DmPreview.Image(mine = true), previewOf(DmLast(0, mine = true, content = "  ", plain = "", image = true)))
        assertEquals(DmPreview.Text("see you tonight", mine = false), previewOf(DmLast(0, mine = false, content = "see you **tonight**", plain = "see you tonight", image = false)))
        assertEquals(DmPreview.Text("look", mine = true), previewOf(DmLast(0, mine = true, content = "look", plain = "look", image = true)))
    }

    @Test
    fun theTimeIsTheHourAndMinute() = assertEquals("09:05", clockTime(9 * 3_600_000L + 5 * 60_000L, ZoneOffset.UTC))

    @Test
    fun onlySomethingShapedLikeAKeyEarnsTheKeysError() {
        assertTrue(looksLikeKey("npub1qqqsyqcyq5rqwzqfpg9scrgwpugpzysn"))
        assertTrue(looksLikeKey("a".repeat(64)))
        assertFalse(looksLikeKey("ana"))
        assertFalse(looksLikeKey("g".repeat(64)))
        assertFalse(looksLikeKey("a".repeat(63)))
    }
}
