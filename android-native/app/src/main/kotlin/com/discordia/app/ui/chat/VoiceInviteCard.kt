package com.discordia.app.ui.chat

import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.Icon
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import com.discordia.app.i18n.t
import com.discordia.app.model.MessageRow
import com.discordia.app.model.VoiceInviteCard
import com.discordia.app.theme.Ember
import com.discordia.app.ui.components.DxIcons
import com.discordia.app.ui.voice.InviteCardState
import com.discordia.app.ui.voice.VoiceViewModel
import com.discordia.app.ui.voice.inviteCardState

/** [row]'s invite card, against the call I am in now. */
@Composable
fun VoiceInviteRowCard(vm: VoiceViewModel, conversationId: String, row: MessageRow) {
    val invite = row.voiceInvite ?: return
    val voice by vm.core.myVoice.collectAsStateWithLifecycle()
    val state = inviteCardState(invite.channelId, voice.channelId, row.expiresAtMillis, System.currentTimeMillis())
    VoiceInviteCardRow(invite, state) { vm.acceptInvite(conversationId, row.id) }
}

/** `VoiceInviteCardRow` under an invite's text; an expired one is never drawn, its row being gone. */
@Composable
fun VoiceInviteCardRow(invite: VoiceInviteCard, state: InviteCardState, onJoin: () -> Unit) {
    if (state == InviteCardState.Expired) return
    val colors = Ember.colors
    val shape = RoundedCornerShape(12.dp)
    Row(
        Modifier
            .padding(top = 6.dp)
            .widthIn(max = 448.dp)
            .fillMaxWidth()
            .clip(shape)
            .background(colors.panel2)
            .border(1.dp, colors.border, shape)
            .padding(12.dp),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(12.dp),
    ) {
        Box(
            Modifier.size(36.dp).clip(RoundedCornerShape(8.dp)).background(colors.accentSoft),
            contentAlignment = Alignment.Center,
        ) {
            Icon(DxIcons.Speaker, contentDescription = null, tint = colors.accent, modifier = Modifier.size(20.dp))
        }
        Column(Modifier.weight(1f)) {
            Text(
                invite.channelName.ifEmpty { t("Voice channel") },
                color = colors.text,
                fontSize = 14.sp,
                fontWeight = FontWeight.SemiBold,
                maxLines = 1,
                overflow = TextOverflow.Ellipsis,
            )
            Text(invite.guildName.ifEmpty { t("Community") }, color = colors.textDim, fontSize = 12.sp, maxLines = 1, overflow = TextOverflow.Ellipsis)
        }
        if (state == InviteCardState.Connected) {
            Text(
                t("Connected"),
                color = colors.up,
                fontSize = 12.sp,
                fontWeight = FontWeight.Medium,
                modifier = Modifier
                    .clip(RoundedCornerShape(8.dp))
                    .background(colors.up.copy(alpha = 0.1f))
                    .padding(horizontal = 12.dp, vertical = 6.dp),
            )
        } else {
            Box(
                Modifier.heightIn(min = 48.dp).clickable(role = Role.Button, onClick = onJoin),
                contentAlignment = Alignment.Center,
            ) {
                Text(
                    t("Join voice channel"),
                    color = Color.Black,
                    fontSize = 12.sp,
                    fontWeight = FontWeight.SemiBold,
                    modifier = Modifier
                        .clip(RoundedCornerShape(8.dp))
                        .background(colors.accent)
                        .padding(horizontal = 12.dp, vertical = 6.dp),
                )
            }
        }
    }
}
