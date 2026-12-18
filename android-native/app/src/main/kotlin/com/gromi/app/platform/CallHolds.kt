package com.gromi.app.platform

import com.gromi.app.core.CallMedia

/** Which media keep the call service up, each under the slot that started it. */
class CallHolds {
    private val slots = mutableMapOf<CallMedia, Long>()

    @Synchronized
    fun hold(media: CallMedia, slot: Long) {
        slots[media] = slot
    }

    // A stop from a call that was already replaced must leave the replacement running.
    @Synchronized
    fun release(media: CallMedia, slot: Long): Boolean {
        if (slots[media] != slot) return false
        slots.remove(media)
        return true
    }

    @Synchronized
    fun media(): Set<CallMedia> = slots.keys.toSet()

    @Synchronized
    fun idle(): Boolean = slots.isEmpty()
}

// The check and the Android stop must be atomic with respect to reusing the service.
internal class CallHandoff {
    private var generation = 0L

    @Synchronized
    fun pendingStop(): Long = ++generation

    @Synchronized
    fun <T> resume(start: () -> T): T {
        generation++
        return start()
    }

    @Synchronized
    fun stopIfIdle(ticket: Long, stop: () -> Unit) {
        if (ticket == generation) {
            generation++
            stop()
        }
    }
}
