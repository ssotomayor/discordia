package com.gromi.app.platform

import android.app.Notification
import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.PendingIntent
import android.app.Service
import android.content.Context
import android.content.Intent
import android.content.pm.ServiceInfo
import android.net.Uri
import android.os.Build
import android.os.Handler
import android.os.IBinder
import android.os.Looper
import android.os.PowerManager
import android.util.Log
import com.gromi.app.GromiApp
import com.gromi.app.R
import com.gromi.app.core.CallMedia
import com.gromi.app.core.CallNotice
import java.lang.ref.WeakReference
import java.util.concurrent.ConcurrentHashMap
import java.util.concurrent.atomic.AtomicLong
import kotlinx.coroutines.CompletableDeferred
import kotlinx.coroutines.withTimeoutOrNull

/** Keeps a call's media alive with the app in the background; START_NOT_STICKY, so a forced stop never resumes capture. */
class CallService : Service() {
    private val handler = Handler(Looper.getMainLooper())
    private var wakeLock: PowerManager.WakeLock? = null
    @Volatile private var activeTypes = 0
    private var callAudio: CallAudio? = null
    private val renewWakeLock = object : Runnable {
        override fun run() {
            wakeLock?.acquire(10 * 60 * 1000L)
            handler.postDelayed(this, 5 * 60 * 1000L)
        }
    }

    override fun onCreate() {
        super.onCreate()
        current = WeakReference(this)
    }

    // A cold or unlabelled service still names its buttons, in English.
    private fun label(text: String?, fallback: String): String = text?.takeIf { it.isNotEmpty() } ?: fallback

    private fun actionIntent(token: String, code: Int): PendingIntent {
        val intent = Intent(this, CallService::class.java)
            .putExtra(EXTRA_PROCESS, processToken)
            .setAction(ACTION_CONTROL)
            .setData(Uri.Builder().scheme("gromi-call").authority("control").appendPath(token).appendPath(code.toString()).build())
            .putExtra(EXTRA_TOKEN, token).putExtra(EXTRA_CODE, code)
        return PendingIntent.getService(this, code, intent, PendingIntent.FLAG_IMMUTABLE or PendingIntent.FLAG_UPDATE_CURRENT)
    }

    @Suppress("DEPRECATION")
    private fun notification(types: Int): Notification {
        val controls = notice
        val microphone = types and ServiceInfo.FOREGROUND_SERVICE_TYPE_MICROPHONE != 0
        val camera = types and ServiceInfo.FOREGROUND_SERVICE_TYPE_CAMERA != 0
        val projection = types and ServiceInfo.FOREGROUND_SERVICE_TYPE_MEDIA_PROJECTION != 0
        val muted = controls?.muted == true
        val deafened = controls?.deafened == true
        val manager = getSystemService(Context.NOTIFICATION_SERVICE) as NotificationManager
        manager.createNotificationChannel(NotificationChannel(CHANNEL, label(controls?.channel, "Calls and sharing"), NotificationManager.IMPORTANCE_LOW))
        val launch = packageManager.getLaunchIntentForPackage(packageName)
        val builder = Notification.Builder(this, CHANNEL)
            .setContentTitle(getString(R.string.app_name))
            .setContentText(
                listOfNotNull(
                    label(controls?.voice, "Voice call").takeIf { microphone },
                    label(controls?.camera, "Camera active").takeIf { camera },
                    label(controls?.screen, "Sharing your screen").takeIf { projection },
                    label(controls?.deafenedStatus, "Call audio muted").takeIf { microphone && deafened },
                    label(controls?.mutedStatus, "Microphone muted").takeIf { microphone && muted && !deafened },
                ).joinToString(" · "),
            )
            .setContentIntent(launch?.let { PendingIntent.getActivity(this, 0, it, PendingIntent.FLAG_IMMUTABLE or PendingIntent.FLAG_UPDATE_CURRENT) })
            .setSmallIcon(R.drawable.ic_notification)
            .setColor(0xFFFFD21A.toInt())
            .setCategory(Notification.CATEGORY_CALL)
            .setVisibility(Notification.VISIBILITY_PRIVATE)
            .setOnlyAlertOnce(true)
            .setOngoing(true)
        val token = controls?.token?.takeIf { it.isNotEmpty() }
        if (microphone && token != null) {
            builder.addAction(
                Notification.Action.Builder(
                    if (muted) R.drawable.ic_call_mic_off else R.drawable.ic_call_mic,
                    label(controls?.mute, if (muted) "Unmute mic" else "Mute mic"),
                    if (deafened) null else actionIntent(token, if (muted) 2 else 1),
                ).build(),
            )
            builder.addAction(
                Notification.Action.Builder(
                    if (deafened) R.drawable.ic_call_sound_off else R.drawable.ic_call_sound,
                    label(controls?.sound, if (deafened) "Unmute call audio" else "Mute call audio"),
                    actionIntent(token, if (deafened) 4 else 3),
                ).build(),
            )
            val hangup = actionIntent(token, 5)
            // CallStyle rejects updates racing the system's removal of foreground status.
            builder.addAction(Notification.Action.Builder(R.drawable.ic_call_end, label(controls?.hangup, "End call"), hangup).build())
        }
        return builder.build()
    }

    private fun refreshNotification() {
        if (activeTypes == 0) return
        try {
            (getSystemService(Context.NOTIFICATION_SERVICE) as NotificationManager).notify(NOTIFICATION_ID, notification(activeTypes))
        } catch (error: SecurityException) {
            Log.w(TAG, "Notification permission changed", error)
        }
    }

    override fun onBind(intent: Intent?): IBinder? = null

    override fun onStartCommand(intent: Intent?, flags: Int, startId: Int): Int {
        // Android may redeliver a pending start after a crash, without the owning call.
        if (intent == null || intent.getStringExtra(EXTRA_PROCESS) != processToken) {
            stopSelfResult(startId)
            return START_NOT_STICKY
        }
        if (intent.action == ACTION_CONTROL) {
            if (activeTypes == 0) {
                stopSelf()
                return START_NOT_STICKY
            }
            val token = intent.getStringExtra(EXTRA_TOKEN)
            val action = NotificationRules.callAction(intent.getIntExtra(EXTRA_CODE, 0))
            if (token != null && token == notice?.token && action != null) {
                try {
                    (application as GromiApp).events.onCallAction(token, action)
                } catch (error: Exception) {
                    Log.w(TAG, "Call controls are unavailable", error)
                }
            }
            return START_NOT_STICKY
        }
        val request = intent.getLongExtra(EXTRA_REQUEST, 0L)
        val types = foregroundTypes(intent)
        if (types == 0) {
            report(request, false)
            stopSelf()
            return START_NOT_STICKY
        }
        try {
            val notification = notification(types)
            if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.Q) {
                startForeground(NOTIFICATION_ID, notification, types)
            } else {
                startForeground(NOTIFICATION_ID, notification)
            }
            activeTypes = types
            holdCallAudio(types and ServiceInfo.FOREGROUND_SERVICE_TYPE_MICROPHONE != 0)
            if (wakeLock == null) {
                wakeLock = (getSystemService(Context.POWER_SERVICE) as PowerManager)
                    .newWakeLock(PowerManager.PARTIAL_WAKE_LOCK, "gromi:call-media")
                    .apply { setReferenceCounted(false) }
                renewWakeLock.run()
            }
            report(request, true)
        } catch (error: Exception) {
            Log.w(TAG, "Android refused the call foreground service", error)
            report(request, false)
            // A rejected camera/projection addition must not drop an existing call.
            if (activeTypes == 0) stopSelf()
        }
        return START_NOT_STICKY
    }

    private fun foregroundTypes(intent: Intent?): Int {
        var types = 0
        if (intent?.getBooleanExtra(EXTRA_MICROPHONE, false) == true) types = types or ServiceInfo.FOREGROUND_SERVICE_TYPE_MICROPHONE
        if (intent?.getBooleanExtra(EXTRA_CAMERA, false) == true) types = types or ServiceInfo.FOREGROUND_SERVICE_TYPE_CAMERA
        if (intent?.getBooleanExtra(EXTRA_PROJECTION, false) == true) types = types or ServiceInfo.FOREGROUND_SERVICE_TYPE_MEDIA_PROJECTION
        return types
    }

    /** Android's call audio is held exactly while a call holds the microphone. */
    private fun holdCallAudio(microphone: Boolean) {
        if (microphone && callAudio == null) {
            callAudio = CallAudio(this) { (application as GromiApp).events }.also { it.start() }
        } else if (!microphone) {
            callAudio?.stop()
            callAudio = null
        }
    }

    override fun onDestroy() {
        if (current?.get() === this) current = null
        holdCallAudio(false)
        activeTypes = 0
        handler.removeCallbacks(renewWakeLock)
        wakeLock?.let { if (it.isHeld) it.release() }
        wakeLock = null
        super.onDestroy()
    }

    companion object {
        const val CHANNEL = "gromi-call-media"
        private const val NOTIFICATION_ID = 41
        private const val ACTION_CONTROL = "com.gromi.app.CALL_CONTROL"
        private val processToken = java.util.UUID.randomUUID().toString()
        private const val EXTRA_PROCESS = "process"
        private const val EXTRA_TOKEN = "token"
        private const val EXTRA_CODE = "code"
        private const val EXTRA_REQUEST = "request"
        private const val EXTRA_MICROPHONE = "microphone"
        private const val EXTRA_CAMERA = "camera"
        private const val EXTRA_PROJECTION = "projection"
        private const val START_TIMEOUT_MS = 10_000L

        @Volatile private var current: WeakReference<CallService>? = null
        @Volatile private var notice: CallNotice? = null
        private val starts = ConcurrentHashMap<Long, CompletableDeferred<Boolean>>()
        private val requests = AtomicLong()
        private val main = Handler(Looper.getMainLooper())

        private val handoff = CallHandoff()

        // A route change replaces its microphone hold after dropping the failed route.
        // Stopping the service in that gap makes a background restart illegal.
        private fun release(context: Context) {
            val ticket = handoff.pendingStop()
            main.postDelayed({
                handoff.stopIfIdle(ticket) {
                    current?.get()?.activeTypes = 0
                    context.stopService(Intent(context, CallService::class.java))
                }
            }, 1_000L)
        }

        private fun report(request: Long, started: Boolean) {
            starts[request]?.complete(started)
        }

        private fun intent(context: Context, media: Set<CallMedia>, request: Long) = Intent(context, CallService::class.java)
            .putExtra(EXTRA_PROCESS, processToken)
            .putExtra(EXTRA_MICROPHONE, CallMedia.Microphone in media)
            .putExtra(EXTRA_CAMERA, CallMedia.Camera in media)
            .putExtra(EXTRA_PROJECTION, CallMedia.MediaProjection in media)
            .putExtra(EXTRA_REQUEST, request)

        /** Runs the service for exactly [media], an empty set stopping it; true once Android accepted the types. */
        suspend fun hold(context: Context, media: Set<CallMedia>): Boolean {
            if (media.isEmpty()) {
                release(context)
                return true
            }
            val reuse = handoff.resume {
                media == setOf(CallMedia.Microphone) &&
                    current?.get()?.activeTypes == ServiceInfo.FOREGROUND_SERVICE_TYPE_MICROPHONE
            }
            if (reuse) return true
            val request = requests.incrementAndGet()
            val ready = CompletableDeferred<Boolean>()
            starts[request] = ready
            try {
                try {
                    context.startForegroundService(intent(context, media, request))
                } catch (error: Exception) {
                    Log.w(TAG, "Could not start the call foreground service", error)
                    return false
                }
                return withTimeoutOrNull(START_TIMEOUT_MS) { ready.await() } ?: false
            } finally {
                starts.remove(request)
            }
        }

        /** [hold] without waiting, for a stop that narrows the types. */
        fun narrow(context: Context, media: Set<CallMedia>) {
            try {
                if (media.isEmpty()) {
                    release(context)
                } else {
                    handoff.resume { context.startForegroundService(intent(context, media, 0L)) }
                }
            } catch (error: Exception) {
                Log.w(TAG, "Could not update the call foreground service", error)
            }
        }

        fun updateNotice(value: CallNotice?) {
            main.post {
                notice = value
                current?.get()?.refreshNotification()
            }
        }
    }
}
