package com.discordia.app.ui.call

import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.RowScope
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.Icon
import androidx.compose.material3.Slider
import androidx.compose.material3.SliderDefaults
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableLongStateOf
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.alpha
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.semantics.LiveRegionMode
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.liveRegion
import androidx.compose.ui.semantics.paneTitle
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.semantics.toggleableState
import androidx.compose.ui.state.ToggleableState
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.em
import androidx.compose.ui.unit.sp
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import com.discordia.app.i18n.LocalI18n
import com.discordia.app.i18n.t
import com.discordia.app.model.CallPhase
import com.discordia.app.model.DmCall
import com.discordia.app.model.MyVoice
import com.discordia.app.theme.Ember
import com.discordia.app.theme.colorMix
import com.discordia.app.ui.components.Avatar
import com.discordia.app.ui.components.DxIcons
import com.discordia.app.ui.components.TouchTarget
import kotlinx.coroutines.delay

/**
 * `CallPanel`: who, where the call is, what to do about it, and the two volumes once it is ours.
 * [embedded] fills its slot; otherwise it is the floating card Home shows top right.
 */
@Composable
fun CallPanel(vm: CallViewModel, modifier: Modifier = Modifier, embedded: Boolean = false) {
    val call by vm.call.collectAsStateWithLifecycle()
    val voice by vm.voice.collectAsStateWithLifecycle()
    val mic by vm.micVolume.collectAsStateWithLifecycle()
    val current = call ?: return
    val colors = Ember.colors
    val shape = if (embedded) RoundedCornerShape(0.dp) else RoundedCornerShape(14.dp)
    val title = t("Private voice call")
    Column(
        modifier
            .fillMaxWidth()
            .clip(shape)
            .background(colors.panelSolid)
            .border(1.dp, colors.borderStrong, shape)
            .semantics { paneTitle = title },
    ) {
        Box(Modifier.fillMaxWidth().height(3.dp).background(toneColor(statusTone(current.phase))))
        CallSummary(current, voice)
        CallButtons(vm, current, voice)
        if (showsVolumes(current.phase)) {
            VolumeRow(
                label = t("Microphone volume"),
                value = mic,
                shown = "$mic%",
                enabled = true,
                note = t("Changes how loud your contact hears you."),
                onChange = vm::setMicVolume,
            )
            PeerVolumeRow(vm, current, voice.deafened)
        }
    }
}

@Composable
private fun toneColor(tone: CallTone): Color = when (tone) {
    CallTone.Success -> Ember.colors.success
    CallTone.Warn -> Ember.colors.warn
    CallTone.Accent -> Ember.colors.accent
}

@Composable
private fun CallSummary(call: DmCall, voice: MyVoice) {
    val colors = Ember.colors
    val i18n = LocalI18n.current
    val tone = toneColor(statusTone(call.phase))
    Column(Modifier.padding(16.dp)) {
        Row(verticalAlignment = Alignment.CenterVertically) {
            Avatar(call.peerAvatar, call.peerName, size = 40.dp, fontSize = 14f)
            Column(Modifier.weight(1f).padding(start = 12.dp)) {
                Row(verticalAlignment = Alignment.CenterVertically) {
                    Icon(DxIcons.Shield, contentDescription = null, tint = colors.textDim, modifier = Modifier.size(11.dp))
                    Text(t("PRIVATE VOICE CALL"), color = colors.textDim, fontSize = 10.sp, letterSpacing = 0.06.em, modifier = Modifier.padding(start = 5.dp))
                }
                Text(
                    call.peerName,
                    color = colors.text,
                    fontSize = 16.sp,
                    fontWeight = FontWeight.SemiBold,
                    maxLines = 1,
                    overflow = TextOverflow.Ellipsis,
                    modifier = Modifier.padding(top = 3.dp),
                )
            }
        }
        Row(Modifier.padding(top = 15.dp), verticalAlignment = Alignment.CenterVertically) {
            Row(
                Modifier.semantics(mergeDescendants = true) { liveRegion = LiveRegionMode.Polite },
                verticalAlignment = Alignment.CenterVertically,
            ) {
                Box(Modifier.size(6.dp).clip(CircleShape).background(tone))
                Text(i18n.t(phaseLabel(call.phase)), color = tone, fontSize = 12.sp, modifier = Modifier.padding(start = 7.dp))
            }
            // Outside the live region: a clock announced every second would drown the phase out.
            val since = call.sinceMillis
            if (call.phase == CallPhase.Connected && since != null) Timer(since, tone)
        }
        Text(
            i18n.t(phaseHint(call.phase, guildBusy(voice))),
            color = colors.textDim,
            fontSize = 11.sp,
            lineHeight = 16.sp,
            modifier = Modifier.padding(top = 6.dp),
        )
        call.microphoneError?.let { error ->
            Text(
                t("Microphone unavailable — retrying. {0}", i18n.message(error)),
                color = colors.warn,
                fontSize = 11.sp,
                modifier = Modifier.padding(top = 6.dp).semantics { liveRegion = LiveRegionMode.Polite },
            )
        }
    }
}

@Composable
private fun Timer(since: Long, color: Color) {
    val now = remember { mutableLongStateOf(System.currentTimeMillis()) }
    LaunchedEffect(since) {
        while (true) {
            now.longValue = System.currentTimeMillis()
            delay(1000 - now.longValue % 1000)
        }
    }
    Text(" · " + elapsed(since, now.longValue), color = color, fontSize = 12.sp)
}

@Composable
private fun CallButtons(vm: CallViewModel, call: DmCall, voice: MyVoice) {
    Row(Modifier.padding(start = 16.dp, end = 16.dp, bottom = 16.dp), horizontalArrangement = Arrangement.spacedBy(8.dp)) {
        when (controlsFor(call.phase)) {
            CallControls.AnswerOrDecline -> {
                CallControl(DxIcons.Phone, t("Accept"), Tone.Accept, onPress = vm::accept)
                CallControl(DxIcons.PhoneHangup, t("Decline"), Tone.Danger, onPress = vm::decline)
            }
            CallControls.EndOnly -> CallControl(DxIcons.PhoneHangup, t("End call"), Tone.Danger, onPress = vm::end)
            CallControls.Full -> {
                val silenced = voice.muted || voice.deafened
                CallControl(
                    if (silenced) DxIcons.MicOff else DxIcons.Mic,
                    if (voice.muted) t("Unmute mic") else t("Mute mic"),
                    Tone.Neutral,
                    active = silenced,
                    toggle = true,
                    disabled = voice.deafened,
                    disabledNote = t("Undeafen before enabling your microphone"),
                    onPress = vm::toggleMute,
                )
                CallControl(
                    if (voice.deafened) DxIcons.HeadphonesOff else DxIcons.Headphones,
                    if (voice.deafened) t("Undeafen") else t("Deafen"),
                    Tone.Neutral,
                    active = voice.deafened,
                    toggle = true,
                    onPress = vm::toggleDeafen,
                )
                LocalI18n.current.t(hangUpLabel(call.phase)).let { label ->
                    CallControl(DxIcons.PhoneHangup, label, Tone.Danger, onPress = vm::end)
                }
            }
        }
    }
}

private enum class Tone { Neutral, Accept, Danger }

@Composable
private fun RowScope.CallControl(
    icon: ImageVector,
    label: String,
    tone: Tone,
    active: Boolean = false,
    toggle: Boolean = false,
    disabled: Boolean = false,
    disabledNote: String? = null,
    onPress: () -> Unit,
) {
    val colors = Ember.colors
    val (fg, bg, edge) = when {
        tone == Tone.Danger || active -> Triple(
            colors.danger,
            colorMix(colors.danger, 0.10f, Color.Transparent, 0f),
            colorMix(colors.danger, 0.30f, Color.Transparent, 0f),
        )
        tone == Tone.Accept -> Triple(
            colors.success,
            colorMix(colors.success, 0.12f, Color.Transparent, 0f),
            colorMix(colors.success, 0.40f, Color.Transparent, 0f),
        )
        else -> Triple(colors.textMuted, colors.bg2, colors.border)
    }
    val shape = RoundedCornerShape(9.dp)
    Column(
        Modifier
            .weight(1f)
            .heightIn(min = 58.dp)
            .clip(shape)
            .background(bg)
            .border(1.dp, edge, shape)
            .clickable(enabled = !disabled, role = if (toggle) Role.Switch else Role.Button, onClick = onPress)
            .semantics(mergeDescendants = true) {
                contentDescription = if (disabled && disabledNote != null) "$label. $disabledNote" else label
                if (toggle) toggleableState = ToggleableState(active)
            }
            .alpha(if (disabled) 0.5f else 1f)
            .padding(horizontal = 5.dp, vertical = 9.dp),
        horizontalAlignment = Alignment.CenterHorizontally,
        verticalArrangement = Arrangement.spacedBy(7.dp, Alignment.CenterVertically),
    ) {
        Icon(icon, contentDescription = null, tint = fg, modifier = Modifier.size(16.dp))
        Text(label, color = fg, fontSize = 11.sp, fontWeight = FontWeight.Medium, maxLines = 1, overflow = TextOverflow.Ellipsis)
    }
}

@Composable
private fun VolumeRow(
    label: String,
    value: Int,
    shown: String,
    enabled: Boolean,
    note: String?,
    leading: (@Composable () -> Unit)? = null,
    onChange: (Int) -> Unit,
) {
    val colors = Ember.colors
    Column(
        Modifier
            .fillMaxWidth()
            .background(colors.bg2)
            .padding(horizontal = 16.dp, vertical = 12.dp),
    ) {
        Row(Modifier.fillMaxWidth().padding(bottom = 4.dp), verticalAlignment = Alignment.CenterVertically) {
            Text(label, color = colors.textMuted, fontSize = 11.sp, modifier = Modifier.weight(1f))
            Text(shown, color = colors.textDim, fontSize = 11.sp)
        }
        Row(verticalAlignment = Alignment.CenterVertically) {
            leading?.invoke()
            Slider(
                value = value.toFloat(),
                onValueChange = { onChange(snapVolume(it)) },
                valueRange = 0f..MAX_CALL_VOLUME.toFloat(),
                steps = MAX_CALL_VOLUME / CALL_VOLUME_STEP - 1,
                enabled = enabled,
                colors = SliderDefaults.colors(thumbColor = colors.accent, activeTrackColor = colors.accent, inactiveTrackColor = colors.border),
                modifier = Modifier
                    .weight(1f)
                    .semantics { contentDescription = label },
            )
        }
        note?.let { Text(it, color = colors.textDim, fontSize = 10.sp, modifier = Modifier.padding(top = 2.dp)) }
    }
    Box(Modifier.fillMaxWidth().height(1.dp).background(colors.border))
}

@Composable
private fun PeerVolumeRow(vm: CallViewModel, call: DmCall, deafened: Boolean) {
    val colors = Ember.colors
    val silent = call.peerMuted || deafened
    val volume = call.peerVolume.coerceAtMost(MAX_CALL_VOLUME)
    val toggleLabel = if (call.peerMuted) t("Unmute contact") else t("Mute contact")
    VolumeRow(
        label = t("Call volume"),
        value = volume,
        shown = if (silent) t("Muted") else "$volume%",
        enabled = !deafened,
        note = null,
        leading = {
            Box(
                Modifier
                    .size(TouchTarget)
                    .clickable(role = Role.Switch, onClickLabel = toggleLabel) { vm.setPeerMuted(call.peer, !call.peerMuted) }
                    .semantics { contentDescription = toggleLabel },
                contentAlignment = Alignment.Center,
            ) {
                Icon(if (silent) DxIcons.SpeakerOff else DxIcons.Speaker, contentDescription = null, tint = colors.textMuted, modifier = Modifier.size(18.dp))
            }
        },
        onChange = { vm.setPeerVolume(call.peer, it) },
    )
}

/** `CallButton`: rings [peer], or says why it cannot while another call is on. */
@Composable
fun CallButton(vm: CallViewModel, peer: String, redial: Boolean = false) {
    val colors = Ember.colors
    val call by vm.call.collectAsStateWithLifecycle()
    val voice by vm.voice.collectAsStateWithLifecycle()
    val blocked = callBlocked(call != null, voice)
    val label = if (redial) t("Call back") else t("Call")
    val why = if (blocked) t("End your current voice session to start a call") else t("Start a private voice call")
    val shape = RoundedCornerShape(8.dp)
    // A header has room for the glyph only; a call record keeps the worded button.
    if (!redial) {
        Box(
            Modifier
                .size(TouchTarget)
                .clip(RoundedCornerShape(12.dp))
                .alpha(if (blocked) 0.45f else 1f)
                .clickable(enabled = !blocked, role = Role.Button) { vm.start(peer) }
                .semantics(mergeDescendants = true) { contentDescription = "$label. $why" },
            contentAlignment = Alignment.Center,
        ) {
            Icon(DxIcons.Phone, contentDescription = null, tint = colors.text, modifier = Modifier.size(22.dp))
        }
        return
    }
    Box(
        Modifier
            .heightIn(min = TouchTarget)
            .clickable(enabled = !blocked, role = Role.Button) { vm.start(peer) }
            .semantics(mergeDescendants = true) { contentDescription = "$label. $why" },
        contentAlignment = Alignment.Center,
    ) {
        Row(
            Modifier
                .alpha(if (blocked) 0.45f else 1f)
                .clip(shape)
                .background(colors.bg2)
                .border(1.dp, colors.border, shape)
                .padding(horizontal = 11.dp, vertical = 7.dp),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(7.dp),
        ) {
            Icon(DxIcons.Phone, contentDescription = null, tint = colors.textMuted, modifier = Modifier.size(16.dp))
            Text(label, color = colors.textMuted, fontSize = 12.sp)
        }
    }
}
