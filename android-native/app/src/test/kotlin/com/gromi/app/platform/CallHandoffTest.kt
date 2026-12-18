package com.gromi.app.platform

import org.junit.Assert.assertEquals
import org.junit.Test

class CallHandoffTest {
    @Test
    fun aReplacementOutlivesEveryEarlierStop() {
        val calls = CallHandoff()
        val old = calls.pendingStop()
        var stops = 0
        calls.resume { true }
        calls.stopIfIdle(old) { stops++ }
        assertEquals(0, stops)
        val last = calls.pendingStop()
        calls.stopIfIdle(old) { stops++ }
        repeat(2) { calls.stopIfIdle(last) { stops++ } }
        assertEquals(1, stops)
    }
}
