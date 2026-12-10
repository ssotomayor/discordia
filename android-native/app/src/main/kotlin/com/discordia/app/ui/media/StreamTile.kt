package com.discordia.app.ui.media

import com.discordia.app.ui.components.CoversChrome
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.material3.Icon
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontStyle
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import com.discordia.app.i18n.t
import com.discordia.app.model.BroadcasterRates
import com.discordia.app.model.VideoKind
import com.discordia.app.model.VideoTile
import com.discordia.app.theme.Ember
import com.discordia.app.theme.OverVideo
import com.discordia.app.ui.components.DxIcons
import com.discordia.app.ui.components.IconAction
import com.discordia.app.ui.settings.SettingsSlider
import com.discordia.app.ui.voice.VoiceViewModel
import kotlinx.coroutines.delay

/** `stream-controls.js`: controls hide after this long without a touch. */
private const val CONTROLS_IDLE_MS = 2_500L

private val OverlayText = OverVideo.text
private val OverlayDim = OverVideo.dim
private val OverlayShade = OverVideo.shade

/**
 * `ScreenWatchTile` on a phone: the video with its toolbar and footer laid over it. A tap on the
 * video shows or hides them, which is all a touch on the video does there.
 */
@Composable
fun StreamTile(vm: VoiceViewModel, tile: VideoTile, multiple: Boolean, fullscreen: Boolean, modifier: Modifier) {
    val core = vm.core
    var shown by remember { mutableStateOf(true) }
    var touched by remember { mutableIntStateOf(0) }
    val reveal: () -> Unit = {
        shown = true
        touched++
    }
    val hide: () -> Unit = { shown = false }
    LaunchedEffect(touched, shown) {
        if (shown) {
            delay(CONTROLS_IDLE_MS)
            shown = false
        }
    }
    val health = visibleHealthReason(tile.health, diagnostics = false)
    val name = t("{0}'s screen", tile.name)
    val audio by core.streamAudio.collectAsStateWithLifecycle()
    val heard = audio.firstOrNull { it.pubkey == tile.pubkey }
    val volume = heard?.volume ?: 100
    val muted = heard?.muted == true
    Box(
        modifier
            .background(Color.Black)
            .clickable(interactionSource = remember { MutableInteractionSource() }, indication = null, onClickLabel = name) {
                if (shown) hide() else reveal()
            },
    ) {
        val sized = tile.width > 0 && tile.height > 0
        // The video subscription needs an attached surface before it can report dimensions.
        val surface = if (sized) Modifier.fillMaxSize() else Modifier.size(1.dp)
        VideoSurface(tile.pubkey, VideoKind.Screen, surface, width = tile.width, height = tile.height)
        if (!sized || !tile.hasTrack || tile.stalled) {
            Box(Modifier.fillMaxSize().background(Color.Black).padding(16.dp), contentAlignment = Alignment.Center) {
                Text(t("Connecting to stream…"), color = Ember.colors.textDim, fontSize = 14.sp, textAlign = TextAlign.Center)
            }
        }
        if (shown) {
            Toolbar(
                tile,
                name,
                multiple = multiple && !fullscreen,
                focused = vm.streamView == InlineView.Focused(tile.pubkey),
                fullscreen = fullscreen,
                onFocus = {
                    reveal()
                    vm.showInline(vm.streamView.toggleFocus(tile.pubkey))
                },
                onFullscreen = {
                    reveal()
                    vm.showInline(vm.streamView.toggleFullscreen(tile.pubkey))
                },
                onStop = { core.toggleWatchScreen(tile.pubkey) },
                modifier = Modifier.align(Alignment.TopCenter),
            )
        }
        if (shown || health.isNotEmpty()) {
            Footer(
                tile,
                health,
                volume,
                muted,
                onMute = {
                    reveal()
                    core.setStreamMuted(tile.pubkey, !muted)
                },
                onVolume = {
                    reveal()
                    core.setStreamVolume(tile.pubkey, it)
                },
                modifier = Modifier.align(Alignment.BottomCenter),
            )
        }
    }
}

@Composable
private fun Toolbar(
    tile: VideoTile,
    name: String,
    multiple: Boolean,
    focused: Boolean,
    fullscreen: Boolean,
    onFocus: () -> Unit,
    onFullscreen: () -> Unit,
    onStop: () -> Unit,
    modifier: Modifier,
) {
    Row(
        modifier
            .fillMaxWidth()
            .background(Brush.verticalGradient(listOf(OverlayShade, OverlayShade.copy(alpha = 0.5f), Color.Transparent)))
            .padding(start = 8.dp, end = 8.dp, bottom = 12.dp),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(4.dp),
    ) {
        Box(Modifier.size(10.dp).clip(CircleShape).background(Ember.colors.danger))
        Text(
            name,
            color = OverlayText,
            fontSize = 14.sp,
            fontWeight = FontWeight.Medium,
            maxLines = 1,
            overflow = TextOverflow.Ellipsis,
            modifier = Modifier.weight(1f).padding(start = 4.dp),
        )
        StreamViewers(tile.viewers, OverlayDim)
        if (multiple) {
            val label = if (focused) t("Return to mosaic") else t("Focus stream")
            IconAction(DxIcons.Layout, label, onFocus, tint = if (focused) Ember.colors.accent else OverlayDim, iconSize = 16.dp)
        }
        IconAction(
            if (fullscreen) DxIcons.Contract else DxIcons.Expand,
            if (fullscreen) t("Exit full screen") else t("Full screen"),
            onFullscreen,
            tint = OverlayDim,
            iconSize = 18.dp,
        )
        IconAction(DxIcons.Close, t("Stop watching"), onStop, tint = OverlayDim, iconSize = 16.dp)
    }
}

@Composable
private fun Footer(tile: VideoTile, health: String, volume: Int, muted: Boolean, onMute: () -> Unit, onVolume: (Int) -> Unit, modifier: Modifier) {
    val received = if (tile.hasTrack && tile.width > 0 && tile.height > 0) {
        t("Received: {0}×{1} · {2} FPS", tile.width.toString(), tile.height.toString(), tile.fps.toString())
    } else {
        t("Waiting for stream measurements…")
    }
    BoxWithConstraints(
        modifier
            .fillMaxWidth()
            .background(Brush.verticalGradient(listOf(Color.Transparent, OverlayShade.copy(alpha = 0.5f), OverlayShade)))
            .padding(start = 12.dp, end = 8.dp, top = 16.dp, bottom = 4.dp),
    ) {
        val sliderWidth = minOf(136.dp, maxWidth * 0.4f)
        Column {
            Text(received, color = OverlayDim, fontSize = 10.sp)
            StreamQualityNotice(tile.quality, health, tile.broadcaster)
            Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(4.dp, Alignment.End), modifier = Modifier.fillMaxWidth()) {
                if (!tile.hasAudio) {
                    Text(t("no stream audio"), color = OverlayDim, fontSize = 10.sp, fontStyle = FontStyle.Italic)
                }
                val muteLabel = if (muted) t("Unmute stream audio") else t("Mute stream audio")
                Box(Modifier.size(48.dp), contentAlignment = Alignment.Center) {
                    if (tile.hasAudio) {
                        IconAction(
                            if (muted) DxIcons.SpeakerOff else DxIcons.Speaker,
                            muteLabel,
                            onMute,
                            tint = if (muted) Ember.colors.danger else OverlayDim,
                            iconSize = 16.dp,
                        )
                    } else {
                        Icon(DxIcons.Speaker, contentDescription = muteLabel, tint = OverlayDim.copy(alpha = 0.4f), modifier = Modifier.size(16.dp))
                    }
                }
                SettingsSlider(
                    t("Stream volume (yours only)"),
                    volume,
                    0..100,
                    "${volume}%",
                    onVolume,
                    Modifier.widthIn(max = sliderWidth),
                    enabled = tile.hasAudio && !muted,
                )
                Text("${volume}%", color = OverlayDim, fontSize = 10.sp, textAlign = TextAlign.End, modifier = Modifier.widthIn(min = 32.dp))
            }
        }
    }
}

/** `StreamQualityNotice`: the quality line, then the health problem with its code to report. */
@Composable
fun StreamQualityNotice(quality: String, health: String, broadcaster: BroadcasterRates?) {
    val colors = Ember.colors
    qualityMessage(quality)?.let { Text(t(it), color = colors.accent, fontSize = 10.sp) }
    val message = healthMessage(health) ?: return
    val code = healthCode(health)
    Column(Modifier.semantics(mergeDescendants = true) {}) {
        Text(t("Stream issue · {0}", code), color = colors.warn, fontSize = 11.sp, fontWeight = FontWeight.Bold)
        Text(t(message), color = colors.warn, fontSize = 11.sp)
        Text(t("Include this code and a screenshot when reporting the problem."), color = colors.textDim, fontSize = 11.sp)
        broadcaster?.let { rates ->
            Text(
                t(
                    "Broadcaster: {0} kbit/s sent · {1} allocated · {2} budget",
                    rates.sentKbps?.toString() ?: "—",
                    rates.allocatedKbps?.toString() ?: "—",
                    rates.budgetKbps?.toString() ?: "—",
                ),
                color = colors.textDim,
                fontSize = 10.sp,
            )
        }
    }
}

/** `StreamViewers`: an eye and how many watch; who they are is read out, as the tooltip held it. */
@Composable
fun StreamViewers(names: List<String>, tint: Color) {
    val description = if (names.isEmpty()) t("No viewers yet") else names.joinToString(", ")
    Row(
        Modifier.semantics(mergeDescendants = true) { contentDescription = description }.padding(horizontal = 4.dp),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(4.dp),
    ) {
        Icon(DxIcons.Eye, contentDescription = null, tint = tint, modifier = Modifier.size(14.dp))
        Text(names.size.toString(), color = tint, fontSize = 12.sp)
    }
}

/** The stream that has the screen to itself, mounted at the workspace root (trap 22). */
@Composable
fun FullscreenStream(vm: VoiceViewModel, tiles: List<VideoTile>) {
    val view = vm.streamView as? InlineView.Fullscreen ?: return
    val tile = tiles.firstOrNull { it.kind == VideoKind.Screen && it.pubkey == view.sharer && it.watching } ?: return
    CoversChrome()
    StreamTile(vm, tile, multiple = false, fullscreen = true, modifier = Modifier.fillMaxSize())
}

/** Keeps the view naming only a watched stream (`reconciled`). */
@Composable
fun StreamViewFollower(vm: VoiceViewModel, watched: List<String>) {
    LaunchedEffect(watched, vm.streamView) {
        val next = vm.streamView.reconciled(watched)
        if (next != vm.streamView) vm.showInline(next)
    }
}
