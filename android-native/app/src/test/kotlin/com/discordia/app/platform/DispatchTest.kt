package com.discordia.app.platform

import com.discordia.app.core.CallMedia
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

// Ported from scripts/test-android-notification-dispatch.py and test-android-network.py.
class DispatchTest {
    @Test
    fun notificationWorkRunsLaterInOrderAndSurvivesAFailure() {
        val posted = ArrayDeque<Runnable>()
        val operations = mutableListOf<String>()
        var failures = 0
        val queue = UiQueue({ posted.addLast(it) }) { _, _ -> failures++ }
        repeat(100) { index -> queue.submit { operations.add("show:$index") } }
        queue.submit { operations.add("call:muted") }
        queue.submit { throw IllegalArgumentException("invalid notification") }
        queue.submit { operations.add("show:after-error") }
        assertTrue("Callers must return before UI work runs", operations.isEmpty())
        while (posted.isNotEmpty()) posted.removeFirst().run()
        assertEquals((0 until 100).map { "show:$it" } + listOf("call:muted", "show:after-error"), operations)
        assertEquals("An asynchronous platform error must not crash the UI queue", 1, failures)
    }

    @Test
    fun aStaleStopPreservesAReplacementCall() {
        val holds = CallHolds()
        holds.hold(CallMedia.Microphone, 6)
        holds.hold(CallMedia.Microphone, 7)
        assertFalse(holds.release(CallMedia.Microphone, 6))
        assertEquals(setOf(CallMedia.Microphone), holds.media())
        holds.hold(CallMedia.Camera, 8)
        assertEquals(setOf(CallMedia.Microphone, CallMedia.Camera), holds.media())
        assertTrue(holds.release(CallMedia.Microphone, 7))
        assertEquals("Stopping the voice keeps the camera's type", setOf(CallMedia.Camera), holds.media())
        assertFalse(holds.idle())
        assertTrue(holds.release(CallMedia.Camera, 8))
        assertTrue("No media left means no call blocks an update", holds.idle())
    }

    @Test
    fun everyNetworkChangeButABlockIsForwarded() {
        var refreshes = 0
        val signal = NetworkSignal { refreshes++ }
        signal.blockedChanged(true)
        assertEquals("Blocked access must not trigger a futile reconnect", 0, refreshes)
        signal.blockedChanged(false)
        assertEquals("Unblocking access must reconnect even when the network did not change", 1, refreshes)
        signal.available()
        signal.linkChanged()
        signal.lost()
        assertEquals(4, refreshes)
    }
}
