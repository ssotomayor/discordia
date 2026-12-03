package com.discordia.app.platform

import android.util.Log
import livekit.org.webrtc.EglBase
import livekit.org.webrtc.RendererCommon
import livekit.org.webrtc.SurfaceViewRenderer
import livekit.org.webrtc.VideoFrame

/**
 * My own share as I send it (`DioxusScreenPreview`): the capturer's frames drawn in the strip's
 * renderer, on the capture's EGL context, since the core never receives my own screen back.
 * [show], [hide], [start] and [stop] run on the main thread; [frame] on the capturer's.
 */
class ScreenPreview {
    @Volatile private var drawing: SurfaceViewRenderer? = null
    @Volatile private var slot = -1
    private var view: SurfaceViewRenderer? = null
    private var context: EglBase.Context? = null

    fun show(renderer: SurfaceViewRenderer) {
        if (view !== renderer) hide(view)
        view = renderer
        attach()
    }

    fun hide(renderer: SurfaceViewRenderer?) {
        if (renderer == null || view !== renderer) return
        detach()
        view = null
    }

    fun start(slot: Int, context: EglBase.Context) {
        detach()
        this.slot = slot
        this.context = context
        attach()
    }

    fun stop() {
        slot = -1
        detach()
        context = null
    }

    fun frame(slot: Int, frame: VideoFrame) {
        val current = drawing
        if (slot != this.slot || current == null) return
        try {
            current.onFrame(frame)
        } catch (error: RuntimeException) {
            Log.w(TAG, "Local preview frame failed", error)
        }
    }

    private fun attach() {
        val renderer = view ?: return
        val egl = context ?: return
        if (drawing === renderer) return
        try {
            renderer.init(egl, null)
            renderer.setScalingType(RendererCommon.ScalingType.SCALE_ASPECT_FIT)
            renderer.setFpsReduction(15f)
            renderer.setEnableHardwareScaler(true)
            drawing = renderer
        } catch (error: RuntimeException) {
            Log.w(TAG, "Local screen preview is unavailable", error)
        }
    }

    private fun detach() {
        val previous = drawing ?: return
        drawing = null
        try {
            previous.release()
        } catch (error: RuntimeException) {
            Log.w(TAG, "Local preview release failed", error)
        }
    }

    private companion object {
        const val TAG = "Discordia"
    }
}
