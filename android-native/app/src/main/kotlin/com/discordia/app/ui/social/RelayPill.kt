package com.discordia.app.ui.social

import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.sizeIn
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.discordia.app.i18n.t
import com.discordia.app.model.RelayCount
import com.discordia.app.theme.Ember
import com.discordia.app.theme.MonoFamily
import com.discordia.app.ui.components.BottomSheet
import com.discordia.app.ui.components.GroupedList
import com.discordia.app.ui.components.GroupedRow
import com.discordia.app.ui.components.TouchTarget
import com.discordia.app.ui.home.RelayHealth
import com.discordia.app.ui.home.relayHealth
import com.discordia.app.ui.home.relayHost

@Composable
fun relayColor(relays: RelayCount): Color = when (relayHealth(relays)) {
    RelayHealth.None -> Ember.colors.danger
    RelayHealth.Some -> Ember.colors.warn
    RelayHealth.All -> Ember.colors.up
}

@Composable
fun relaySummary(relays: RelayCount): String = if (relays.up == 0) {
    t("No relays connected")
} else {
    t("{0} of {1} relays connected", relays.up.toString(), relays.total.toString())
}

/** How many of the relays that carry DMs are up; a tap says which. */
@Composable
fun RelayPill(relays: RelayCount, onClick: () -> Unit, modifier: Modifier = Modifier) {
    val colors = Ember.colors
    val shape = RoundedCornerShape(12.dp)
    val description = relaySummary(relays)
    Box(
        modifier
            .sizeIn(minWidth = TouchTarget, minHeight = TouchTarget)
            .clip(shape)
            .clickable(role = Role.Button, onClick = onClick)
            .semantics(mergeDescendants = true) { contentDescription = description },
        contentAlignment = Alignment.Center,
    ) {
        Row(
            Modifier
                .heightIn(min = 32.dp)
                .clip(shape)
                .background(colors.panel)
                .border(1.dp, colors.border, shape)
                .padding(horizontal = 10.dp),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(6.dp),
        ) {
            Box(Modifier.size(8.dp).clip(CircleShape).background(relayColor(relays)))
            Text("${relays.up}/${relays.total}", color = colors.textMuted, fontFamily = MonoFamily, fontSize = 12.sp, fontWeight = FontWeight.Medium)
        }
    }
}

/** Which relay is down is the part the count leaves out. */
@Composable
fun RelaySheet(relays: RelayCount, onClose: () -> Unit) {
    val colors = Ember.colors
    BottomSheet(onDismiss = onClose, title = t("Nostr relays")) {
        Column(Modifier.padding(start = 16.dp, end = 16.dp, bottom = 12.dp), verticalArrangement = Arrangement.spacedBy(12.dp)) {
            Text(
                t("Direct messages travel over these Nostr relays. One is enough to send and receive."),
                color = colors.textMuted,
                fontSize = 13.sp,
                lineHeight = 19.sp,
                modifier = Modifier.padding(horizontal = 4.dp),
            )
            if (relays.links.isNotEmpty()) {
                GroupedList(dividerInset = 34.dp) {
                    for (link in relays.links) {
                        val host = relayHost(link.url)
                        GroupedRow(
                            host,
                            subtitle = if (link.connected) t("connected") else t("not connected"),
                            color = if (link.connected) colors.text else colors.textMuted,
                            minHeight = 52.dp,
                            leading = { Box(Modifier.size(8.dp).clip(CircleShape).background(if (link.connected) colors.up else colors.danger)) },
                        )
                    }
                }
            } else {
                Text(relaySummary(relays), color = colors.textDim, fontSize = 13.sp, maxLines = 2, overflow = TextOverflow.Ellipsis, modifier = Modifier.padding(horizontal = 4.dp))
            }
        }
    }
}
