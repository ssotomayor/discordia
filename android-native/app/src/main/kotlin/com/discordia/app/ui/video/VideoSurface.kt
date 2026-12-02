package com.discordia.app.ui.video

import android.view.SurfaceHolder
import android.view.SurfaceView
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.aspectRatio
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.key
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.compose.ui.viewinterop.AndroidView
import com.discordia.app.i18n.t
import com.discordia.app.model.VideoKind
import com.discordia.app.model.VideoTile
import com.discordia.app.platform.VideoSurfaces
import com.discordia.app.theme.Ember

/**
 * One person's camera or screen, drawn by the core into a `SurfaceView`. The surface is attached
 * while it exists and detached in `surfaceDestroyed`, which waits until no frame can reach it.
 */
@Composable
fun VideoSurface(pubkey: String, kind: VideoKind, modifier: Modifier = Modifier) {
    key(pubkey, kind) {
        AndroidView(
            factory = { context -> SurfaceView(context).apply { holder.addCallback(SurfaceSink(pubkey, kind)) } },
            modifier = modifier,
        )
    }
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

/**
 * The cameras and shares in my call that this device receives (`MobileMedia`, reduced to what
 * proves the path): the core decodes only while the strip is composed. A screen draws once watched.
 */
@Composable
fun MediaStrip(tiles: List<VideoTile>, onVisible: (Boolean) -> Unit, onWatchScreen: (String) -> Unit) {
    val shown = tiles.filter { !it.isSelf }
    if (shown.isEmpty()) return
    DisposableEffect(Unit) {
        onVisible(true)
        onDispose { onVisible(false) }
    }
    Row(
        Modifier.fillMaxWidth().horizontalScroll(rememberScrollState()).padding(8.dp),
        horizontalArrangement = Arrangement.spacedBy(8.dp),
    ) {
        for (tile in shown) {
            key(tile.pubkey, tile.kind) { Tile(tile, onWatchScreen) }
        }
    }
}

@Composable
private fun Tile(tile: VideoTile, onWatchScreen: (String) -> Unit) {
    val colors = Ember.colors
    val ratio = tile.width?.takeIf { it > 0 }?.let { w -> tile.height?.takeIf { it > 0 }?.let { h -> w.toFloat() / h } } ?: (16f / 9f)
    val screen = tile.kind == VideoKind.Screen
    val draws = tile.hasTrack && (!screen || tile.watching)
    val label = when {
        screen && tile.watching -> t("Stop watching their screen")
        screen -> t("Watch their screen")
        else -> t("Camera")
    }
    var box = Modifier.width(160.dp).aspectRatio(ratio.coerceIn(0.5f, 2.5f)).clip(RoundedCornerShape(6.dp)).background(colors.panelSolid)
    if (screen) box = box.clickable(role = Role.Button, onClickLabel = label) { onWatchScreen(tile.pubkey) }
    Box(box) {
        if (draws) VideoSurface(tile.pubkey, tile.kind, Modifier.fillMaxSize())
        Text(
            "${tile.name} · $label",
            color = colors.text,
            fontSize = 11.sp,
            maxLines = 1,
            overflow = TextOverflow.Ellipsis,
            modifier = Modifier.align(Alignment.BottomStart).padding(6.dp),
        )
    }
}
