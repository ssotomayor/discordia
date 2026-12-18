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
import androidx.compose.foundation.layout.RowScope
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.Icon
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.alpha
import androidx.compose.ui.draw.clip
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Rect
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.layout.boundsInRoot
import androidx.compose.ui.layout.onGloballyPositioned
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import androidx.lifecycle.viewmodel.compose.viewModel
import com.gromi.app.i18n.LocalI18n
import com.gromi.app.i18n.t
import com.gromi.app.model.MyAccount
import com.gromi.app.model.MyVoice
import com.gromi.app.theme.Gromi
import com.gromi.app.theme.MonoFamily
import com.gromi.app.theme.colorMix
import com.gromi.app.ui.AppViewModel
import com.gromi.app.ui.components.Avatar
import com.gromi.app.ui.components.DxIcons
import com.gromi.app.ui.components.TouchTarget
import com.gromi.app.ui.profile.ProfileViewModel
import com.gromi.app.ui.voice.VoiceViewModel
import com.gromi.app.ui.voice.bannerPhase
import com.gromi.app.ui.voice.showsBanner
import com.gromi.app.ui.voice.voiceToneColor

/**
 * `UserPanel`: the call strip and its camera, share and soundboard buttons while a call is up,
 * then my own strip — face, name, rank and progress — with mute and deafen at its end.
 */
@Composable
fun UserPanel(vm: WorkspaceViewModel, voice: MyVoice) {
    val colors = Gromi.colors
    val core = vm.core
    val profile: ProfileViewModel = viewModel(factory = AppViewModel.Factory)
    val calls: VoiceViewModel = viewModel(factory = AppViewModel.Factory)
    val account by core.myAccount.collectAsStateWithLifecycle()
    val inCall = showsBanner(voice.phase)
    var soundboardBounds by remember { mutableStateOf<Rect?>(null) }
    val soundboardAnchor = { soundboardBounds?.let { Offset(it.center.x, it.top) } }
    Column(Modifier.fillMaxWidth()) {
        Box(Modifier.fillMaxWidth().height(1.dp).background(colors.edge))
        if (inCall) {
            CallStrip(voice, onLeave = core::leaveVoice)
            Row(
                Modifier.fillMaxWidth().padding(start = 10.dp, end = 10.dp, bottom = 8.dp),
                horizontalArrangement = Arrangement.spacedBy(8.dp),
            ) {
                AudioButton(
                    if (voice.cameraOn) DxIcons.Camera else DxIcons.CameraOff,
                    when {
                        !voice.cameraAvailable -> t("This build's webview has no camera support.")
                        voice.cameraStarting -> t("Starting your camera…")
                        voice.cameraOn -> t("Turn your camera off")
                        else -> t("Turn your camera on")
                    },
                    if (voice.cameraOn) Tone.Accent else Tone.Plain,
                    enabled = voice.cameraAvailable,
                    // While it is still starting, a press cancels it.
                    onClick = {
                        val call = voice.channelId
                        when {
                            voice.cameraOn || voice.cameraStarting -> core.toggleCamera()
                            call != null -> vm.show(Overlay.CameraSetup(call))
                        }
                    },
                )
                AudioButton(
                    DxIcons.Screen,
                    when {
                        !voice.screenAvailable -> t("Screen capture isn't available in this webview — pressing this will explain why.")
                        voice.sharing -> t("Stop sharing your screen")
                        else -> t("Share your screen")
                    },
                    if (voice.sharing) Tone.Accent else Tone.Plain,
                    onClick = { calls.toggleShare(voice.sharing) },
                )
                AudioButton(
                    DxIcons.Soundboard,
                    t("Soundboard"),
                    if (voice.soundboardOpen) Tone.Accent else Tone.Plain,
                    onLongClick = { calls.pressSoundboard(voice.soundboardOpen, volumePress = true, soundboardAnchor()) },
                    onPlaced = { soundboardBounds = it },
                    onClick = { calls.pressSoundboard(voice.soundboardOpen, volumePress = false, soundboardAnchor()) },
                )
            }
            Box(Modifier.fillMaxWidth().height(1.dp).background(colors.edge))
        }
        voice.error?.let {
            Text(
                LocalI18n.current.message(it),
                color = colors.danger,
                fontSize = 12.sp,
                lineHeight = 17.sp,
                modifier = Modifier.padding(start = 12.dp, end = 12.dp, top = 8.dp),
            )
        }
        Row(
            Modifier.fillMaxWidth().padding(start = 6.dp, end = 6.dp, top = 6.dp, bottom = 6.dp),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            Box(Modifier.weight(1f)) { account?.let { AccountRow(it, profile::open) } }
            ToggleIcon(
                if (voice.muted) DxIcons.MicOff else DxIcons.Mic,
                if (voice.muted) t("Unmute mic") else t("Mute mic"),
                off = voice.muted,
                onClick = core::toggleMute,
            )
            ToggleIcon(
                if (voice.deafened) DxIcons.HeadphonesOff else DxIcons.Headphones,
                if (voice.deafened) t("undeafen") else t("deafen"),
                off = voice.deafened,
                onClick = core::toggleDeafen,
            )
        }
    }
}

/** Mute and deafen: plain while on, the danger tint once off. */
@Composable
private fun ToggleIcon(icon: ImageVector, label: String, off: Boolean, onClick: () -> Unit) {
    val colors = Gromi.colors
    val shape = RoundedCornerShape(12.dp)
    Box(
        Modifier
            .size(TouchTarget)
            .clip(shape)
            .then(if (off) Modifier.background(colorMix(colors.danger, 0.12f, Color.Transparent, 0f)) else Modifier)
            .clickable(role = Role.Button, onClickLabel = label, onClick = onClick),
        contentAlignment = Alignment.Center,
    ) {
        Icon(icon, contentDescription = label, tint = if (off) colors.danger else colors.text, modifier = Modifier.size(21.dp))
    }
}

@Composable
private fun CallStrip(voice: MyVoice, onLeave: () -> Unit) {
    val colors = Gromi.colors
    val (phaseKey, tone) = bannerPhase(voice.phase)
    val dot = voiceToneColor(tone)
    val phase = t(phaseKey)
    val where = voice.channelName ?: t("Voice")
    val rate = voice.pingMs?.let { t("{0} ms · {1} kbps", it.toString(), voice.bitrateKbps.toString()) }
        ?: t("{0} kbps", voice.bitrateKbps.toString())
    Row(
        Modifier.fillMaxWidth().padding(start = 12.dp, end = 12.dp, top = 10.dp, bottom = 8.dp),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(8.dp),
    ) {
        Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(4.dp)) {
            Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                Box(Modifier.size(8.dp).clip(CircleShape).background(dot).semantics { contentDescription = phase })
                Text(
                    where,
                    color = dot,
                    fontSize = 12.5.sp,
                    fontWeight = FontWeight.SemiBold,
                    maxLines = 1,
                    overflow = TextOverflow.Ellipsis,
                    modifier = Modifier.weight(1f, fill = false),
                )
                if (voice.error == null) Text(rate, color = colors.textDim, fontFamily = MonoFamily, fontSize = 10.5.sp, maxLines = 1)
            }
            Text(
                if (voice.error != null) phase
                else if (voice.connected == 1) t("{0} · 1 connected", voice.guildName)
                else t("{0} · {1} connected", voice.guildName, voice.connected.toString()),
                color = colors.textDim,
                fontSize = 11.sp,
                maxLines = 1,
                overflow = TextOverflow.Ellipsis,
            )
        }
        val shape = RoundedCornerShape(8.dp)
        val leave = t("Leave voice")
        Row(
            Modifier
                .heightIn(min = TouchTarget)
                .clickable(role = Role.Button, onClickLabel = leave, onClick = onLeave),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            Row(
                Modifier
                    .height(36.dp)
                    .clip(shape)
                    .background(colorMix(colors.danger, 0.10f, Color.Transparent, 0f))
                    .border(1.dp, colorMix(colors.danger, 0.35f, Color.Transparent, 0f), shape)
                    .padding(horizontal = 10.dp),
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.spacedBy(6.dp),
            ) {
                Icon(DxIcons.PhoneHangup, contentDescription = null, tint = colors.danger, modifier = Modifier.size(16.dp))
                Text(t("Leave"), color = colors.danger, fontSize = 11.5.sp, fontWeight = FontWeight.SemiBold)
            }
        }
    }
}

private enum class Tone { Plain, Danger, Accent }

/** `dxf-channel-audio > button`: 44 dp, rounded 12, the page's background unless tinted. */
@OptIn(ExperimentalFoundationApi::class)
@Composable
private fun RowScope.AudioButton(
    icon: ImageVector,
    label: String,
    tone: Tone,
    enabled: Boolean = true,
    onLongClick: (() -> Unit)? = null,
    onPlaced: ((Rect) -> Unit)? = null,
    onClick: () -> Unit,
) {
    val colors = Gromi.colors
    val shape = RoundedCornerShape(12.dp)
    val (border, tint, fill) = when (tone) {
        Tone.Plain -> Triple(colors.border, colors.textMuted, colors.bg)
        Tone.Danger -> Triple(colors.danger, colors.danger, colors.bg)
        Tone.Accent -> Triple(colors.accent, colors.accent, colors.accentSoft)
    }
    Box(
        Modifier
            .weight(1f)
            .heightIn(min = TouchTarget)
            .then(if (onPlaced == null) Modifier else Modifier.onGloballyPositioned { onPlaced(it.boundsInRoot()) })
            .combinedClickable(enabled = enabled, role = Role.Button, onClickLabel = label, onLongClick = onLongClick, onClick = onClick),
        contentAlignment = Alignment.Center,
    ) {
        Box(
            Modifier
                .fillMaxWidth()
                .height(44.dp)
                .alpha(if (enabled) 1f else 0.5f)
                .clip(shape)
                .background(fill)
                .border(1.dp, border, shape),
            contentAlignment = Alignment.Center,
        ) {
            Icon(icon, contentDescription = label, tint = tint, modifier = Modifier.size(18.dp))
        }
    }
}

/** My face, server name and rank over the guild's XP bar; it opens the profile editor. */
@Composable
private fun AccountRow(account: MyAccount, onEdit: () -> Unit) {
    val colors = Gromi.colors
    val i18n = LocalI18n.current
    Row(
        Modifier
            .fillMaxWidth()
            .heightIn(min = TouchTarget)
            .clip(RoundedCornerShape(12.dp))
            .clickable(role = Role.Button, onClickLabel = t("Edit your profile"), onClick = onEdit)
            .padding(horizontal = 6.dp, vertical = 4.dp),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(10.dp),
    ) {
        Avatar(account.avatar, account.name, size = 36.dp, key = account.pubkey, corner = 10.dp)
        Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(4.dp)) {
            Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                Text(
                    account.name,
                    color = colors.text,
                    fontSize = 13.5.sp,
                    fontWeight = FontWeight.SemiBold,
                    maxLines = 1,
                    overflow = TextOverflow.Ellipsis,
                    modifier = Modifier.weight(1f, fill = false),
                )
                Text(
                    levelLabel(account.progress, i18n),
                    color = colors.up,
                    fontSize = 11.sp,
                    fontWeight = FontWeight.Medium,
                    maxLines = 1,
                    overflow = TextOverflow.Ellipsis,
                )
            }
            XpBar(account.progress.percent, Modifier.height(3.dp).semantics { contentDescription = xpCount(account.progress, i18n) })
        }
    }
}

/** Progress toward the next rank. */
@Composable
fun XpBar(percent: Int, modifier: Modifier) {
    val colors = Gromi.colors
    Box(modifier.fillMaxWidth().clip(CircleShape).background(colors.edge)) {
        Box(
            Modifier
                .fillMaxWidth(percent.coerceIn(0, 100) / 100f)
                .fillMaxHeight()
                .clip(CircleShape)
                .background(colors.accent),
        )
    }
}
