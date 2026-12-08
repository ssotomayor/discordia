package com.discordia.app.platform

import android.Manifest
import android.app.Activity
import android.app.Application
import android.content.ClipData
import android.content.ClipboardManager
import android.content.Context
import android.content.Intent
import android.content.pm.PackageManager
import android.media.projection.MediaProjectionManager
import android.net.Uri
import android.os.Build
import android.os.Handler
import android.os.Looper
import android.provider.Settings
import android.util.Log
import com.discordia.app.core.AppPermission
import com.discordia.app.core.CallMedia
import com.discordia.app.core.CallNotice
import com.discordia.app.core.ClipboardContent
import com.discordia.app.core.DmAlert
import com.discordia.app.core.NotificationLabels
import com.discordia.app.core.NotificationState
import com.discordia.app.core.DocumentPicks
import com.discordia.app.core.Platform
import com.discordia.app.core.PlatformError
import com.discordia.app.core.PlatformEvents
import com.discordia.app.core.PlatformException
import java.io.ByteArrayOutputStream
import java.io.File
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext

internal const val TAG = "Discordia"

/** Application-scoped; only prompts, pickers, consent and install confirmation borrow the Activity. */
class AndroidPlatform(
    private val app: Application,
    private val scope: CoroutineScope,
    private val events: () -> PlatformEvents,
) : Platform {
    val bridge = ActivityBridge()
    private val main = Handler(Looper.getMainLooper())
    private val ui = UiQueue({ main.post(it) }) { message, error -> Log.w(TAG, message, error) }
    private val holds = CallHolds()
    private val updater = Updater(app, bridge) { holds.idle() }
    private val drive = DriveAuth(bridge)
    private val documents = Documents(app, bridge)

    // Fetched on the main thread: some releases need a Looper to construct it, and the core calls from its own.
    private val clipboard = app.getSystemService(Context.CLIPBOARD_SERVICE) as ClipboardManager

    @Volatile private var permissionPending = false
    @Volatile private var settingsPending = false
    @Volatile private var screenGrant: Intent? = null

    private fun privateDir(base: File): String = File(base, "discordia").apply { mkdirs() }.absolutePath

    override fun configDir(): String = privateDir(app.noBackupFilesDir)
    override fun cacheDir(): String = privateDir(app.cacheDir)
    override fun systemLanguage(): String = app.resources.configuration.locales[0].toLanguageTag()

    // Android picks what opens it: the app that claims the link, else the browser.
    override fun openExternal(url: String) {
        main.post {
            val intent = Intent(Intent.ACTION_VIEW, Uri.parse(url))
            try {
                val activity = bridge.activity()
                if (activity != null) activity.startActivity(intent) else app.startActivity(intent.addFlags(Intent.FLAG_ACTIVITY_NEW_TASK))
            } catch (error: Exception) {
                Log.w(TAG, "Nothing on this phone opens the link", error)
            }
        }
    }

    override suspend fun moveTaskToBack() {
        withContext(Dispatchers.Main) {
            val activity = bridge.activity() ?: throw PlatformException(PlatformError.NoActivity, ActivityBridge.NO_ACTIVITY)
            activity.moveTaskToBack(true)
        }
    }

    private fun manifestName(permission: AppPermission): String? = when (permission) {
        AppPermission.Microphone -> Manifest.permission.RECORD_AUDIO
        AppPermission.Camera -> Manifest.permission.CAMERA
        AppPermission.Notifications -> if (Build.VERSION.SDK_INT >= 33) Manifest.permission.POST_NOTIFICATIONS else null
    }

    override fun permissionGranted(permission: AppPermission): Boolean {
        val name = manifestName(permission) ?: return true
        return app.checkSelfPermission(name) == PackageManager.PERMISSION_GRANTED
    }

    // Asked on use, never on entry: a refusal must not keep anyone from chatting.
    override suspend fun requestPermission(permission: AppPermission): Boolean {
        if (permissionGranted(permission)) return true
        val name = manifestName(permission) ?: return true
        val notifications = permission == AppPermission.Notifications
        // Android lets an app ask twice; the unprompted ask must know this one was spent.
        val granted = bridge.requestPermission(name) {
            if (notifications) Notifier.preferences(app).edit().putBoolean("asked", true).apply()
        }
        if (notifications) Notifier.reportPlatform(app, events())
        return granted
    }

    // Asked on its own, before the capture starts, so a share reads as live only once the person agreed.
    override suspend fun requestScreenCapture(): Boolean {
        val manager = app.getSystemService(Context.MEDIA_PROJECTION_SERVICE) as MediaProjectionManager
        val result = bridge.startForResult(manager.createScreenCaptureIntent())
        val grant = result.data?.takeIf { result.resultCode == Activity.RESULT_OK }
        screenGrant = grant
        return grant != null
    }

    /** The consent [requestScreenCapture] got, handed over once: a projection starts from it only once. */
    fun takeScreenGrant(): Intent? = screenGrant.also { screenGrant = null }

    fun hasScreenGrant(): Boolean = screenGrant != null

    /** The camera and screen capturers the core starts and stops by slot. */
    val capturers by lazy { Capturers(app, this) }

    override suspend fun startCallService(media: CallMedia, slot: Long): Boolean {
        holds.hold(media, slot)
        val started = CallService.hold(app, holds.media())
        if (!started && holds.release(media, slot)) CallService.narrow(app, holds.media())
        return started
    }

    override fun stopCallService(media: CallMedia, slot: Long) {
        if (holds.release(media, slot)) CallService.narrow(app, holds.media())
    }

    override fun updateCallNotification(notice: CallNotice?) = CallService.updateNotice(notice)

    override fun setNotificationAccount(account: String, labels: NotificationLabels) = ui.submit {
        if (Notifier.liveAccount != account) {
            Notifier.cancelAll(app)
            Notifier.viewedPeer = null
        }
        Notifier.liveAccount = account.takeIf { NotificationRules.validKey(it) }
        Notifier.saveLabels(app, labels)
        Notifier.ensureChannels(app)
        if (Notifier.liveAccount != null) askUnprompted()
    }

    // An account is the first moment there is anything to be told about.
    private fun askUnprompted() {
        if (Build.VERSION.SDK_INT < 33) return
        val preferences = Notifier.preferences(app)
        val granted = permissionGranted(AppPermission.Notifications)
        if (!NotificationRules.asksUnprompted(NotificationRules.wanted(preferences), preferences.getBoolean("asked", false), Build.VERSION.SDK_INT, granted)) return
        scope.launch {
            try {
                bridge.requestPermission(Manifest.permission.POST_NOTIFICATIONS) {
                    preferences.edit().putBoolean("asked", true).apply()
                    permissionPending = true
                }
            } catch (error: PlatformException) {
                Log.i(TAG, "Notification permission not asked: ${error.message}")
            }
            notificationPromptReturned()
        }
    }

    private fun notificationPromptReturned() {
        val wasPending = permissionPending
        permissionPending = false
        Notifier.reportPlatform(app, events())
        if (wasPending) events().onNotificationSettingsChanged()
    }

    override fun clearNotificationAccount(account: String) = ui.submit {
        if (Notifier.liveAccount == account) {
            Notifier.cancelAll(app)
            Notifier.liveAccount = null
        }
    }

    override fun notificationState(): NotificationState = NotificationRules.state(
        pending = permissionPending || settingsPending,
        wanted = NotificationRules.wanted(Notifier.preferences(app)),
        granted = Notifier.granted(app),
        appEnabled = Notifier.appEnabled(app),
        channelOn = Notifier.dmChannelOn(app),
    )

    override suspend fun enableNotifications(enabled: Boolean): NotificationState {
        val state = change(enabled)
        Notifier.reportPlatform(app, events())
        return state
    }

    private suspend fun change(enabled: Boolean): NotificationState {
        val preferences = Notifier.preferences(app)
        preferences.edit().putBoolean("enabled", enabled).apply()
        if (!enabled) {
            withContext(Dispatchers.Main) { Notifier.cancelAll(app) }
            return notificationState()
        }
        if (!Notifier.granted(app)) {
            val rationale = withContext(Dispatchers.Main) {
                bridge.resumedActivity()?.shouldShowRequestPermissionRationale(Manifest.permission.POST_NOTIFICATIONS) == true
            }
            if (!preferences.getBoolean("asked", false) || rationale) {
                try {
                    bridge.requestPermission(Manifest.permission.POST_NOTIFICATIONS) {
                        preferences.edit().putBoolean("asked", true).apply()
                        permissionPending = true
                    }
                } catch (error: PlatformException) {
                    Log.i(TAG, "Notification permission not asked: ${error.message}")
                }
                notificationPromptReturned()
                return notificationState()
            }
        }
        if (notificationState() == NotificationState.Blocked) openNotificationSettings()
        return notificationState()
    }

    private suspend fun openNotificationSettings() {
        withContext(Dispatchers.Main) { openSettingsNow() }
    }

    private fun openSettingsNow() {
        val activity = bridge.resumedActivity() ?: return
        settingsPending = true
        try {
            val globalBlocked = !Notifier.appEnabled(app) || !Notifier.granted(app)
            val intent = Intent(if (globalBlocked) Settings.ACTION_APP_NOTIFICATION_SETTINGS else Settings.ACTION_CHANNEL_NOTIFICATION_SETTINGS)
                .putExtra(Settings.EXTRA_APP_PACKAGE, app.packageName)
            if (!globalBlocked) intent.putExtra(Settings.EXTRA_CHANNEL_ID, Notifier.DM_CHANNEL)
            activity.startActivity(intent)
        } catch (error: Exception) {
            Log.w(TAG, "Notification settings unavailable", error)
            settingsPending = false
        }
    }

    override fun showDmNotification(alert: DmAlert) = ui.submit {
        if (alert.account != Notifier.liveAccount || !NotificationRules.validKey(alert.peer)) return@submit
        if (notificationState() != NotificationState.Enabled) return@submit
        // The visible app already plays its DM sound; Android owns background alerts.
        if (Notifier.resumed) return@submit
        Notifier.showDm(app, alert)
    }

    override fun dismissDmNotification(peer: String) = ui.submit {
        val viewed = peer.takeIf { NotificationRules.validKey(it) }
        Notifier.viewedPeer = viewed
        val owner = Notifier.liveAccount
        if (Notifier.resumed && owner != null && viewed != null) Notifier.dismissDm(app, owner, viewed)
    }

    override fun dismissReadDmNotification(account: String, peer: String, at: Long) = ui.submit {
        if (account != Notifier.liveAccount || !NotificationRules.validKey(peer)) return@submit
        Notifier.dismissRead(app, account, peer, at)
    }

    override fun requestPushToken() = Notifier.requestToken(app, events)

    override fun pushAvailable(): Boolean = Notifier.pushAvailable(app)

    override fun copyText(text: String): Boolean {
        clipboard.setPrimaryClip(ClipData.newPlainText("", text))
        return true
    }

    override fun readClipboard(): ClipboardContent {
        val clip = clipboard.primaryClip ?: return ClipboardContent(null, false)
        if (clip.itemCount == 0) return ClipboardContent(null, false)
        val item = clip.getItemAt(0)
        return when {
            item.text != null -> ClipboardContent(item.text.toString(), false)
            item.uri != null && clip.description.hasMimeType("image/*") -> ClipboardContent(null, true)
            else -> ClipboardContent(null, false)
        }
    }

    override fun readClipboardImage(): ByteArray {
        val clip = clipboard.primaryClip ?: throw failed("No clipboard image")
        if (clip.itemCount == 0 || !clip.description.hasMimeType("image/*")) throw failed("No clipboard image")
        val uri = clip.getItemAt(0).uri ?: throw failed("No clipboard image")
        if (uri.scheme != "content") throw failed("Unsupported clipboard image")
        return try {
            app.contentResolver.openInputStream(uri)?.use { input ->
                val output = ByteArrayOutputStream()
                DocumentRules.copyBounded(input, output, CLIPBOARD_IMAGE_BYTES)
                output.toByteArray()
            } ?: throw failed("Clipboard image unavailable")
        } catch (error: IllegalArgumentException) {
            throw failed("Clipboard image exceeds 2 MiB")
        }
    }

    override suspend fun pickDocument(extensions: List<String>): String? = documents.pick(extensions)
    override suspend fun pickDocuments(extensions: List<String>, max: Int): DocumentPicks = documents.pickMany(extensions, max)
    override suspend fun withDirectDocument(send: suspend (UInt, String) -> Unit): Boolean =
        documents.withDirectDocument(send)
    override suspend fun saveDirectDocument(name: String, path: String): Boolean =
        documents.saveDirectDocument(name, path)

    override suspend fun saveDocument(name: String, bytes: ByteArray): Boolean = documents.save(name, bytes)

    override fun installedVersion(): Long? = updater.installedVersion()

    override suspend fun installUpdate(path: String, version: Long): Boolean = updater.install(path, version)

    override fun cancelUpdate() = updater.cancel()

    override suspend fun driveAccessToken(): String = drive.accessToken()

    override fun vaultPassphrase(): ByteArray = try {
        Vault.passphrase(File(configDir()))
    } catch (error: VaultException) {
        throw failed(error.message ?: "The identity vault could not be opened.")
    } catch (error: Exception) {
        throw failed("Android system call failed: ${error.message}")
    }

    /** From `MainActivity`; the intent is consumed so a recreated Activity does not open it again. */
    fun openFromNotification(intent: Intent?) {
        val uri = intent?.data ?: return
        if (intent.action != Intent.ACTION_VIEW) return
        when (val tap = NotificationRules.tap(uri.scheme, uri.authority, uri.pathSegments)) {
            is Tap.Dm -> events().onDmNotificationOpened(tap.account, tap.peer)
            is Tap.Mention -> events().onMentionNotificationOpened(tap.tap)
            null -> return
        }
        intent.data = null
    }

    fun onResume(host: ActivityHost) {
        bridge.resumed(host, true)
        Notifier.resumed = true
        val returnedFromSettings = settingsPending
        settingsPending = false
        Notifier.reportPlatform(app, events())
        if (returnedFromSettings) events().onNotificationSettingsChanged()
        val owner = Notifier.liveAccount
        val viewed = Notifier.viewedPeer
        if (owner != null && viewed != null) Notifier.dismissDm(app, owner, viewed)
        events().onAppVisibility(true)
    }

    fun onPause(host: ActivityHost) {
        events().onAppVisibility(false)
        Notifier.resumed = false
        bridge.resumed(host, false)
    }

    private fun failed(message: String) = PlatformException(PlatformError.Failed, message)

    private companion object {
        const val CLIPBOARD_IMAGE_BYTES = 2_097_152
    }
}
