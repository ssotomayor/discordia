package com.discordia.app.ui.voice

import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.gestures.detectTapGestures
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.RowScope
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableLongStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.alpha
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.shadow
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.layout.Layout
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.semantics.CustomAccessibilityAction
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.customActions
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.Constraints
import androidx.compose.ui.unit.IntOffset
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import com.discordia.app.i18n.t
import com.discordia.app.model.MyVoice
import com.discordia.app.model.SoundboardSound
import com.discordia.app.theme.Ember
import com.discordia.app.ui.components.Backdrop
import com.discordia.app.ui.components.DxIcons
import com.discordia.app.ui.components.DxTextField
import com.discordia.app.ui.components.EmojiMark
import com.discordia.app.ui.components.IconAction
import com.discordia.app.ui.settings.SettingsSlider
import kotlinx.coroutines.delay

/**
 * `SoundboardPopover` above the panel's button; a manager's Add sounds opens guild settings on Soundboard.
 * A press outside closes it, as the workspace's `onpointerdown` did.
 */
@Composable
fun SoundboardPopover(vm: VoiceViewModel, voice: MyVoice, anchor: Offset?, canManage: Boolean, onAddSounds: () -> Unit) {
    val colors = Ember.colors
    val core = vm.core
    val sounds by core.soundboard.collectAsStateWithLifecycle()
    val settings by core.settings.collectAsStateWithLifecycle()
    val adjusting = vm.soundboardAdjusting
    var query by rememberSaveable { mutableStateOf("") }
    val shape = RoundedCornerShape(8.dp)
    Backdrop(dim = false, onDismiss = core::toggleSoundboard)
    AboveAnchor(anchor) {
        Column(
            Modifier
                .shadow(16.dp, shape)
                .clip(shape)
                .background(colors.panelSolid)
                .border(1.dp, colors.border, shape)
                .pointerInput(Unit) { detectTapGestures(onLongPress = { vm.setAdjusting(true) }) },
        ) {
            Row(Modifier.fillMaxWidth().padding(start = 12.dp), verticalAlignment = Alignment.CenterVertically) {
                Text(
                    if (adjusting) t("Soundboard volume") else t("Soundboard"),
                    color = colors.text,
                    fontSize = 12.sp,
                    fontWeight = FontWeight.SemiBold,
                    maxLines = 1,
                    overflow = TextOverflow.Ellipsis,
                    modifier = Modifier.weight(1f),
                )
                if (canManage && !adjusting) {
                    IconAction(DxIcons.Plus, t("Add sounds"), onClick = onAddSounds, tint = colors.textDim, iconSize = 14.dp)
                }
                IconAction(
                    if (adjusting) DxIcons.Soundboard else DxIcons.Speaker,
                    if (adjusting) t("Back to the sounds") else t("Volume — or right-click anywhere here"),
                    onClick = { vm.setAdjusting(!adjusting) },
                    tint = colors.textDim,
                    iconSize = 16.dp,
                )
            }
            Box(Modifier.fillMaxWidth().height(1.dp).background(colors.border))
            if (!adjusting && sounds.isNotEmpty()) {
                DxTextField(
                    value = query,
                    onValueChange = { query = it },
                    placeholder = t("Search sounds…"),
                    fontSize = 12f,
                    modifier = Modifier.padding(start = 8.dp, end = 8.dp, top = 8.dp),
                )
            }
            Column(Modifier.verticalScroll(rememberScrollState()).padding(8.dp)) {
                if (adjusting) {
                    SoundboardVolume(settings.soundboardVolume, core::setSoundboardVolume)
                    Text(
                        t("How loud other people's sounds are for you, and yours to yourself."),
                        color = colors.textDim,
                        fontSize = 10.sp,
                        modifier = Modifier.padding(top = 4.dp),
                    )
                } else {
                    SoundGrid(vm, sounds, query, voice, canManage)
                }
            }
        }
    }
}

@Composable
private fun SoundboardVolume(percent: Int, onChange: (Int) -> Unit) {
    Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(8.dp)) {
        SettingsSlider(t("Soundboard playback volume"), percent, 0..100, "$percent%", onChange, Modifier.weight(1f))
        Text("$percent%", color = Ember.colors.textDim, fontSize = 10.sp)
    }
}

@Composable
private fun SoundGrid(vm: VoiceViewModel, sounds: List<SoundboardSound>, query: String, voice: MyVoice, canManage: Boolean) {
    val colors = Ember.colors
    val (favorites, others) = remember(sounds, query) { soundGroups(sounds, query) }
    val blocked = soundsBlocked(voice.phase, voice.deafened)
    var now by remember { mutableLongStateOf(System.currentTimeMillis()) }
    val lastPlay = vm.lastPlay
    LaunchedEffect(lastPlay) {
        now = System.currentTimeMillis()
        if (lastPlay != null) {
            delay((lastPlay + PLAY_COOLDOWN_MS - now).coerceAtLeast(0))
            now = System.currentTimeMillis()
        }
    }
    val cooling = coolingDown(lastPlay, now)
    soundboardEmpty(sounds.size, favorites.size + others.size, canManage)?.let {
        Text(t(it), color = colors.textDim, fontSize = 11.sp, modifier = Modifier.padding(horizontal = 4.dp, vertical = 2.dp))
    }
    for ((group, isFavorites) in listOf(favorites to true, others to false)) {
        if (group.isNotEmpty()) {
            soundHeading(isFavorites, favorites.isNotEmpty())?.let {
                Text(t(it), color = colors.textMuted, fontSize = 11.sp, fontWeight = FontWeight.SemiBold, modifier = Modifier.padding(4.dp))
            }
            for (row in group.chunked(3)) {
                Row(Modifier.fillMaxWidth().padding(bottom = 6.dp), horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                    for (sound in row) {
                        SoundTile(sound, enabled = sound.ready && blocked == null && !cooling, onPlay = { vm.play(sound.id, System.currentTimeMillis()) }) {
                            vm.core.toggleSoundFavorite(sound.id)
                        }
                    }
                    repeat(3 - row.size) { Spacer(Modifier.weight(1f)) }
                }
            }
        }
    }
}

@Composable
private fun RowScope.SoundTile(sound: SoundboardSound, enabled: Boolean, onPlay: () -> Unit, onFavorite: () -> Unit) {
    val colors = Ember.colors
    val shape = RoundedCornerShape(8.dp)
    val favoriteLabel = if (sound.favorite) t("Remove sound from favorites") else t("Add sound to favorites")
    val loading = t("Loading…")
    Box(Modifier.weight(1f).clip(shape).background(colors.text.copy(alpha = 0.06f))) {
        Row(
            Modifier
                .fillMaxWidth()
                .heightIn(min = 48.dp)
                .clickable(enabled = enabled, role = Role.Button, onClick = onPlay)
                .semantics {
                    contentDescription = if (sound.ready) sound.name else "${sound.name}, $loading"
                    customActions = listOf(CustomAccessibilityAction(favoriteLabel) { onFavorite(); true })
                }
                .alpha(if (enabled) 1f else 0.4f)
                .padding(horizontal = 20.dp),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(6.dp, Alignment.CenterHorizontally),
        ) {
            sound.emoji?.let { EmojiMark(it, sound.emojiMedia, 16.dp, lineHeight = 16.sp) }
            Text(sound.name, color = colors.text, fontSize = 12.sp, fontWeight = FontWeight.Medium, maxLines = 1, overflow = TextOverflow.Ellipsis)
        }
        Box(
            Modifier
                .align(Alignment.TopEnd)
                .size(28.dp)
                .clip(RoundedCornerShape(4.dp))
                .clickable(role = Role.Button, onClickLabel = favoriteLabel, onClick = onFavorite)
                .semantics { contentDescription = "$favoriteLabel: ${sound.name}" },
            contentAlignment = Alignment.TopEnd,
        ) {
            Text(
                if (sound.favorite) "★" else "☆",
                color = if (sound.favorite) colors.accent else colors.textDim,
                fontSize = 11.sp,
                modifier = Modifier.padding(top = 2.dp, end = 4.dp),
            )
        }
    }
}

/**
 * Opens above [anchor] when there is room, since the voice panel sits low, else under it; 440 dp
 * wide at most and half the screen tall, kept 8 dp inside it.
 */
@Composable
private fun AboveAnchor(anchor: Offset?, content: @Composable () -> Unit) {
    val density = LocalDensity.current
    val margin = with(density) { 8.dp.roundToPx() }
    val widest = with(density) { 440.dp.roundToPx() }
    val room = with(density) { 240.dp.toPx() }
    val below = with(density) { 44.dp.roundToPx() }
    Layout(content, Modifier.fillMaxSize()) { measurables, constraints ->
        val width = minOf(widest, constraints.maxWidth - 2 * margin).coerceAtLeast(0)
        val placeable = measurables.firstOrNull()?.measure(
            Constraints(minWidth = width, maxWidth = width, maxHeight = constraints.maxHeight / 2),
        )
        layout(constraints.maxWidth, constraints.maxHeight) {
            placeable?.let {
                val at = anchor ?: Offset(constraints.maxWidth / 2f, constraints.maxHeight.toFloat())
                val x = (at.x - it.width / 2f).toInt().coerceIn(margin, (constraints.maxWidth - it.width - margin).coerceAtLeast(margin))
                val y = if (at.y > room) at.y.toInt() - margin - it.height else at.y.toInt() + below
                it.place(IntOffset(x, y.coerceIn(margin, (constraints.maxHeight - it.height - margin).coerceAtLeast(margin))))
            }
        }
    }
}
