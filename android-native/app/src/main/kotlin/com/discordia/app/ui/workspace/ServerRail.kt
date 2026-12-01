package com.discordia.app.ui.workspace

import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.sizeIn
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.key
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.alpha
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.selected
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.discordia.app.i18n.t
import com.discordia.app.model.ConnectionStatus
import com.discordia.app.model.Fingerprint
import com.discordia.app.model.Guild
import com.discordia.app.model.KnownServer
import com.discordia.app.theme.Ember
import com.discordia.app.theme.colorMix
import com.discordia.app.ui.components.TouchTarget
import com.discordia.app.ui.components.dashedBorder

/** `guilds.rs` `GuildsSidebar` in the 64 dp column of the Channels page. */
@Composable
fun ServerRail(
    known: List<KnownServer>,
    current: KnownServer,
    status: ConnectionStatus,
    guilds: List<Guild>,
    selectedGuild: String?,
    onPickGuild: (String) -> Unit,
    onSwitchServer: (KnownServer) -> Unit,
    modifier: Modifier = Modifier,
) {
    val index = known.indexOfFirst { it.key == current.key }
    val before = if (index < 0) known else known.subList(0, index)
    val after = if (index < 0) emptyList() else known.subList(index + 1, known.size)
    Column(
        modifier
            .fillMaxHeight()
            .verticalScroll(rememberScrollState())
            .padding(vertical = 16.dp),
        horizontalAlignment = Alignment.CenterHorizontally,
        verticalArrangement = Arrangement.spacedBy(14.dp),
    ) {
        DmHomeButton()
        Separator()
        for (server in before) {
            key(server.key) {
                OtherServer(server, onSwitchServer)
                Separator()
            }
        }
        ServerHeader(current, status)
        for (guild in guilds) {
            key(guild.id) { GuildIcon(guild, selected = guild.id == selectedGuild, onClick = { onPickGuild(guild.id) }) }
        }
        DashedTile(t("Add a guild on this server"), "+", onClick = ::addGuildSeam)
        for (server in after) {
            key(server.key) {
                Separator()
                OtherServer(server, onSwitchServer)
            }
        }
        Separator()
        AddServerButton()
    }
}

// The DM home, the guild and server dialogs arrive with the DMs and settings phases (#566).
@Composable
private fun DmHomeButton() {
}

private fun addGuildSeam() = Unit

@Composable
private fun AddServerButton() {
    val colors = Ember.colors
    val shape = RoundedCornerShape(8.dp)
    val label = t("Add a server")
    Box(
        Modifier
            .sizeIn(minWidth = TouchTarget, minHeight = TouchTarget)
            .clip(shape)
            .clickable(role = Role.Button, onClickLabel = label) { }
            .semantics { contentDescription = label },
        contentAlignment = Alignment.Center,
    ) {
        Text(t("+ server"), color = colors.textDim, fontSize = 10.sp)
    }
}

@Composable
private fun Separator() {
    Box(Modifier.width(24.dp).height(1.dp).background(Ember.colors.border))
}

@Composable
private fun ServerHeader(server: KnownServer, status: ConnectionStatus) {
    val colors = Ember.colors
    val dot = when (status) {
        ConnectionStatus.Ready -> colors.up
        ConnectionStatus.Connecting, ConnectionStatus.Reconnecting -> colors.warn
        ConnectionStatus.Disconnected -> colors.textDim
    }
    Row(
        Modifier.fillMaxWidth().heightIn(min = 22.dp).padding(horizontal = 4.dp),
        horizontalArrangement = Arrangement.Center,
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Box(Modifier.size(6.dp).clip(CircleShape).background(dot))
        Text(
            server.label.uppercase(),
            color = colors.textDim,
            fontSize = 10.sp,
            maxLines = 1,
            overflow = TextOverflow.Ellipsis,
            modifier = Modifier.padding(start = 4.dp),
        )
    }
}

@Composable
private fun GuildIcon(guild: Guild, selected: Boolean, onClick: () -> Unit) {
    val colors = Ember.colors
    val shape = RoundedCornerShape(13.dp)
    Box(Modifier.sizeIn(minWidth = TouchTarget, minHeight = TouchTarget), contentAlignment = Alignment.Center) {
        if (selected) {
            Box(
                Modifier
                    .align(Alignment.CenterStart)
                    .offset(x = (-8).dp)
                    .size(width = 3.dp, height = 22.dp)
                    .clip(RoundedCornerShape(topEnd = 3.dp, bottomEnd = 3.dp))
                    .background(colors.accent),
            )
        }
        Box(
            Modifier
                .size(44.dp)
                .clip(shape)
                .background(if (selected) colors.accentSoft else Color.Transparent)
                .border(1.dp, if (selected) colorMix(colors.accent, 0.35f, Color.Transparent, 0f) else Color.Transparent, shape)
                .clickable(role = Role.Tab, onClickLabel = guild.name, onClick = onClick)
                .semantics {
                    contentDescription = guild.name
                    this.selected = selected
                },
            contentAlignment = Alignment.Center,
        ) {
            Text(
                guild.icon ?: Fingerprint.initials(guild.name),
                color = if (selected) colors.accent else colors.text,
                fontSize = 12.sp,
                fontWeight = FontWeight.Medium,
            )
        }
    }
}

/** `server_rail.rs` `OtherServer`: its guilds as last seen, each a way to switch there. */
@Composable
private fun OtherServer(server: KnownServer, onSwitch: (KnownServer) -> Unit) {
    Column(horizontalAlignment = Alignment.CenterHorizontally, verticalArrangement = Arrangement.spacedBy(10.dp)) {
        ServerHeader(server, ConnectionStatus.Disconnected)
        if (server.guilds.isEmpty()) {
            OtherGuildTile(Fingerprint.initials(server.label), server.label, Fingerprint.signatureAccent(server.key)) { onSwitch(server) }
        } else {
            for (guild in server.guilds) {
                key(guild.id) {
                    OtherGuildTile(guild.icon ?: Fingerprint.initials(guild.name), guild.name, Fingerprint.signatureAccent(guild.id)) {
                        onSwitch(server)
                    }
                }
            }
        }
    }
}

@Composable
private fun OtherGuildTile(mark: String, name: String, tint: Color, onClick: () -> Unit) {
    val shape = RoundedCornerShape(16.dp)
    Box(
        Modifier
            .size(44.dp)
            .alpha(0.6f)
            .clip(shape)
            .background(colorMix(tint, 0.10f, Color.Transparent, 0f))
            .dashedBorder(Ember.colors.border, 16.dp)
            .clickable(role = Role.Button, onClickLabel = name, onClick = onClick)
            .semantics { contentDescription = name },
        contentAlignment = Alignment.Center,
    ) {
        Text(mark, color = tint, fontSize = 12.sp, fontWeight = FontWeight.Medium)
    }
}

@Composable
private fun DashedTile(label: String, mark: String, onClick: () -> Unit) {
    val colors = Ember.colors
    val shape = RoundedCornerShape(13.dp)
    Box(
        Modifier
            .size(44.dp)
            .clip(shape)
            .dashedBorder(colors.border, 13.dp)
            .clickable(role = Role.Button, onClickLabel = label, onClick = onClick)
            .semantics { contentDescription = label },
        contentAlignment = Alignment.Center,
    ) {
        Text(mark, color = colors.textMuted, fontSize = 18.sp)
    }
}
