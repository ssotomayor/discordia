package com.discordia.app.platform

import android.view.Surface
import com.discordia.app.model.VideoKind

/**
 * A `Surface` handed to the core as a frame sink (`ffi/surface.rs`): frames never cross UniFFI.
 * Each call waits for the core thread, so [detach] has returned before the surface is released.
 */
object VideoSurfaces {
    /** 0 when nothing was attached: no library, no surface or no session. */
    fun attach(surface: Surface, pubkey: String, kind: VideoKind): Long =
        if (NativeRuntime.loaded) nativeAttach(surface, pubkey, if (kind == VideoKind.Screen) 1 else 0) else 0L

    fun resize(id: Long, width: Int, height: Int) {
        if (id != 0L) nativeResize(id, width, height)
    }

    fun detach(id: Long) {
        if (id != 0L) nativeDetach(id)
    }

    @JvmStatic private external fun nativeAttach(surface: Surface, pubkey: String, kind: Int): Long

    @JvmStatic private external fun nativeResize(id: Long, width: Int, height: Int)

    @JvmStatic private external fun nativeDetach(id: Long)
}
