package com.discordia.app.platform

import android.app.Activity
import android.content.ActivityNotFoundException
import android.content.Intent
import androidx.activity.result.ActivityResult
import androidx.activity.result.IntentSenderRequest
import com.discordia.app.core.PlatformError
import com.discordia.app.core.PlatformException
import java.lang.ref.WeakReference
import kotlinx.coroutines.CompletableDeferred
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.sync.Mutex
import kotlinx.coroutines.sync.withLock
import kotlinx.coroutines.withContext

/** The Activity's result launchers, registered before it starts, as the Activity Result API requires. */
interface ActivityHost {
    val activity: Activity
    fun launchPermission(permission: String)
    fun launchForResult(intent: Intent)
    fun launchIntentSender(request: IntentSenderRequest)
}

/**
 * Lends the current Activity to application-scoped work that needs one. A result reaches the
 * waiter even when a recreated Activity's launcher receives it, because waiters live here.
 */
class ActivityBridge {
    @Volatile private var host: WeakReference<ActivityHost>? = null
    @Volatile private var resumed = false

    private val permission = Slot<Boolean>()
    private val result = Slot<ActivityResult>()
    private val sender = Slot<ActivityResult>()

    fun attach(value: ActivityHost) {
        host = WeakReference(value)
    }

    fun resumed(value: ActivityHost, isResumed: Boolean) {
        if (host?.get() === value) resumed = isResumed
    }

    /** Only an Activity going for good fails its waiters; a recreated one delivers their results. */
    fun detach(value: ActivityHost, finishing: Boolean) {
        if (host?.get() !== value) return
        host = null
        resumed = false
        if (finishing) {
            val gone = PlatformException(PlatformError.NoActivity, NO_ACTIVITY)
            permission.fail(gone)
            result.fail(gone)
            sender.fail(gone)
        }
    }

    fun activity(): Activity? = host?.get()?.activity

    fun resumedActivity(): Activity? = if (resumed) activity() else null

    fun onPermissionResult(granted: Boolean) = permission.complete(granted)
    fun onActivityResult(value: ActivityResult) = result.complete(value)
    fun onIntentSenderResult(value: ActivityResult) = sender.complete(value)

    suspend fun requestPermission(name: String, onLaunch: () -> Unit = {}): Boolean =
        permission.launch(onLaunch) { it.launchPermission(name) }

    suspend fun startForResult(intent: Intent): ActivityResult = result.launch {
        it.launchForResult(intent)
    }

    suspend fun startIntentSender(request: IntentSenderRequest): ActivityResult = sender.launch {
        it.launchIntentSender(request)
    }

    private inner class Slot<T> {
        private val lock = Mutex()
        @Volatile private var waiter: CompletableDeferred<T>? = null

        fun complete(value: T) {
            waiter?.complete(value)
        }

        fun fail(error: Throwable) {
            waiter?.completeExceptionally(error)
        }

        suspend fun launch(onLaunch: () -> Unit = {}, start: (ActivityHost) -> Unit): T = lock.withLock {
            val pending = CompletableDeferred<T>()
            waiter = pending
            try {
                withContext(Dispatchers.Main.immediate) {
                    val current = host?.get()?.takeIf { resumed }
                        ?: throw PlatformException(PlatformError.NoActivity, NO_ACTIVITY)
                    try {
                        start(current)
                    } catch (error: ActivityNotFoundException) {
                        throw PlatformException(PlatformError.Unavailable, "Nothing on this phone can do that.")
                    }
                    onLaunch()
                }
                pending.await()
            } finally {
                waiter = null
            }
        }
    }

    companion object {
        const val NO_ACTIVITY = "Open Discordia and try again."
    }
}
