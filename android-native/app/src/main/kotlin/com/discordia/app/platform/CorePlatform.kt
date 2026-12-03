package com.discordia.app.platform

import com.discordia.app.core.AppPermission
import com.discordia.app.core.CallMedia
import com.discordia.app.core.CallNotice
import com.discordia.app.core.DmAlert
import com.discordia.app.core.NotificationLabels
import com.discordia.app.core.PlatformException
import com.discordia.app.ffi.CoreException
import com.discordia.app.ffi.ScreenSize
import kotlinx.coroutines.CancellationException
import com.discordia.app.ffi.AppPermission as FfiAppPermission
import com.discordia.app.ffi.CallMedia as FfiCallMedia
import com.discordia.app.ffi.CallNotice as FfiCallNotice
import com.discordia.app.ffi.CameraDevice as FfiCameraDevice
import com.discordia.app.ffi.DmAlert as FfiDmAlert
import com.discordia.app.ffi.NotificationLabels as FfiNotificationLabels
import com.discordia.app.ffi.Platform as FfiPlatform

/**
 * What the Rust core asks of Android, answered by [AndroidPlatform]. The folders are the Dioxus
 * build's, where existing installs keep their keys, and the vault is `android.rs`'s byte for byte.
 * The core calls from its own threads, never the main one; the suspending calls run where UniFFI puts them.
 */
class CorePlatform(private val platform: AndroidPlatform) : FfiPlatform {
    override fun configDir(): String = platform.configDir()
    override fun cacheDir(): String = platform.cacheDir()
    override fun systemLanguage(): String = platform.systemLanguage()

    // `Vault.passphrase` reads and writes `vault.backend`; the core only checks the answer's shape.
    override fun vaultPassphrase(): ByteArray = answered { platform.vaultPassphrase() }

    override fun permissionGranted(permission: FfiAppPermission): Boolean =
        answered { platform.permissionGranted(permission.app()) }

    override suspend fun requestPermission(permission: FfiAppPermission): Boolean =
        answered { platform.requestPermission(permission.app()) }

    override suspend fun startCallService(media: FfiCallMedia, slot: Long): Boolean =
        answered { platform.startCallService(media.app(), slot) }

    override fun stopCallService(media: FfiCallMedia, slot: Long) = answered { platform.stopCallService(media.app(), slot) }

    override fun updateCallNotification(notice: FfiCallNotice?) = answered { platform.updateCallNotification(notice?.app()) }

    override fun setNotificationAccount(account: String, labels: FfiNotificationLabels) =
        answered { platform.setNotificationAccount(account, NotificationLabels(labels.dm, labels.mention, labels.ping, labels.reply, labels.read)) }

    override fun clearNotificationAccount(account: String) = answered { platform.clearNotificationAccount(account) }

    override fun showDmNotification(alert: FfiDmAlert) = answered { platform.showDmNotification(alert.app()) }

    override fun dismissDmNotification(peer: String) = answered { platform.dismissDmNotification(peer) }

    override fun dismissReadDmNotification(account: String, peer: String, at: Long) =
        answered { platform.dismissReadDmNotification(account, peer, at) }

    override fun requestPushToken() = answered { platform.requestPushToken() }

    override fun pushAvailable(): Boolean = answered { platform.pushAvailable() }

    override fun installedVersion(): Long? = answered { platform.installedVersion() }

    override suspend fun installUpdate(path: String, version: Long): Boolean = answered { platform.installUpdate(path, version) }

    override fun cancelUpdate() = answered { platform.cancelUpdate() }

    override fun cameraDevices(): List<FfiCameraDevice> =
        captured { platform.capturers.cameraDevices().map { (id, label) -> FfiCameraDevice(id, label) } }

    override suspend fun startCameraCapture(slot: UInt, device: String?, width: UInt, height: UInt, fps: UInt): Boolean =
        captured { platform.capturers.startCamera(slot.toInt(), device, width.toInt(), height.toInt(), fps.toInt()) }

    override fun stopCameraCapture(slot: UInt) = platform.capturers.stopCameraLater(slot.toInt())

    override suspend fun stopCameraCaptureWait(slot: UInt) = platform.capturers.stopCameraNow(slot.toInt())

    override fun displaySize(): ScreenSize =
        platform.capturers.displaySize().let { (width, height) -> ScreenSize(width.coerceAtLeast(0).toUInt(), height.coerceAtLeast(0).toUInt()) }

    override suspend fun requestScreenCapture(): Boolean = captured { platform.capturers.requestScreenCapture() }

    override suspend fun startScreenShare(slot: UInt, width: UInt, height: UInt, fps: UInt): Boolean =
        captured { platform.capturers.startScreen(slot.toInt(), width.toInt(), height.toInt(), fps.toInt()) }

    override suspend fun resizeScreenShare(slot: UInt, width: UInt, height: UInt, fps: UInt): Boolean =
        platform.capturers.resizeScreen(slot.toInt(), width.toInt(), height.toInt(), fps.toInt())

    override fun stopScreenShare(slot: UInt) = platform.capturers.stopScreenLater(slot.toInt())

    override fun screenCapturePressure(): UByte = platform.capturers.pressure().toUByte()

    override fun playbackCaptureSupported(): Boolean = platform.capturers.playbackSupported()

    override suspend fun startPlaybackAudio(slot: UInt): Boolean = captured { platform.capturers.startPlayback(slot.toInt()) }

    override suspend fun playbackAudioActive(slot: UInt): Boolean = platform.capturers.playbackActive(slot.toInt())

    override fun stopPlaybackAudio(slot: UInt) = platform.capturers.stopPlaybackLater(slot.toInt())

    // The core reads a failure as its English message, as `android.rs` returned them.
    private inline fun <T> answered(call: () -> T): T = try {
        call()
    } catch (error: PlatformException) {
        throw CoreException.Failed(error.message ?: "Android system call failed.")
    }

    // Camera2 and MediaProjection throw their own exceptions; the core hears each as its message.
    private inline fun <T> captured(call: () -> T): T = try {
        call()
    } catch (error: CancellationException) {
        throw error
    } catch (error: Exception) {
        throw CoreException.Failed(error.message ?: "Android system call failed.")
    }
}

internal fun FfiDmAlert.app() = DmAlert(account, peer, sender, message, publicText, silent, at, id)

private fun FfiAppPermission.app() = when (this) {
    FfiAppPermission.MICROPHONE -> AppPermission.Microphone
    FfiAppPermission.CAMERA -> AppPermission.Camera
    FfiAppPermission.NOTIFICATIONS -> AppPermission.Notifications
}

private fun FfiCallMedia.app() = when (this) {
    FfiCallMedia.MICROPHONE -> CallMedia.Microphone
    FfiCallMedia.CAMERA -> CallMedia.Camera
    FfiCallMedia.MEDIA_PROJECTION -> CallMedia.MediaProjection
}

private fun FfiCallNotice.app() = CallNotice(
    token, muted, deafened, channel, voice, camera, screen, mute, sound, hangup, mutedStatus, deafenedStatus,
)
