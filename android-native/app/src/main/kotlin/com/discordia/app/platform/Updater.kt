package com.discordia.app.platform

import android.app.Activity
import android.app.PendingIntent
import android.content.BroadcastReceiver
import android.content.Context
import android.content.Intent
import android.content.pm.PackageInfo
import android.content.pm.PackageInstaller
import android.content.pm.PackageManager
import android.net.Uri
import android.os.Build
import android.provider.Settings
import android.util.Log
import com.discordia.app.BuildConfig
import com.discordia.app.core.PlatformError
import com.discordia.app.core.PlatformException
import java.io.File
import java.util.concurrent.ConcurrentHashMap
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.channels.Channel
import kotlinx.coroutines.sync.Mutex
import kotlinx.coroutines.withContext

/** Checks that need no Android object; `DioxusUpdater.kt` made each of them. */
object UpdateRules {
    const val PACKAGE = "com.discordia.app"
    const val APK = "Discordia-android-arm64.apk"

    /** The downloader writes only `updates/<APK>`; anything else handed in is refused. */
    fun validFile(file: File, updates: File): Boolean {
        val canonical = file.canonicalFile
        return canonical.parentFile == updates.canonicalFile && canonical.name == APK && canonical.isFile
    }

    fun acceptsVersion(update: Long, expected: Long, installed: Long): Boolean = update == expected && expected > installed

    fun sameSigner(installed: Set<String>, update: Set<String>): Boolean = installed.isNotEmpty() && installed == update
}

/** Installs a verified release APK through a PackageInstaller session; never in a debug build or another package. */
class Updater(
    private val context: Context,
    private val bridge: ActivityBridge,
    private val canInstall: () -> Boolean,
) {
    private val lock = Mutex()
    @Volatile private var session: Int? = null

    fun installedVersion(): Long? {
        if (BuildConfig.DEBUG || context.packageName != UpdateRules.PACKAGE) return null
        return version(packageInfo(context.packageName, 0))
    }

    suspend fun install(path: String, expectedVersion: Long): Boolean {
        if (BuildConfig.DEBUG || context.packageName != UpdateRules.PACKAGE || !lock.tryLock()) {
            throw PlatformException(PlatformError.Unavailable, "Android update installation is unavailable.")
        }
        try {
            val file = withContext(Dispatchers.IO) { verify(path, expectedVersion) }
            val packages = context.packageManager
            if (!packages.canRequestPackageInstalls()) {
                val settings = Intent(Settings.ACTION_MANAGE_UNKNOWN_APP_SOURCES, Uri.parse("package:${context.packageName}"))
                bridge.startForResult(settings)
                if (!packages.canRequestPackageInstalls()) return false
            }
            if (!canInstall()) throw PlatformException(PlatformError.Busy, "Finish your call before installing. The download is ready.")
            return commit(file)
        } catch (error: PlatformException) {
            throw error
        } catch (error: CancellationException) {
            throw error
        } catch (error: Exception) {
            throw PlatformException(PlatformError.Failed, error.message ?: "Android could not install the update.")
        } finally {
            abandon()
            lock.unlock()
        }
    }

    fun cancel() {
        abandon()
    }

    private fun verify(path: String, expectedVersion: Long): File {
        val installer = context.packageManager.packageInstaller
        for (orphan in installer.mySessions) {
            try {
                installer.abandonSession(orphan.sessionId)
            } catch (_: Exception) {
            }
        }
        val file = File(path).canonicalFile
        require(UpdateRules.validFile(file, File(context.noBackupFilesDir, "discordia/updates"))) { "Invalid Android update file." }
        // Android 9 and 10 read an archive's certificates only for GET_SIGNATURES: alone, the newer flag answers none.
        val flags = signaturesFlag() or if (Build.VERSION.SDK_INT >= 28) PackageManager.GET_SIGNING_CERTIFICATES else 0
        val installed = packageInfo(context.packageName, flags)
        val update = archiveInfo(file.path, flags) ?: error("Invalid Android update package.")
        require(update.packageName == context.packageName) { "The update belongs to another app." }
        require(UpdateRules.acceptsVersion(version(update), expectedVersion, version(installed))) { "The update version is not newer." }
        require(UpdateRules.sameSigner(certificates(installed), certificates(update))) { "The update signing certificate does not match." }
        return file
    }

    private suspend fun commit(file: File): Boolean {
        val installer = context.packageManager.packageInstaller
        val params = PackageInstaller.SessionParams(PackageInstaller.SessionParams.MODE_FULL_INSTALL)
        params.setAppPackageName(context.packageName)
        params.setSize(file.length())
        if (Build.VERSION.SDK_INT >= 31) params.setRequireUserAction(PackageInstaller.SessionParams.USER_ACTION_REQUIRED)
        val id = installer.createSession(params)
        session = id
        // A confirmation first, then the outcome: one session can answer twice.
        val answers = Channel<Intent>(Channel.UNLIMITED)
        outcomes[id] = answers
        try {
            // The installer writes its status into the intent, so it must be mutable; it is explicit, to our receiver.
            val flags = PendingIntent.FLAG_UPDATE_CURRENT or if (Build.VERSION.SDK_INT >= 31) PendingIntent.FLAG_MUTABLE else 0
            val status = Intent(context, UpdateStatusReceiver::class.java).putExtra(EXTRA_SESSION, id)
            val callback = PendingIntent.getBroadcast(context, id, status, flags)
            withContext(Dispatchers.IO) {
                installer.openSession(id).use { writer ->
                    writer.openWrite("base.apk", 0, file.length()).use { output ->
                        file.inputStream().use { it.copyTo(output) }
                        writer.fsync(output)
                    }
                    writer.commit(callback.intentSender)
                }
            }
            while (true) {
                val answer = answers.receive()
                val code = answer.getIntExtra(PackageInstaller.EXTRA_STATUS, PackageInstaller.STATUS_FAILURE)
                if (code == PackageInstaller.STATUS_PENDING_USER_ACTION) {
                    confirm(answer)
                    continue
                }
                session = null
                return when (code) {
                    PackageInstaller.STATUS_SUCCESS -> true
                    PackageInstaller.STATUS_FAILURE_ABORTED -> false
                    PackageInstaller.STATUS_FAILURE_STORAGE -> throw PlatformException(PlatformError.Failed, "Not enough free space to install the update.")
                    PackageInstaller.STATUS_FAILURE_INCOMPATIBLE -> throw PlatformException(PlatformError.Failed, "This update is not compatible with this device.")
                    else -> throw PlatformException(PlatformError.Failed, "Android could not install the update ($code).")
                }
            }
        } finally {
            outcomes.remove(id)
        }
    }

    @Suppress("DEPRECATION")
    private suspend fun confirm(result: Intent) {
        val confirm = result.getParcelableExtra<Intent>(Intent.EXTRA_INTENT)
            ?: throw PlatformException(PlatformError.Failed, "Android installer confirmation is unavailable.")
        withContext(Dispatchers.Main) {
            val activity: Activity? = bridge.activity()
            if (activity != null) {
                activity.startActivity(confirm)
            } else {
                context.startActivity(confirm.addFlags(Intent.FLAG_ACTIVITY_NEW_TASK))
            }
        }
    }

    private fun abandon() {
        val id = session ?: return
        session = null
        try {
            context.packageManager.packageInstaller.abandonSession(id)
        } catch (_: Exception) {
        }
    }

    @Suppress("DEPRECATION")
    private fun packageInfo(name: String, flags: Int): PackageInfo = context.packageManager.getPackageInfo(name, flags)

    @Suppress("DEPRECATION")
    private fun archiveInfo(path: String, flags: Int): PackageInfo? = context.packageManager.getPackageArchiveInfo(path, flags)

    @Suppress("DEPRECATION")
    private fun signaturesFlag(): Int = PackageManager.GET_SIGNATURES

    @Suppress("DEPRECATION")
    private fun version(info: PackageInfo): Long = if (Build.VERSION.SDK_INT >= 28) info.longVersionCode else info.versionCode.toLong()

    @Suppress("DEPRECATION")
    private fun certificates(info: PackageInfo): Set<String> =
        ((if (Build.VERSION.SDK_INT >= 28) info.signingInfo?.apkContentsSigners else null) ?: info.signatures)
            ?.map { it.toCharsString() }?.toSet() ?: emptySet()

    companion object {
        const val EXTRA_SESSION = "com.discordia.app.UPDATE_SESSION"
        private val outcomes = ConcurrentHashMap<Int, Channel<Intent>>()

        fun deliver(session: Int, intent: Intent) {
            outcomes[session]?.trySend(intent)
        }
    }
}

/** The installer's answer for a session; not exported, it is reached only through our own PendingIntent. */
class UpdateStatusReceiver : BroadcastReceiver() {
    override fun onReceive(context: Context, intent: Intent) {
        val session = intent.getIntExtra(Updater.EXTRA_SESSION, -1)
        if (session < 0) {
            Log.w(TAG, "Update status without a session")
            return
        }
        Updater.deliver(session, intent)
    }
}
