package com.discordia.app.ui.social

import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.RowScope
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.key
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.selected
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import com.discordia.app.core.Core
import com.discordia.app.i18n.t
import com.discordia.app.model.DmRow
import com.discordia.app.theme.Ember
import com.discordia.app.ui.components.Avatar
import com.discordia.app.ui.components.TouchTarget

/**
 * `RequestList`: conversations from keys I share nothing with (#311). Opening one marks it read
 * and accepts nothing; replying, or Accept, does.
 */
@Composable
fun RequestList(core: Core, onOpen: () -> Unit) {
    val colors = Ember.colors
    val requests by core.dmRequestList.collectAsStateWithLifecycle()
    val selection by core.selection.collectAsStateWithLifecycle()
    if (requests.isEmpty()) {
        Text(
            t("No requests. Messages from people you share no server with, and have not added, wait here."),
            color = colors.textDim,
            fontSize = 12.5.sp,
            lineHeight = 20.sp,
            modifier = Modifier.padding(horizontal = 10.dp, vertical = 12.dp),
        )
    }
    for (row in byRecency(requests)) {
        key(row.channelId) {
            RequestRow(
                row,
                active = selection.channelId == row.channelId,
                onOpen = {
                    core.openDm(row.channelId)
                    onOpen()
                },
                onAccept = { core.acceptDm(row.peerPubkey) },
                onIgnore = { core.ignoreDm(row.peerPubkey) },
                onBlock = { core.blockDm(row.peerPubkey) },
            )
        }
    }
}

@Composable
private fun RequestRow(row: DmRow, active: Boolean, onOpen: () -> Unit, onAccept: () -> Unit, onIgnore: () -> Unit, onBlock: () -> Unit) {
    val colors = Ember.colors
    Column(
        Modifier
            .fillMaxWidth()
            .clip(RoundedCornerShape(10.dp))
            .background(if (active) colors.panel2 else Color.Transparent)
            .padding(horizontal = 10.dp, vertical = 8.dp),
    ) {
        Row(
            Modifier
                .fillMaxWidth()
                .heightIn(min = TouchTarget)
                .clickable(role = Role.Button, onClick = onOpen)
                .semantics { selected = active },
            verticalAlignment = Alignment.CenterVertically,
        ) {
            Avatar(row.avatar, row.name, size = 34.dp)
            Column(Modifier.weight(1f).padding(start = 10.dp)) {
                Text(row.name, color = colors.text, fontSize = 12.5.sp, fontWeight = FontWeight.Medium, maxLines = 1, overflow = TextOverflow.Ellipsis)
                row.last?.let {
                    Text(it.content, color = colors.textMuted, fontSize = 12.5.sp, maxLines = 1, overflow = TextOverflow.Ellipsis, modifier = Modifier.padding(top = 2.dp))
                }
            }
        }
        Row(Modifier.padding(top = 8.dp), horizontalArrangement = Arrangement.spacedBy(6.dp)) {
            Action(t("Accept"), t("Move this conversation to your messages."), colors.accent, colors.accent, onAccept)
            Action(t("Ignore"), t("Hide this request on this machine."), colors.textMuted, colors.borderStrong, onIgnore)
            Action(t("Block"), t("Mute this key in your public Nostr mute list. Its messages are dropped."), colors.danger, colors.danger, onBlock)
        }
    }
}

@Composable
private fun RowScope.Action(label: String, tip: String, color: Color, edge: Color, onClick: () -> Unit) {
    val shape = RoundedCornerShape(6.dp)
    Box(
        Modifier
            .weight(1f)
            .heightIn(min = TouchTarget)
            .clickable(role = Role.Button, onClick = onClick)
            .semantics(mergeDescendants = true) { contentDescription = "$label. $tip" },
        contentAlignment = Alignment.Center,
    ) {
        Text(
            label,
            color = color,
            fontSize = 11.sp,
            fontWeight = FontWeight.SemiBold,
            modifier = Modifier
                .fillMaxWidth()
                .border(1.dp, edge, shape)
                .padding(vertical = 4.dp),
            textAlign = TextAlign.Center,
        )
    }
}
