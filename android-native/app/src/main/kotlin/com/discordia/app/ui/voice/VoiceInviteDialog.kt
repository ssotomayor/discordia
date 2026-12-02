package com.discordia.app.ui.voice

import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Icon
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.alpha
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import com.discordia.app.core.Core
import com.discordia.app.i18n.LocalI18n
import com.discordia.app.i18n.t
import com.discordia.app.model.InvitePeer
import com.discordia.app.model.VoiceInviteTarget
import com.discordia.app.theme.DisplayFamily
import com.discordia.app.theme.DisplayTracking
import com.discordia.app.theme.Ember
import com.discordia.app.theme.MonoFamily
import com.discordia.app.ui.chat.discriminator
import com.discordia.app.ui.components.Avatar
import com.discordia.app.ui.components.DxIcons
import com.discordia.app.ui.components.DxTextField
import com.discordia.app.ui.components.IconAction
import com.discordia.app.ui.components.ModalButton
import com.discordia.app.ui.components.ModalCard

/** `VoiceInviteDialog`: people who may enter the call, each sent a DM that carries the invite. */
@Composable
fun VoiceInviteDialog(core: Core, channelId: String, onClose: () -> Unit) {
    DisposableEffect(channelId) {
        core.openVoiceInvite(channelId)
        onDispose { core.closeVoiceInvite() }
    }
    val target by core.voiceInvite.collectAsStateWithLifecycle()
    val current = target?.takeIf { it.channelId == channelId }
    ModalCard(onDismiss = onClose, maxWidth = 448.dp) {
        when {
            current == null -> Unit
            !current.available -> Unavailable(onClose)
            else -> InviteBody(core, current, onClose)
        }
    }
}

@Composable
private fun Unavailable(onClose: () -> Unit) {
    Column(Modifier.padding(16.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
        Text(t("This voice channel is no longer available."), color = Ember.colors.text, fontSize = 13.sp)
        ModalButton(t("Close"), Ember.colors.textMuted, outlined = true, onClick = onClose)
    }
}

@Composable
private fun ColumnScope.InviteBody(core: Core, target: VoiceInviteTarget, onClose: () -> Unit) {
    val colors = Ember.colors
    val i18n = LocalI18n.current
    var query by rememberSaveable { mutableStateOf("") }
    var queued by rememberSaveable { mutableStateOf(listOf<String>()) }
    var failed by rememberSaveable { mutableStateOf(false) }
    val peers = remember(target.peers, query) { invitePeers(target.peers, query) }
    Row(Modifier.fillMaxWidth().padding(start = 16.dp, top = 12.dp), verticalAlignment = Alignment.Top) {
        Column(Modifier.weight(1f)) {
            Text(t("Better together"), color = colors.text, fontFamily = DisplayFamily, letterSpacing = DisplayTracking, fontSize = 18.sp, fontWeight = FontWeight.SemiBold)
            Text(t("Invite someone to your voice channel."), color = colors.textMuted, fontSize = 12.sp)
        }
        IconAction(DxIcons.Close, t("Close"), onClose, tint = colors.textDim, iconSize = 16.dp)
    }
    Column(
        Modifier.weight(1f, fill = false).verticalScroll(rememberScrollState()).padding(horizontal = 16.dp, vertical = 8.dp),
        verticalArrangement = Arrangement.spacedBy(8.dp),
    ) {
        ChannelChip(target.channelName)
        if (target.restricted) Note(t("Only members with access to this channel are shown."))
        DxTextField(value = query, onValueChange = { query = it }, placeholder = t("Search people"), fontSize = 13f)
        Row(verticalAlignment = Alignment.CenterVertically) {
            Text(t("People"), color = colors.textMuted, fontSize = 12.sp, fontWeight = FontWeight.SemiBold, modifier = Modifier.weight(1f))
            Text(i18n.plural("1 person", "{0} people", peers.size), color = colors.textDim, fontSize = 11.sp)
        }
        if (failed) Note(t("Could not queue the invitation. Try again."), colors.danger)
        if (peers.isEmpty()) Note(t("No eligible people found. Add a contact or open a DM first."))
        for (peer in peers) {
            PersonRow(
                peer,
                queued = peer.pubkey in queued,
                canSend = canSendInvite(peer, target.addressKnown, target.codeKnown),
                onInvite = {
                    if (core.sendVoiceInvite(target.channelId, peer.pubkey)) {
                        queued = queued + peer.pubkey
                        failed = false
                    } else {
                        failed = true
                    }
                },
                onOpenDm = {
                    core.startDm(peer.pubkey)
                    onClose()
                },
            )
        }
        inviteNotice(target.addressKnown, target.codeKnown, target.canCreateInvite)?.let { Note(t(it), if (!target.addressKnown) colors.warn else colors.textDim) }
    }
    Box(Modifier.fillMaxWidth().heightIn(min = 1.dp, max = 1.dp).background(colors.border))
    Column(Modifier.padding(horizontal = 16.dp, vertical = 10.dp), verticalArrangement = Arrangement.spacedBy(4.dp)) {
        Text(
            if (queued.isEmpty()) t("Invitations arrive by private message.") else t("Invitation queued. Open the DM to check delivery."),
            color = colors.textMuted,
            fontSize = 12.sp,
        )
        Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(6.dp)) {
            Icon(DxIcons.Clock, contentDescription = null, tint = colors.textDim, modifier = Modifier.size(12.dp))
            Text(t("Invitations expire after 24 hours and disappear from the chat."), color = colors.textDim, fontSize = 11.sp)
        }
    }
}

@Composable
private fun ChannelChip(name: String) {
    val colors = Ember.colors
    val shape = RoundedCornerShape(10.dp)
    Row(
        Modifier.fillMaxWidth().clip(shape).background(colors.panel2).padding(10.dp),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(10.dp),
    ) {
        Icon(DxIcons.Speaker, contentDescription = null, tint = colors.accent, modifier = Modifier.size(18.dp))
        Column(Modifier.weight(1f)) {
            Text(name, color = colors.text, fontSize = 13.sp, fontWeight = FontWeight.SemiBold, maxLines = 1, overflow = TextOverflow.Ellipsis)
            Text(t("Voice channel"), color = colors.textDim, fontSize = 11.sp)
        }
    }
}

@Composable
private fun Note(text: String, color: Color = Ember.colors.textDim) {
    Text(text, color = color, fontSize = 12.sp, lineHeight = 17.sp)
}

@Composable
private fun PersonRow(peer: InvitePeer, queued: Boolean, canSend: Boolean, onInvite: () -> Unit, onOpenDm: () -> Unit) {
    val colors = Ember.colors
    Row(
        Modifier.fillMaxWidth().heightIn(min = 48.dp),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(10.dp),
    ) {
        Avatar(peer.avatar, peer.name, size = 32.dp, fontSize = 12f)
        Column(Modifier.weight(1f)) {
            Text(peer.name, color = colors.text, fontSize = 13.sp, maxLines = 1, overflow = TextOverflow.Ellipsis)
            Text("#" + discriminator(peer.pubkey), color = colors.textDim, fontFamily = MonoFamily, fontSize = 10.sp)
        }
        if (queued) {
            SendButton(DxIcons.Check, t("Open DM"), "${t("Open DM")}: ${peer.name}", enabled = true, onClick = onOpenDm)
        } else {
            SendButton(DxIcons.Send, t("Invite"), "${t("Invite")}: ${peer.name}", enabled = canSend, onClick = onInvite)
        }
    }
}

@Composable
private fun SendButton(
    icon: ImageVector,
    label: String,
    description: String,
    enabled: Boolean,
    onClick: () -> Unit,
) {
    val colors = Ember.colors
    val shape = RoundedCornerShape(8.dp)
    Box(
        Modifier
            .heightIn(min = 48.dp)
            .clickable(enabled = enabled, role = Role.Button, onClick = onClick)
            .semantics { contentDescription = description },
        contentAlignment = Alignment.Center,
    ) {
        Row(
            Modifier
                .alpha(if (enabled) 1f else 0.4f)
                .clip(shape)
                .border(1.dp, colors.accent.copy(alpha = 0.5f), shape)
                .padding(horizontal = 10.dp, vertical = 6.dp),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(6.dp),
        ) {
            Icon(icon, contentDescription = null, tint = colors.accent, modifier = Modifier.size(14.dp))
            Text(label, color = colors.accent, fontSize = 12.sp, fontWeight = FontWeight.SemiBold)
        }
    }
}
