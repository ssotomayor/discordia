package com.discordia.app.ui.media

import android.view.SurfaceHolder
import android.view.SurfaceView
import androidx.compose.foundation.background
import androidx.compose.runtime.Composable
import androidx.compose.runtime.key
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.viewinterop.AndroidView
import com.discordia.app.DiscordiaApp
import com.discordia.app.model.VideoKind
import com.discordia.app.platform.VideoSurfaces
import livekit.org.webrtc.SurfaceViewRenderer

/**
 * Where [pubkey]'s [kind] of video is drawn: the core renders frames into a `SurfaceView`
 * (`ffi/surface.rs`). The surface is attached while it exists and detached in
 * `surfaceDestroyed`, which waits until no frame can reach it. [local] is my own screen, which
 * the core never receives: the capturer draws it ([ScreenPreview]).
 */
@Composable
fun VideoSurface(pubkey: String, kind: VideoKind, modifier: Modifier, local: Boolean = false) {
    if (local && kind == VideoKind.Screen) {
        LocalScreen(modifier)
        return
    }
    key(pubkey, kind) {
        AndroidView(
            factory = { context -> SurfaceView(context).apply { holder.addCallback(SurfaceSink(pubkey, kind)) } },
            modifier = modifier.background(Color.Black),
        )
    }
}

@Composable
private fun LocalScreen(modifier: Modifier) {
    val preview = (LocalContext.current.applicationContext as DiscordiaApp).platform.capturers.screenPreview
    AndroidView(
        factory = { context -> SurfaceViewRenderer(context).also(preview::show) },
        modifier = modifier.background(Color.Black),
        onRelease = preview::hide,
    )
}

private class SurfaceSink(private val pubkey: String, private val kind: VideoKind) : SurfaceHolder.Callback {
    private var id = 0L

    override fun surfaceCreated(holder: SurfaceHolder) {
        id = VideoSurfaces.attach(holder.surface, pubkey, kind)
    }

    override fun surfaceChanged(holder: SurfaceHolder, format: Int, width: Int, height: Int) {
        VideoSurfaces.resize(id, width, height)
    }

    override fun surfaceDestroyed(holder: SurfaceHolder) {
        VideoSurfaces.detach(id)
        id = 0L
    }
}
