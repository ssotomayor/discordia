package com.discordia.app.platform

import android.Manifest
import android.app.ActivityManager
import android.app.Application
import android.content.Context
import android.content.Intent
import android.content.pm.PackageManager
import android.hardware.display.DisplayManager
import android.media.projection.MediaProjection
import android.os.Build
import android.os.Handler
import android.os.Looper
import android.os.PowerManager
import android.util.DisplayMetrics
import android.util.Log
import android.view.Display
import androidx.annotation.RequiresApi
import com.discordia.app.core.CallMedia
import java.nio.ByteBuffer
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.NonCancellable
import kotlinx.coroutines.withContext
import livekit.org.webrtc.Camera2Enumerator
import livekit.org.webrtc.CameraVideoCapturer
import livekit.org.webrtc.CapturerObserver
import livekit.org.webrtc.EglBase
import livekit.org.webrtc.ScreenCapturerAndroid
import livekit.org.webrtc.SurfaceTextureHelper
import livekit.org.webrtc.VideoCapturer
import livekit.org.webrtc.VideoFrame

/** The core's doors for a capturer's frames (`ffi/capture.rs`): planes never cross UniFFI. */
object Capture {
    @JvmStatic external fun shouldCaptureVideoFrame(slot: Int): Boolean

    @JvmStatic external fun onVideoFrame(
        slot: Int,
        y: ByteBuffer,
        u: ByteBuffer,
        v: ByteBuffer,
        strideY: Int,
        strideU: Int,
        strideV: Int,
        width: Int,
        height: Int,
        rotation: Int,
        timestampNs: Long,
        conversionNs: Long,
    )

    @JvmStatic external fun onCaptureStopped(slot: Int)

    @JvmStatic external fun onPlaybackAudio(slot: Int, samples: ShortArray): Boolean

    @JvmStatic external fun onPlaybackAudioError(slot: Int, message: String)
}

/**
 * The camera and screen capturers, ported from the Dioxus APK's `MainActivity`. Each serves one
 * slot; a call for any other is ignored, so a capturer that outlived its publication cannot stop the
 * next one. Capturer state is touched only on the main thread.
 */
class Capturers(private val app: Application, private val platform: AndroidPlatform) {
    private val main = Handler(Looper.getMainLooper())

    /** The strip's own-screen renderer, fed straight from the screen capturer. */
    val screenPreview = ScreenPreview()

    private var cameraSlot = -1
    private var cameraCapturer: CameraVideoCapturer? = null
    private var cameraHelper: SurfaceTextureHelper? = null
    private var cameraEgl: EglBase? = null

    private var screenSlot = -1
    private var screenCapturer: VideoCapturer? = null
    private var screenHelper: SurfaceTextureHelper? = null
    private var screenEgl: EglBase? = null
    private var screenWidth = 1280
    private var screenHeight = 720
    private var screenFps = 30
    private var screenMaxWidth = 1280
    private var screenMaxHeight = 720
    private var capturedContentWidth = 0
    private var capturedContentHeight = 0

    private var playback: PlaybackCapture? = null
    private var playbackSlot = -1

    /** Front-facing first, so the default camera is the one a person sees themselves in. */
    fun cameraDevices(): List<Pair<String, String>> {
        val enumerator = Camera2Enumerator(app)
        return enumerator.deviceNames.sortedByDescending { enumerator.isFrontFacing(it) }.map { name ->
            name to when {
                enumerator.isFrontFacing(name) -> "Front camera"
                enumerator.isBackFacing(name) -> "Back camera"
                else -> name
            }
        }
    }

    suspend fun startCamera(slot: Int, device: String?, width: Int, height: Int, fps: Int): Boolean {
        val claimed = withContext(Dispatchers.Main) {
            if (cameraSlot >= 0) return@withContext false
            cameraSlot = slot
            true
        }
        if (!claimed) return false
        val held = serviceHeld(CallMedia.Camera, slot) { stopCamera(slot) }
        return withContext(Dispatchers.Main) {
            when {
                cameraSlot != slot -> false
                held && openCamera(slot, device, width, height, fps) -> true
                else -> {
                    stopCamera(slot)
                    false
                }
            }
        }
    }

    private fun openCamera(slot: Int, device: String?, width: Int, height: Int, fps: Int): Boolean = try {
        val enumerator = Camera2Enumerator(app)
        val names = enumerator.deviceNames
        val name = device?.takeIf { it in names }
            ?: names.firstOrNull { enumerator.isFrontFacing(it) }
            ?: names.firstOrNull()
        val capturer = name?.let { enumerator.createCapturer(it, cameraEvents(slot)) }
        if (capturer == null) {
            false
        } else {
            cameraCapturer = capturer
            val egl = EglBase.create()
            cameraEgl = egl
            val helper = SurfaceTextureHelper.create("discordia-camera", egl.eglBaseContext)
            cameraHelper = helper
            capturer.initialize(helper, app, observer(slot))
            capturer.startCapture(width.coerceAtLeast(2), height.coerceAtLeast(2), fps.coerceAtLeast(1))
            true
        }
    } catch (error: Exception) {
        Log.w(TAG, "The camera could not start", error)
        false
    }

    /** Posted, never waited on: the core may be dropping the publication. */
    fun stopCameraLater(slot: Int) {
        main.post { stopCamera(slot) }
    }

    suspend fun stopCameraNow(slot: Int) = withContext(Dispatchers.Main) { stopCamera(slot) }

    private fun stopCamera(slot: Int) {
        if (cameraSlot != slot) return
        cameraSlot = -1
        cameraCapturer?.let(::dispose)
        cameraCapturer = null
        cameraHelper?.dispose()
        cameraHelper = null
        cameraEgl?.release()
        cameraEgl = null
        platform.stopCallService(CallMedia.Camera, slot.toLong())
    }

    private fun cameraEvents(slot: Int) = object : CameraVideoCapturer.CameraEventsHandler {
        override fun onCameraError(errorDescription: String) {
            main.post {
                if (cameraSlot != slot) return@post
                stopCamera(slot)
                Capture.onCaptureStopped(slot)
            }
        }

        override fun onCameraDisconnected() = onCameraError("the camera disconnected")

        override fun onCameraFreezed(errorDescription: String) = onCameraError(errorDescription)

        override fun onCameraOpening(cameraName: String) {}

        override fun onFirstFrameAvailable() {}

        override fun onCameraClosed() {}
    }

    /** The frame is the capturer's: only the I420 copy made here is released. */
    private fun observer(slot: Int): CapturerObserver = object : CapturerObserver {
        override fun onCapturerStarted(success: Boolean) {}

        override fun onCapturerStopped() {}

        override fun onFrameCaptured(frame: VideoFrame) {
            screenPreview.frame(slot, frame)
            if (!Capture.shouldCaptureVideoFrame(slot)) return
            val conversionStarted = System.nanoTime()
            val i420 = frame.buffer.toI420() ?: return
            val conversionNs = System.nanoTime() - conversionStarted
            try {
                Capture.onVideoFrame(
                    slot, i420.dataY, i420.dataU, i420.dataV,
                    i420.strideY, i420.strideU, i420.strideV,
                    i420.width, i420.height, frame.rotation, frame.timestampNs, conversionNs,
                )
            } finally {
                // toI420 retains even when it returns the original buffer.
                i420.release()
            }
        }
    }

    fun displaySize(): Pair<Int, Int> {
        val metrics = app.resources.displayMetrics
        return metrics.widthPixels to metrics.heightPixels
    }

    /** True at once while an earlier consent is unused: the share flow asked before the core did. */
    suspend fun requestScreenCapture(): Boolean = platform.hasScreenGrant() || platform.requestScreenCapture()

    suspend fun startScreen(slot: Int, width: Int, height: Int, fps: Int): Boolean {
        val claimed = withContext(Dispatchers.Main) {
            if (screenSlot >= 0) return@withContext false
            screenSlot = slot
            screenMaxWidth = width
            screenMaxHeight = height
            screenFps = fps.coerceAtLeast(1)
            true
        }
        if (!claimed) return false
        val grant = platform.takeScreenGrant() ?: run {
            val granted = try {
                platform.requestScreenCapture()
            } catch (error: CancellationException) {
                withContext(NonCancellable + Dispatchers.Main) { stopScreen(slot) }
                throw error
            } catch (_: Exception) {
                false
            }
            if (granted) platform.takeScreenGrant() else null
        }
        if (grant == null) {
            withContext(Dispatchers.Main) { stopScreen(slot) }
            return false
        }
        // Android 14 hands out a projection only to an app already in the foreground for it.
        val held = serviceHeld(CallMedia.MediaProjection, slot) { stopScreen(slot) }
        return withContext(Dispatchers.Main) {
            when {
                screenSlot != slot -> false
                held && openScreen(slot, grant) -> true
                else -> {
                    stopScreen(slot)
                    false
                }
            }
        }
    }

    private fun openScreen(slot: Int, grant: Intent): Boolean = try {
        val (width, height) = captureSize(screenMaxWidth, screenMaxHeight)
        screenWidth = width
        screenHeight = height
        val egl = EglBase.create()
        screenEgl = egl
        screenPreview.start(slot, egl.eglBaseContext)
        val helper = SurfaceTextureHelper.create("discordia-screen", egl.eglBaseContext)
        screenHelper = helper
        val capturer = ScreenCapturerAndroid(grant, object : MediaProjection.Callback() {
            override fun onCapturedContentResize(width: Int, height: Int) {
                main.post { contentResized(slot, width, height) }
            }

            // The framework calls this on its own thread; the capturer's teardown belongs on the main one.
            override fun onStop() {
                main.post {
                    if (screenSlot != slot) return@post
                    stopScreen(slot)
                    Capture.onCaptureStopped(slot)
                }
            }
        })
        screenCapturer = capturer
        capturer.initialize(helper, app, observer(slot))
        capturer.startCapture(screenWidth, screenHeight, screenFps)
        true
    } catch (error: Exception) {
        Log.w(TAG, "The screen capture could not start", error)
        false
    }

    suspend fun resizeScreen(slot: Int, width: Int, height: Int, fps: Int): Boolean = withContext(Dispatchers.Main) {
        resize(slot, width, height, fps)
    }

    private fun resize(slot: Int, width: Int, height: Int, fps: Int): Boolean {
        val capturer = screenCapturer
        if (screenSlot != slot || capturer == null || width < 2 || height < 2 || fps !in 1..30) return false
        val (actualWidth, actualHeight) = captureSize(width, height)
        return try {
            if (actualWidth != screenWidth || actualHeight != screenHeight) {
                capturer.changeCaptureFormat(actualWidth, actualHeight, fps)
            }
            screenMaxWidth = width
            screenMaxHeight = height
            screenWidth = actualWidth
            screenHeight = actualHeight
            screenFps = fps
            Log.i(TAG, "Screen capture ${capturedContentWidth}x$capturedContentHeight -> ${actualWidth}x$actualHeight at $fps FPS")
            true
        } catch (_: Exception) {
            false
        }
    }

    private fun contentResized(slot: Int, width: Int, height: Int) {
        if (screenSlot != slot || width < 2 || height < 2) return
        capturedContentWidth = width
        capturedContentHeight = height
        if (screenCapturer != null) resize(slot, screenMaxWidth, screenMaxHeight, screenFps)
    }

    fun stopScreenLater(slot: Int) {
        main.post { stopScreen(slot) }
    }

    private fun stopScreen(slot: Int) {
        if (screenSlot != slot) return
        screenPreview.stop()
        stopPlayback()
        screenSlot = -1
        capturedContentWidth = 0
        capturedContentHeight = 0
        screenCapturer?.let(::dispose)
        screenCapturer = null
        screenHelper?.dispose()
        screenHelper = null
        screenEgl?.release()
        screenEgl = null
        platform.stopCallService(CallMedia.MediaProjection, slot.toLong())
    }

    fun playbackSupported(): Boolean = Build.VERSION.SDK_INT >= 29

    /** The share's own projection: a second one would ask for consent again. */
    suspend fun startPlayback(slot: Int): Boolean = withContext(Dispatchers.Main) {
        stopPlayback()
        val projection = (screenCapturer as? ScreenCapturerAndroid)?.mediaProjection
        if (Build.VERSION.SDK_INT >= 29 && screenSlot >= 0 && projection != null) openPlayback(slot, projection) else false
    }

    // Recording another app's playback is still recording: without the microphone grant Android refuses it.
    @RequiresApi(29)
    private fun openPlayback(slot: Int, projection: MediaProjection): Boolean = try {
        if (app.checkSelfPermission(Manifest.permission.RECORD_AUDIO) != PackageManager.PERMISSION_GRANTED) {
            throw SecurityException("Playback capture needs the microphone permission")
        }
        playbackSlot = slot
        playback = PlaybackCapture.start(
            projection,
            { samples -> Capture.onPlaybackAudio(slot, samples) },
            { error -> Capture.onPlaybackAudioError(slot, error) },
        )
        true
    } catch (error: Exception) {
        playbackSlot = -1
        Log.w(TAG, "Could not start playback audio capture", error)
        false
    }

    suspend fun playbackActive(slot: Int): Boolean = withContext(Dispatchers.Main) {
        playbackSlot == slot && playback?.isActive() == true
    }

    fun stopPlaybackLater(slot: Int) {
        main.post { if (playbackSlot == slot) stopPlayback() }
    }

    private fun stopPlayback() {
        playbackSlot = -1
        playback?.stop()
        playback = null
    }

    /** The thermal status (0 to 6), plus 8 while memory is low. */
    fun pressure(): Int {
        val memory = ActivityManager.MemoryInfo()
        (app.getSystemService(Context.ACTIVITY_SERVICE) as ActivityManager).getMemoryInfo(memory)
        val thermal = if (Build.VERSION.SDK_INT >= 29) (app.getSystemService(Context.POWER_SERVICE) as PowerManager).currentThermalStatus else 0
        return thermal.coerceIn(0, 6) or (if (memory.lowMemory) 8 else 0)
    }

    /** A virtual display is made once, so it takes the screen's own aspect inside the share's budget. */
    @Suppress("DEPRECATION")
    private fun captureDimensions(): Pair<Int, Int> {
        if (capturedContentWidth > 0 && capturedContentHeight > 0) return capturedContentWidth to capturedContentHeight
        val metrics = DisplayMetrics()
        (app.getSystemService(Context.DISPLAY_SERVICE) as DisplayManager).getDisplay(Display.DEFAULT_DISPLAY)?.getRealMetrics(metrics)
        val fallback = app.resources.displayMetrics
        return (metrics.widthPixels.takeIf { it > 0 } ?: fallback.widthPixels).coerceAtLeast(2) to
            (metrics.heightPixels.takeIf { it > 0 } ?: fallback.heightPixels).coerceAtLeast(2)
    }

    private fun captureSize(maxWidth: Int, maxHeight: Int): Pair<Int, Int> {
        val (displayWidth, displayHeight) = captureDimensions()
        return CaptureGeometry.fit(displayWidth, displayHeight, maxWidth, maxHeight)
    }

    private suspend fun serviceHeld(media: CallMedia, slot: Int, undo: () -> Unit): Boolean = try {
        platform.startCallService(media, slot.toLong())
    } catch (error: CancellationException) {
        withContext(NonCancellable + Dispatchers.Main) { undo() }
        throw error
    } catch (error: Exception) {
        Log.w(TAG, "The call service did not start for $media", error)
        false
    }

    private fun dispose(capturer: VideoCapturer) {
        try {
            capturer.stopCapture()
        } catch (_: Exception) {
        }
        try {
            capturer.dispose()
        } catch (_: Exception) {
        }
    }

    private companion object {
        const val TAG = "Discordia"
    }
}

/** `captureSize`'s arithmetic: the display's shape scaled into the budget, never up, in even pixels. */
object CaptureGeometry {
    fun fit(displayWidth: Int, displayHeight: Int, maxWidth: Int, maxHeight: Int): Pair<Int, Int> {
        val longEdge = maxOf(maxWidth, maxHeight)
        val shortEdge = minOf(maxWidth, maxHeight)
        val portrait = displayWidth < displayHeight
        val scale = minOf(
            (if (portrait) shortEdge else longEdge).toDouble() / displayWidth,
            (if (portrait) longEdge else shortEdge).toDouble() / displayHeight,
            1.0,
        )
        val even = { value: Int -> (value / 2 * 2).coerceAtLeast(2) }
        return even((displayWidth * scale).toInt()) to even((displayHeight * scale).toInt())
    }
}
