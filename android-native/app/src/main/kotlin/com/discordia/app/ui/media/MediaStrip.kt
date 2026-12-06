package com.discordia.app.ui.media

import com.discordia.app.theme.OverVideo
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.RowScope
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.aspectRatio
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.platform.LocalConfiguration
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.em
import androidx.compose.ui.unit.sp
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import com.discordia.app.i18n.t
import com.discordia.app.model.MyShare
import com.discordia.app.model.MyVoice
import com.discordia.app.model.VideoKind
import com.discordia.app.model.VideoTile
import com.discordia.app.theme.Ember
import com.discordia.app.ui.components.DxIcons
import com.discordia.app.ui.components.IconAction
import com.discordia.app.ui.voice.VoiceViewModel

/**
 * My share and camera, the cameras and screens I watch, above the chat of the
 * call's guild. At most 48 % of the screen tall, scrolling past that.
 */
@Composable
fun MediaStrip(vm: VoiceViewModel, myPubkey: String?, visible: Boolean) {
    if (!visible || myPubkey == null) return
    val core = vm.core
    val voice by core.myVoice.collectAsStateWithLifecycle()
    val video by core.video.collectAsStateWithLifecycle()
    val screenHeight = LocalConfiguration.current.screenHeightDp.dp
    val panel = minOf(240.dp, screenHeight * 0.34f).coerceAtLeast(160.dp)
    val cameras = video.tiles.filter { it.kind == VideoKind.Camera && it.watching && !it.isSelf }
    val screens = video.tiles.filter { it.kind == VideoKind.Screen && it.watching && !it.isSelf }
    val selfScreen = video.tiles.firstOrNull { it.kind == VideoKind.Screen && it.isSelf }
    val showStreams = screens.isNotEmpty() && vm.streamView !is InlineView.Fullscreen
    if (!voice.sharing && !voice.cameraOn && !voice.cameraStarting && cameras.isEmpty() && !showStreams) return
    Column(
        Modifier
            .fillMaxWidth()
            .heightIn(max = screenHeight * 0.48f)
            .verticalScroll(rememberScrollState())
            .padding(8.dp),
        verticalArrangement = Arrangement.spacedBy(8.dp),
    ) {
        if (voice.sharing) SelfShare(vm, myPubkey, selfScreen, video.share, panel)
        if (voice.cameraOn || voice.cameraStarting) SelfCamera(vm, myPubkey, voice, panel)
        if (cameras.isNotEmpty()) CameraGrid(vm, cameras, panel)
        if (showStreams) Streams(vm, screens, screenHeight * 0.52f)
    }
}

/** `dxf-media-self`'s frame: a 44 dp heading over a black body, rounded 8. */
@Composable
private fun MediaPanel(height: Dp, heading: @Composable RowScope.() -> Unit, body: @Composable ColumnScope.() -> Unit) {
    val colors = Ember.colors
    val shape = RoundedCornerShape(8.dp)
    Column(
        Modifier
            .fillMaxWidth()
            .height(height)
            .clip(shape)
            .background(colors.panelSolid)
            .border(1.dp, colors.border, shape),
    ) {
        Row(Modifier.fillMaxWidth().height(44.dp).padding(horizontal = 4.dp), verticalAlignment = Alignment.CenterVertically) {
            heading()
        }
        Box(Modifier.fillMaxWidth().height(1.dp).background(colors.border))
        Column(Modifier.weight(1f).fillMaxWidth().background(Color.Black), content = body)
    }
}

@Composable
private fun Dot(color: Color) {
    Box(Modifier.padding(horizontal = 6.dp).size(8.dp).clip(CircleShape).background(color))
}

/** The panels' Stop: small, uppercase, danger; 48 dp to touch. */
@Composable
private fun StopButton(onClick: () -> Unit) {
    Box(
        Modifier.size(48.dp).clickable(role = Role.Button, onClick = onClick),
        contentAlignment = Alignment.Center,
    ) {
        Text(t("Stop").uppercase(), color = Ember.colors.danger, fontSize = 9.sp, letterSpacing = 0.1.em, fontWeight = FontWeight.SemiBold)
    }
}

/** `ScreenSelfPreview` on Android: what I send, how it measures, and any problem with it. */
@Composable
private fun SelfShare(vm: VoiceViewModel, myPubkey: String, tile: VideoTile?, share: MyShare?, height: Dp) {
    val colors = Ember.colors
    MediaPanel(
        height,
        heading = {
            Dot(colors.danger)
            Text(
                share?.let { t("Selected: {0}×{1} · {2} FPS", it.selectedWidth.toString(), it.selectedHeight.toString(), it.selectedFps.toString()) }.orEmpty(),
                color = colors.text,
                fontSize = 11.sp,
                maxLines = 1,
                overflow = TextOverflow.Ellipsis,
                modifier = Modifier.weight(1f),
            )
            StreamViewers(tile?.viewers.orEmpty(), colors.textMuted)
            StopButton { vm.toggleShare(sharing = true) }
        },
    ) {
        VideoSurface(myPubkey, VideoKind.Screen, Modifier.weight(1f).fillMaxWidth(), local = true)
        val health = visibleHealthReason(tile?.health.orEmpty(), diagnostics = false)
        if (health.isNotEmpty()) {
            Column(Modifier.fillMaxWidth().padding(horizontal = 8.dp, vertical = 4.dp)) {
                StreamQualityNotice("", health, null)
            }
        }
        val sending = tile != null && tile.frames > 0
        Text(
            if (sending) {
                t(
                    "Sending: {0}×{1} · {2} FPS · capture {3} FPS · {4} · {5}",
                    tile?.width?.takeIf { it > 0 }?.toString() ?: "—",
                    tile?.height?.takeIf { it > 0 }?.toString() ?: "—",
                    (tile?.fps ?: 0).toString(),
                    (share?.captureFps ?: 0).toString(),
                    share?.codec ?: "—",
                    share?.encoder ?: "—",
                )
            } else {
                t("{0} · waiting for first frame…", t("Sharing your screen"))
            },
            color = if (sending) colors.up else colors.warn,
            fontSize = 9.sp,
            modifier = Modifier.padding(horizontal = 6.dp, vertical = 2.dp),
        )
    }
}

/** `CameraSelfPreview`: my camera as I send it, or starting. */
@Composable
private fun SelfCamera(vm: VoiceViewModel, myPubkey: String, voice: MyVoice, height: Dp) {
    val colors = Ember.colors
    MediaPanel(
        height,
        heading = {
            Dot(colors.accent)
            Text(
                if (voice.cameraStarting && !voice.cameraOn) t("Starting your camera…") else t("Your camera"),
                color = colors.text,
                fontSize = 11.sp,
                maxLines = 1,
                overflow = TextOverflow.Ellipsis,
                modifier = Modifier.weight(1f),
            )
            StopButton(vm.core::toggleCamera)
        },
    ) {
        VideoSurface(myPubkey, VideoKind.Camera, Modifier.fillMaxSize())
    }
}

/** `CameraGridWindow`: the cameras I watch, a square-ish grid; ✕ stops watching them all. */
@Composable
private fun CameraGrid(vm: VoiceViewModel, tiles: List<VideoTile>, height: Dp) {
    val colors = Ember.colors
    val (cols, rows) = cameraGrid(tiles.size)
    MediaPanel(
        height,
        heading = {
            Text(
                t("Cameras · {0}", tiles.size.toString()),
                color = colors.text,
                fontSize = 11.sp,
                maxLines = 1,
                overflow = TextOverflow.Ellipsis,
                modifier = Modifier.weight(1f).padding(start = 6.dp),
            )
            IconAction(DxIcons.Close, t("Stop watching every camera"), {
                tiles.forEach { vm.core.toggleWatchCamera(it.pubkey) }
            }, tint = colors.textMuted, iconSize = 14.dp)
        },
    ) {
        Column(Modifier.fillMaxSize().background(colors.panelSolid).padding(6.dp), verticalArrangement = Arrangement.spacedBy(6.dp)) {
            for (row in tiles.chunked(cols).take(rows)) {
                Row(Modifier.weight(1f).fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                    for (tile in row) CameraTile(tile, Modifier.weight(1f).fillMaxSize())
                    repeat(cols - row.size) { Spacer(Modifier.weight(1f)) }
                }
            }
        }
    }
}

@Composable
private fun CameraTile(tile: VideoTile, modifier: Modifier) {
    Box(modifier.clip(RoundedCornerShape(4.dp)).background(Color.Black)) {
        if (tile.hasTrack && !tile.stalled) {
            VideoSurface(tile.pubkey, VideoKind.Camera, Modifier.fillMaxSize(), width = tile.width, height = tile.height)
        } else {
            Text(t("Connecting…"), color = Ember.colors.textDim, fontSize = 10.sp, modifier = Modifier.align(Alignment.Center))
        }
        Text(
            tile.name,
            color = OverVideo.text,
            fontSize = 9.sp,
            maxLines = 1,
            overflow = TextOverflow.Ellipsis,
            modifier = Modifier
                .align(Alignment.BottomStart)
                .padding(4.dp)
                .clip(RoundedCornerShape(4.dp))
                .background(Color.Black.copy(alpha = 0.7f))
                .padding(horizontal = 4.dp, vertical = 2.dp),
        )
    }
}

/** `ScreenWatchWindow` inline: 16:9 tiles in `grid_style`'s columns, or the focused one alone. */
@Composable
private fun Streams(vm: VoiceViewModel, tiles: List<VideoTile>, maxHeight: Dp) {
    val selected = vm.streamView.selected()
    val shown = if (selected != null) tiles.filter { it.pubkey == selected } else tiles
    val colors = Ember.colors
    val shape = RoundedCornerShape(12.dp)
    BoxWithConstraints(
        Modifier
            .fillMaxWidth()
            .clip(shape)
            .background(colors.panelSolid)
            .border(1.dp, colors.border, shape)
            .padding(8.dp),
    ) {
        val (cols, _) = streamGrid(shown.size, maxWidth.value, maxHeight.value)
        Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
            for (row in shown.chunked(cols)) {
                Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                    for (tile in row) {
                        StreamTile(
                            vm,
                            tile,
                            multiple = tiles.size > 1,
                            fullscreen = false,
                            modifier = Modifier.weight(1f).aspectRatio(16f / 9f).clip(RoundedCornerShape(8.dp)),
                        )
                    }
                    repeat(cols - row.size) { Spacer(Modifier.weight(1f)) }
                }
            }
        }
    }
}
