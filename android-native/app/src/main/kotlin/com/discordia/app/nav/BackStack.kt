package com.discordia.app.nav

import java.util.TreeMap

/** `mobile_back.rs`: the highest priority wins, and among equals the one registered last. */
object BackPriority {
    const val SCREEN = 100
    const val CONTENT = 200
    const val SOCIAL_CHAT = 300
    const val OVERLAY = 500
    const val SETTINGS = 1000
    const val IMAGE_VIEWER = SETTINGS + 1
}

class BackStack {
    private data class Key(val priority: Int, val id: Long) : Comparable<Key> {
        override fun compareTo(other: Key): Int =
            compareValuesBy(this, other, Key::priority, Key::id)
    }

    private val handlers = TreeMap<Key, () -> Unit>()
    private var next = 0L

    /** Told whenever a handler comes or goes, so the system callback can follow. */
    var onChange: (() -> Unit)? = null

    fun newId(): Long = next++

    fun set(priority: Int, id: Long, handler: (() -> Unit)?) {
        val key = Key(priority, id)
        if (handler != null) handlers[key] = handler else handlers.remove(key)
        onChange?.invoke()
    }

    fun current(): (() -> Unit)? = handlers.lastEntry()?.value
}
