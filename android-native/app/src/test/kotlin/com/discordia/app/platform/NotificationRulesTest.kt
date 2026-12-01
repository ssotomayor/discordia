package com.discordia.app.platform

import com.discordia.app.core.CallAction
import com.discordia.app.core.MentionTap
import com.discordia.app.core.NotificationState
import com.discordia.app.platform.NotificationRules.admit
import com.discordia.app.platform.NotificationRules.asksUnprompted
import com.discordia.app.platform.NotificationRules.decodeSeen
import com.discordia.app.platform.NotificationRules.encodeSeen
import com.discordia.app.platform.NotificationRules.label
import com.discordia.app.platform.NotificationRules.remember
import com.discordia.app.platform.NotificationRules.unseen
import com.discordia.app.platform.NotificationRules.wanted
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

// Ported from scripts/test-android-notifier.py, which pins the same rules in DioxusNotifier.kt.
class NotificationRulesTest {
    private val account = "a".repeat(64)
    private val peer = "b".repeat(64)
    private val id = "0123abcd-0123-4abc-8def-0123456789ab"

    @Test
    fun aDmAlertsOnceAcrossTheLiveAndPushPaths() {
        val preferences = FakePreferences()
        val dm = "discordia-dm:a:p"
        val mention = "discordia-mention:a:quic://k@h:1:c"
        assertTrue("A first alert must show", remember(preferences, dm, 100))
        assertFalse("The same DM by the other path must stay quiet", remember(preferences, dm, 100))
        assertFalse("An older message must stay quiet", remember(preferences, dm, 99))
        assertTrue("A newer message must show", remember(preferences, dm, 101))
        assertTrue("Another tag must not be held back", remember(preferences, mention, 50))
        assertFalse(remember(preferences, "bad\ntag", 1))
        assertEquals(
            "A new process must read back what was committed",
            linkedMapOf(dm to 101L, mention to 50L),
            decodeSeen(preferences.getString("seen", null)),
        )
        repeat(70) { assertTrue(remember(preferences, "t$it", 1)) }
        val capped = decodeSeen(preferences.getString("seen", null))
        assertEquals("At most 64 tags are kept", 64, capped.size)
        assertEquals("The oldest recorded tags leave first", "t6", capped.keys.first())
        assertTrue("An evicted tag is news again", remember(preferences, dm, 101))
    }

    @Test
    fun theSeenRingKeepsItsFormat() {
        val seen = linkedMapOf("a" to 1L, "b" to 1L)
        assertTrue(admit(seen, "a", 2))
        assertEquals("A refreshed tag is the newest", listOf("b", "a"), seen.keys.toList())
        assertEquals(linkedMapOf("ok:tag with space" to 8L), decodeSeen("x y\n5\n 7 z\n8 ok:tag with space"))
        val round = linkedMapOf("t1" to 3L, "discordia-dm:x:y" to 9L)
        assertEquals(round, decodeSeen(encodeSeen(round)))
        assertEquals("3 t1\n9 discordia-dm:x:y", encodeSeen(round))
    }

    @Test
    fun aDmNotificationShowsTheLastFiveUnseenLines() {
        assertEquals("A first message is the only line", listOf(7L to "first"), unseen(null, null, 7, "first"))
        val five = unseen(longArrayOf(1, 2, 3, 4, 5), arrayOf("a", "b", "c", "d", "e"), 6, "f")
        assertEquals("The last five unseen lines, oldest first", listOf(2L to "b", 3L to "c", 4L to "d", 5L to "e", 6L to "f"), five)
        assertEquals("Lines that do not pair up are not shown", listOf(3L to "c"), unseen(longArrayOf(1, 2), arrayOf("a"), 3, "c"))
    }

    @Test
    fun aColdProcessNamesChannelsAndButtonsInEnglish() {
        val cold = FakePreferences()
        assertEquals("Private messages", label(cold, "dm"))
        assertEquals("Mentions", label(cold, "mention"))
        assertEquals("Notifications are working", label(cold, "ping"))
        assertEquals("Reply", label(cold, "reply"))
        assertEquals("Mark as read", label(cold, "read"))
        cold.values["mention"] = "Menciones"
        cold.values["dm"] = " "
        assertEquals("The last names the core gave must be used", "Menciones", label(cold, "mention"))
        assertEquals("Private messages", label(cold, "dm"))
    }

    @Test
    fun theSwitchIsOnUntilThePersonTurnsItOff() {
        val switch = FakePreferences()
        assertTrue(wanted(switch))
        switch.values["enabled"] = false
        assertFalse("A switch the person turned off stays off", wanted(switch))
        switch.values["enabled"] = true
        assertTrue(wanted(switch))
        assertTrue("A switch that is on asks Android for its permission", asksUnprompted(true, false, 33, false))
        assertFalse("Android is asked unprompted only once", asksUnprompted(true, true, 33, false))
        assertFalse("A switch that is off asks for nothing", asksUnprompted(false, false, 33, false))
        assertFalse("Before Android 13 there is nothing to ask", asksUnprompted(true, false, 32, false))
        assertFalse(asksUnprompted(true, false, 34, true))
    }

    @Test
    fun theStateIsWhatTheSettingsScreenShows() {
        assertEquals(NotificationState.Pending, NotificationRules.state(true, false, false, false, false))
        assertEquals(NotificationState.Disabled, NotificationRules.state(false, false, true, true, true))
        assertEquals(NotificationState.Enabled, NotificationRules.state(false, true, true, true, true))
        assertEquals(NotificationState.Blocked, NotificationRules.state(false, true, false, true, true))
        assertEquals(NotificationState.Blocked, NotificationRules.state(false, true, true, false, true))
        assertEquals("A DM channel switched off blocks", NotificationState.Blocked, NotificationRules.state(false, true, true, true, false))
    }

    @Test
    fun aTapOpensOnlyWellFormedTargets() {
        assertEquals(Tap.Dm(account, peer), NotificationRules.tap("discordia", "dm", listOf(account, peer)))
        assertNull(NotificationRules.tap("discordia", "dm", listOf(account, "B".repeat(64))))
        assertNull(NotificationRules.tap("https", "dm", listOf(account, peer)))
        assertNull(NotificationRules.tap("discordia", "dm", listOf(account)))
        val origin = "quic://key@203.0.113.1:4433"
        assertEquals(
            Tap.Mention(MentionTap(account, origin, id, id, id)),
            NotificationRules.tap("discordia", "mention", listOf(account, origin, id, id, id)),
        )
        assertNull(NotificationRules.tap("discordia", "mention", listOf(account, "bad\norigin", id, id, id)))
        assertNull(NotificationRules.tap("discordia", "mention", listOf(account, origin, id, id, "not-an-id")))
        assertNull(NotificationRules.tap("discordia", "other", listOf(account, peer)))
    }

    @Test
    fun tagsAreThePersistentOnes() {
        assertEquals("discordia-dm:$account:$peer", NotificationRules.dmTag(account, peer))
        assertEquals("discordia-mention:$account:o:c", NotificationRules.mentionTag(account, "o", "c"))
    }

    @Test
    fun callCodesAreExplicitAndUnknownOnesAreRejected() {
        val pairs = listOf(1 to CallAction.Mute, 2 to CallAction.Unmute, 3 to CallAction.Deafen, 4 to CallAction.Undeafen, 5 to CallAction.Hangup)
        for ((code, action) in pairs) {
            assertEquals(action, NotificationRules.callAction(code))
            assertEquals(code, NotificationRules.callCode(action))
        }
        assertNull(NotificationRules.callAction(0))
        assertNull(NotificationRules.callAction(6))
    }
}
