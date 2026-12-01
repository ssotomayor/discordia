package com.discordia.app.platform

/**
 * The core calls from its own threads and must not wait on a UI that Android may have suspended,
 * so notification work is posted; one failing operation must not stop the ones queued after it.
 */
class UiQueue(private val post: (Runnable) -> Unit, private val warn: (String, Exception) -> Unit) {
    fun submit(action: () -> Unit) {
        post(Runnable {
            try {
                action()
            } catch (error: Exception) {
                warn("Background notification operation failed", error)
            }
        })
    }
}
