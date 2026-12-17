package com.gromi.app.ui.workspace

import androidx.compose.foundation.ExperimentalFoundationApi
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.combinedClickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.sizeIn
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.Icon
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.key
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.alpha
import androidx.compose.ui.draw.clip
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.semantics.stateDescription
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.gromi.app.i18n.I18n
import com.gromi.app.i18n.LocalI18n
import com.gromi.app.i18n.t
import com.gromi.app.model.Channel
import com.gromi.app.model.VoiceOccupant
import com.gromi.app.model.VoiceSignal
import com.gromi.app.theme.Gromi
import com.gromi.app.theme.colorMix
import com.gromi.app.ui.components.Avatar
import com.gromi.app.ui.components.DxIcons
import com.gromi.app.ui.components.PressPoint
import com.gromi.app.ui.components.SpeakingHat
import com.gromi.app.ui.components.TouchTarget
import com.gromi.app.ui.components.trackPress
import com.gromi.app.ui.voice.opensVoiceMenu

/**
 * `VoiceChannelRow`: green while I am in it, where a tap does nothing — leaving is the hang-up
 * button's. Its occupants hang under it.
 */
@OptIn(ExperimentalFoundationApi::class)
@Composable
fun VoiceChannelRow(
    channel: Channel,
    connected: Boolean,
    canInvite: Boolean,
    occupants: List<VoiceOccupant>,
    inThisCall: Boolean,
    onJoin: () -> Unit,
    onMenu: ((Channel, Offset) -> Unit)?,
    onInvite: (String) -> Unit,
    occupantActions: OccupantActions,
) {
    val colors = Gromi.colors
    val press = remember { PressPoint() }
    val hold: () -> Unit = { press.inRoot()?.let { onMenu?.invoke(channel, it) } }
    val shape = RoundedCornerShape(8.dp)
    val tint = if (connected) colors.up else colors.textMuted
    Column(Modifier.fillMaxWidth()) {
        Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(4.dp)) {
            Row(
                Modifier
                    .weight(1f)
                    .heightIn(min = TouchTarget)
                    .clip(shape)
                    .background(if (connected) colorMix(colors.up, 0.12f, Color.Transparent, 0f) else Color.Transparent)
                    .trackPress(press)
                    .combinedClickable(
                        role = Role.Button,
                        onClickLabel = if (connected) null else t("Join"),
                        onLongClickLabel = if (onMenu != null) t("More") else null,
                        onLongClick = if (onMenu != null) hold else null,
                        onClick = { if (!connected) onJoin() },
                    )
                    .padding(horizontal = 10.dp, vertical = 4.dp),
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.spacedBy(8.dp),
            ) {
                Icon(DxIcons.Speaker, contentDescription = t("Voice channel"), tint = colors.textDim, modifier = Modifier.size(16.dp))
                Column(Modifier.weight(1f)) {
                    Text(channel.name, color = tint, fontSize = 13.5.sp, maxLines = 1, overflow = TextOverflow.Ellipsis)
                    channel.topic?.let {
                        Text(it, color = colors.textDim, fontSize = 11.sp, lineHeight = 13.sp, maxLines = 1, overflow = TextOverflow.Ellipsis)
                    }
                }
                if (channel.access != null) Lock(channel.isHidden)
            }
            if (connected && canInvite) {
                SmallIconButton(DxIcons.UserPlus, t("Invite to voice by DM"), colors.textDim) { onInvite(channel.id) }
            }
        }
        if (occupants.isNotEmpty()) {
            Column(Modifier.padding(start = 20.dp, top = 2.dp)) {
                for (occupant in occupants) {
                    key(occupant.pubkey) {
                        VoiceOccupantRow(occupant, inThisCall, occupantActions)
                    }
                }
            }
        }
    }
}

/** What an occupant row does; [onMenu] and [onSignal] take where the finger was, in root coordinates. */
class OccupantActions(
    val onProfile: (String) -> Unit,
    val onMenu: (String, Offset) -> Unit,
    val onSignal: (String, Offset) -> Unit,
    val onWatchScreen: (String) -> Unit,
    val onWatchCamera: (String) -> Unit,
)

/**
 * `VoiceOccupant`: a tap opens the profile card, a long press the voice menu (`voice_menu.rs`),
 * never on myself. The volume mark opens the same menu.
 */
@OptIn(ExperimentalFoundationApi::class)
@Composable
private fun VoiceOccupantRow(occupant: VoiceOccupant, inThisCall: Boolean, actions: OccupantActions) {
    val colors = Gromi.colors
    val i18n = LocalI18n.current
    val press = remember { PressPoint() }
    val menu = opensVoiceMenu(occupant.isSelf)
    val state = occupantState(occupant, i18n)
    Row(
        Modifier
            .fillMaxWidth()
            .heightIn(min = 36.dp)
            .clip(RoundedCornerShape(4.dp))
            .trackPress(press)
            .combinedClickable(
                role = Role.Button,
                onClickLabel = t("Click to view profile"),
                onLongClickLabel = if (menu) t("Volume for you") else null,
                onLongClick = if (menu) ({ press.inRoot()?.let { actions.onMenu(occupant.pubkey, it) } }) else null,
                onClick = { actions.onProfile(occupant.pubkey) },
            )
            .then(if (state.isEmpty()) Modifier else Modifier.semantics { stateDescription = state })
            .padding(horizontal = 8.dp),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(6.dp),
    ) {
        TalkingAvatar(occupant.avatar, occupant.name, occupant.speaking)
        Text(
            if (occupant.isSelf) occupant.name + i18n.t(" (you)") else occupant.name,
            color = colors.textMuted,
            fontSize = 12.sp,
            maxLines = 1,
            overflow = TextOverflow.Ellipsis,
            modifier = Modifier.weight(1f),
        )
        occupant.recentSound?.let { sound ->
            Text(
                "♪ $sound",
                color = colors.accentStrong,
                fontSize = 9.sp,
                maxLines = 1,
                overflow = TextOverflow.Ellipsis,
                modifier = Modifier.widthIn(max = 72.dp).semantics { contentDescription = i18n.t("played {0}", sound) },
            )
        }
        when {
            occupant.deafened -> StateIcon(DxIcons.HeadphonesOff, t("deafened"), colors.danger)
            occupant.muted -> StateIcon(DxIcons.MicOff, t("Microphone muted"), colors.danger)
        }
        if (!occupant.isSelf && (occupant.locallyMuted || occupant.volume != 100)) {
            val label = if (occupant.locallyMuted) {
                t("Muted for you — click for options")
            } else {
                t("{0}% for you — click for options", occupant.volume.toString())
            }
            AnchoredIconButton(
                if (occupant.locallyMuted) DxIcons.SpeakerOff else DxIcons.Speaker,
                label,
                if (occupant.locallyMuted) colors.danger else colors.accent,
            ) { at -> actions.onMenu(occupant.pubkey, at) }
        }
        if (occupant.sharing) {
            val (label, enabled) = screenButton(occupant, inThisCall)
            WatchButton(DxIcons.Screen, t(label), occupant.watchingScreen, enabled) { actions.onWatchScreen(occupant.pubkey) }
        }
        if (occupant.camera) {
            val (label, enabled) = cameraButton(occupant, inThisCall)
            WatchButton(DxIcons.Camera, t(label), occupant.watchingCamera, enabled) { actions.onWatchCamera(occupant.pubkey) }
        }
        occupant.signal?.let { signal -> SignalButton(signal, occupant.isSelf) { at -> actions.onSignal(occupant.pubkey, at) } }
    }
}

/** What TalkBack hears after the name: the mic and sound state the icons show. The catalog has no word for speaking yet. */
private fun occupantState(occupant: VoiceOccupant, i18n: I18n): String = when {
    occupant.deafened -> i18n.t("deafened")
    occupant.muted -> i18n.t("Microphone muted")
    else -> ""
}

/** `talk_ring`: a 2 dp success ring while they speak in my call, and the hat over it. */
@Composable
private fun TalkingAvatar(picture: String?, name: String, speaking: Boolean) {
    val shape = RoundedCornerShape(7.dp)
    Box {
        Box(
            Modifier
                .size(24.dp)
                .border(2.dp, if (speaking) Gromi.colors.success else Color.Transparent, shape),
            contentAlignment = Alignment.Center,
        ) {
            Avatar(picture, name, size = 20.dp, fontSize = 9f)
        }
        if (speaking) SpeakingHat(Modifier.offset(x = 6.dp, y = (-9).dp))
    }
}

@Composable
private fun StateIcon(icon: ImageVector, description: String, tint: Color) {
    Icon(icon, contentDescription = description, tint = tint, modifier = Modifier.size(16.dp))
}

@Composable
fun SmallIconButton(icon: ImageVector, label: String, tint: Color, onClick: () -> Unit) {
    Box(
        Modifier
            .sizeIn(minWidth = TouchTarget, minHeight = TouchTarget)
            .clip(RoundedCornerShape(8.dp))
            .clickable(role = Role.Button, onClickLabel = label, onClick = onClick),
        contentAlignment = Alignment.Center,
    ) {
        Icon(icon, contentDescription = label, tint = tint, modifier = Modifier.size(16.dp))
    }
}

@Composable
private fun WatchButton(icon: ImageVector, label: String, watching: Boolean, enabled: Boolean, onClick: () -> Unit) {
    val colors = Gromi.colors
    Box(
        Modifier
            .sizeIn(minWidth = TouchTarget, minHeight = TouchTarget)
            .clickable(enabled = enabled, role = Role.Button, onClickLabel = label, onClick = onClick)
            .semantics { contentDescription = label },
        contentAlignment = Alignment.Center,
    ) {
        Box(
            Modifier
                .size(20.dp)
                .alpha(if (enabled) 1f else 0.7f)
                .clip(RoundedCornerShape(4.dp))
                .background(if (watching) colors.danger.copy(alpha = 0.2f) else Color.Transparent),
            contentAlignment = Alignment.Center,
        ) {
            Icon(icon, contentDescription = null, tint = colors.danger, modifier = Modifier.size(14.dp))
        }
    }
}

/** An icon button that reports where it sits, for a menu opened from it. */
@Composable
private fun AnchoredIconButton(icon: ImageVector, label: String, tint: Color, onClick: (Offset) -> Unit) {
    val press = remember { PressPoint() }
    Box(
        Modifier
            .sizeIn(minWidth = TouchTarget, minHeight = TouchTarget)
            .clip(RoundedCornerShape(8.dp))
            .trackPress(press)
            .clickable(role = Role.Button, onClickLabel = label) { press.inRoot()?.let(onClick) },
        contentAlignment = Alignment.Center,
    ) {
        Icon(icon, contentDescription = label, tint = tint, modifier = Modifier.size(16.dp))
    }
}

/** `VoiceQualitySignal`: bars by health; a tap shows the diagnostics its tooltip held. */
@Composable
private fun SignalButton(signal: VoiceSignal, isSelf: Boolean, onClick: (Offset) -> Unit) {
    val colors = Gromi.colors
    val (icon, tint) = when (signal) {
        VoiceSignal.Excellent, VoiceSignal.Good -> DxIcons.SignalGood to colors.success
        VoiceSignal.Poor -> DxIcons.SignalPoor to colors.warn
        VoiceSignal.Lost -> DxIcons.SignalLost to colors.danger
        VoiceSignal.Unknown -> DxIcons.SignalGood to colors.textDim
    }
    Box(Modifier.alpha(0.7f)) {
        AnchoredIconButton(icon, t(signalLabel(signal, isSelf)), tint, onClick)
    }
}
