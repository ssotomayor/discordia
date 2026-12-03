package com.discordia.app.ui.social

import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.WindowInsetsSides
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.only
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.safeDrawing
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.layout.windowInsetsPadding
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.shadow
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.discordia.app.i18n.t
import com.discordia.app.model.RelayCount
import com.discordia.app.theme.Ember
import com.discordia.app.theme.colorMix
import com.discordia.app.ui.components.PopupNote
import com.discordia.app.ui.home.RelayHealth
import com.discordia.app.ui.home.relayHealth
import com.discordia.app.ui.home.relayHost

@Composable
fun RelayPill(relays: RelayCount, onClick: () -> Unit, modifier: Modifier = Modifier) {
    val colors = Ember.colors
    val shape = RoundedCornerShape(12.dp)
    val dot = when (relayHealth(relays)) {
        RelayHealth.None -> colors.danger
        RelayHealth.Some -> colors.warn
        RelayHealth.All -> colors.up
    }
    val description = if (relays.up == 0) {
        t("No relays connected")
    } else {
        t("{0} of {1} relays connected", relays.up.toString(), relays.total.toString())
    }
    Row(
        modifier
            .heightIn(min = 44.dp)
            .clip(shape)
            .background(colorMix(colors.accent, 0.10f, Color.Transparent, 0f))
            .border(1.dp, colorMix(colors.accent, 0.28f, Color.Transparent, 0f), shape)
            .clickable(role = Role.Button, onClick = onClick)
            .semantics(mergeDescendants = true) { contentDescription = description }
            .padding(horizontal = 8.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Box(Modifier.size(7.dp).clip(CircleShape).background(dot))
        Text(
            "${relays.up}/${relays.total}",
            color = colorMix(colors.accent, 0.45f, colors.text, 0.55f),
            fontSize = 12.sp,
            modifier = Modifier.padding(start = 6.dp),
        )
    }
}

/** The pill's `title`: which relay is down is the part the count leaves out. A phone shows it on a tap. */
@Composable
fun RelayDetail(relays: RelayCount, onDismiss: () -> Unit) {
    val colors = Ember.colors
    DropBackdrop(onDismiss)
    val shape = RoundedCornerShape(8.dp)
    Column(
        Modifier
            .windowInsetsPadding(WindowInsets.safeDrawing.only(WindowInsetsSides.Top + WindowInsetsSides.Horizontal))
            .padding(start = 16.dp, top = 60.dp, end = 16.dp)
            .widthIn(max = 320.dp)
            .shadow(10.dp, shape)
            .clip(shape)
            .background(colors.panelSolid)
            .border(1.dp, colors.border, shape)
            .padding(4.dp),
    ) {
        PopupNote(t("Direct messages travel over these Nostr relays. One is enough to send and receive."))
        for (link in relays.links) {
            val host = relayHost(link.url)
            PopupNote(
                if (link.connected) t("· {0} — connected", host) else t("· {0} — not connected", host),
                color = if (link.connected) colors.text else colors.textDim,
            )
        }
    }
}

@Composable
private fun DropBackdrop(onDismiss: () -> Unit) {
    val close = t("Close")
    Box(
        Modifier
            .fillMaxSize()
            .clickable(
                interactionSource = remember { MutableInteractionSource() },
                indication = null,
                onClickLabel = close,
                onClick = onDismiss,
            ),
    )
}
