package com.gromi.app.core

/**
 * What the core asks of Android (`AndroidPlatform`); the UniFFI core (#566) calls it.
 * Callable from any thread. A failure is a [PlatformException] carrying the core's English message.
 */
interface Platform {
    /** `noBackupFilesDir/gromi`, created: a restored backup could not open the vault anyway. */
    fun configDir(): String
    fun cacheDir(): String
    fun systemLanguage(): String
    fun openExternal(url: String)
    suspend fun moveTaskToBack()

    fun permissionGranted(permission: AppPermission): Boolean
    suspend fun requestPermission(permission: AppPermission): Boolean

    /**
     * `MediaProjectionManager`'s consent, asked before a share reads as live: true granted. The
     * grant stays inside the platform layer for the capture that follows.
     */
    suspend fun requestScreenCapture(): Boolean

    /** True once Android runs the service in the foreground for [media]; [slot] guards a stale stop. */
    suspend fun startCallService(media: CallMedia, slot: Long): Boolean
    fun stopCallService(media: CallMedia, slot: Long)
    fun updateCallNotification(notice: CallNotice?)

    fun setNotificationAccount(account: String, labels: NotificationLabels)
    fun clearNotificationAccount(account: String)
    fun notificationState(): NotificationState
    suspend fun enableNotifications(enabled: Boolean): NotificationState
    fun showDmNotification(alert: DmAlert)
    fun dismissDmNotification(peer: String)
    fun dismissReadDmNotification(account: String, peer: String, at: Long)

    /** Reports the stored token through [PlatformEvents.onPushPlatform] before returning, then fetches a fresh one. */
    fun requestPushToken()
    fun pushAvailable(): Boolean

    fun copyText(text: String): Boolean
    fun readClipboard(): ClipboardContent
    fun readClipboardImage(): ByteArray

    /** A private copy of the picked file, or null when the person cancelled. The caller deletes its folder. */
    suspend fun pickDocument(extensions: List<String>): String?

    /** Private copies of at most [max] picked files; the caller deletes their folders. */
    suspend fun pickDocuments(extensions: List<String>, max: Int): DocumentPicks =
        DocumentPicks(listOfNotNull(pickDocument(extensions)), leftOut = false)
    suspend fun withDirectDocument(send: suspend (UInt, String) -> Unit): Boolean =
        throw UnsupportedOperationException("Direct file transfer")
    suspend fun saveDirectDocument(name: String, path: String): Boolean =
        throw UnsupportedOperationException("Direct file transfer")
    /** False when the person cancelled. */
    suspend fun saveDocument(name: String, bytes: ByteArray): Boolean

    /** Null in builds the updater must not touch: debug, or another package. */
    fun installedVersion(): Long?
    /** True installed, false cancelled. */
    suspend fun installUpdate(path: String, version: Long): Boolean
    fun cancelUpdate()

    suspend fun driveAccessToken(): String

    /** The vault passphrase as ASCII hex; creates the Keystore key only when no identity exists yet. */
    fun vaultPassphrase(): ByteArray
}

enum class PlatformError { NoActivity, Busy, Unavailable, Cancelled, Denied, Failed }

class PlatformException(val kind: PlatformError, message: String) : Exception(message)

enum class AppPermission { Microphone, Camera, Notifications }

enum class CallMedia { Microphone, Camera, MediaProjection }

/** Labels arrive translated; a blank one falls back to English. */
data class CallNotice(
    val token: String?,
    val muted: Boolean,
    val deafened: Boolean,
    val channel: String,
    val voice: String,
    val camera: String,
    val screen: String,
    val mute: String,
    val sound: String,
    val hangup: String,
    val mutedStatus: String,
    val deafenedStatus: String,
)

data class NotificationLabels(
    val dm: String,
    val mention: String,
    val ping: String,
    val reply: String,
    val read: String,
)

enum class NotificationState { Pending, Disabled, Enabled, Blocked }

/** `at` is the sender's clock in seconds, on the live and push paths alike, so the two dedup. */
data class DmAlert(
    val account: String,
    val peer: String,
    val sender: String,
    val message: String,
    val publicText: String,
    val silent: Boolean,
    val at: Long,
    val id: String,
)

data class ClipboardContent(val text: String?, val image: Boolean)

/** [leftOut]: more were picked than were copied. */
data class DocumentPicks(val paths: List<String>, val leftOut: Boolean, val refusal: String? = null)
