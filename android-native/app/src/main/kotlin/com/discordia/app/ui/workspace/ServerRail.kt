package com.discordia.app.ui.workspace

import androidx.compose.animation.core.LinearEasing
import androidx.compose.animation.core.RepeatMode
import androidx.compose.animation.core.animateFloat
import androidx.compose.animation.core.infiniteRepeatable
import androidx.compose.animation.core.rememberInfiniteTransition
import androidx.compose.animation.core.tween
import androidx.compose.foundation.ExperimentalFoundationApi
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.combinedClickable
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.interaction.collectIsPressedAsState
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.sizeIn
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Icon
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.key
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.alpha
import androidx.compose.ui.draw.clip
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.selected
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.discordia.app.i18n.LocalI18n
import com.discordia.app.i18n.t
import com.discordia.app.media.MediaVariant
import com.discordia.app.media.PictureSource
import com.discordia.app.model.ConnectionStatus
import com.discordia.app.model.Fingerprint
import com.discordia.app.model.Guild
import com.discordia.app.model.KnownServer
import com.discordia.app.model.RailState
import com.discordia.app.model.ServerReach
import com.discordia.app.theme.Ember
import com.discordia.app.theme.colorMix
import com.discordia.app.ui.components.DxIcons
import com.discordia.app.ui.components.Picture
import com.discordia.app.ui.components.PictureState
import com.discordia.app.ui.components.PressPoint
import com.discordia.app.ui.components.TouchTarget
import com.discordia.app.ui.components.dashedBorder
import com.discordia.app.ui.components.trackPress

/** `guilds.rs` `GuildsSidebar` in the 64 dp column of the Channels page. */
@Composable
fun ServerRail(
    known: List<KnownServer>,
    current: KnownServer,
    status: ConnectionStatus,
    guilds: List<Guild>,
    selectedGuild: String?,
    dmMode: Boolean,
    rail: RailState,
    operator: Boolean,
    onDms: () -> Unit,
    onPickGuild: (String) -> Unit,
    onGuildMenu: (String, Offset) -> Unit,
    onSwitch: (KnownServer, String?) -> Unit,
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
        DmHomeButton(active = dmMode, count = rail.dmUnread, onClick = onDms)
        Separator()
        for (server in before) {
            key(server.key) {
                OtherServer(server, rail, onSwitch)
                Separator()
            }
        }
        ServerHeader(current.label, liveStatus(status))
        for (guild in guilds) {
            key(guild.id) {
                GuildIcon(
                    guild,
                    selected = !dmMode && guild.id == selectedGuild,
                    hasMenu = hasGuildMenu(guild, operator),
                    onClick = { onPickGuild(guild.id) },
                    onMenu = { at -> onGuildMenu(guild.id, at) },
                )
            }
        }
        DashedTile(t("Add a guild on this server"), "+", onClick = AddGuildSeam)
        for (server in after) {
            key(server.key) {
                Separator()
                OtherServer(server, rail, onSwitch)
            }
        }
        Separator()
        AddServerButton()
    }
}

// The add-guild and add-server dialogs come with the settings step (#566).
private val AddGuildSeam: () -> Unit = {}
private val AddServerSeam: () -> Unit = {}

/** `status_of`'s dot: its colour, whether it is a ring, whether it pulses, and what it says. */
private class Dot(val color: Color, val hollow: Boolean, val pulse: Boolean, val text: String)

@Composable
private fun liveStatus(status: ConnectionStatus): Dot {
    val colors = Ember.colors
    return when (status) {
        ConnectionStatus.Ready -> Dot(colors.up, false, false, t("Connected"))
        ConnectionStatus.Reconnecting -> Dot(colors.warn, false, true, t("Reconnecting"))
        ConnectionStatus.Connecting, ConnectionStatus.Disconnected -> Dot(colors.warn, false, true, t("Connecting"))
    }
}

@Composable
private fun reachStatus(server: KnownServer, rail: RailState): Dot {
    val colors = Ember.colors
    val i18n = LocalI18n.current
    return when (rail.reach[server.key]) {
        ServerReach.Checking -> Dot(colors.textDim, false, true, t("Checking…"))
        ServerReach.Up -> Dot(colors.up, false, false, t("Up — click a guild to switch"))
        ServerReach.Down -> Dot(colors.danger, false, false, i18n.message("Not answering: " + rail.downReason[server.key].orEmpty()))
        ServerReach.Local -> Dot(colors.textDim, true, false, t("Yours — opening it starts it on this machine"))
        null -> Dot(colors.textDim, false, false, t("Not checked yet"))
    }
}

/** `DmHomeButton` as `mobile.css` draws it: the chat glyph over "DM", the indicator on the left. */
@Composable
private fun DmHomeButton(active: Boolean, count: Int, onClick: () -> Unit) {
    val colors = Ember.colors
    val shape = RoundedCornerShape(13.dp)
    val label = t("Direct messages")
    val interaction = remember { MutableInteractionSource() }
    val pressed by interaction.collectIsPressedAsState()
    val tint = if (active) colors.accent else colors.textMuted
    Box(Modifier.size(width = 44.dp, height = 52.dp)) {
        if (active) Indicator(Modifier.align(Alignment.TopStart).offset(x = (-10).dp, y = 16.dp).size(3.dp, 18.dp))
        Column(
            Modifier
                .matchParentSize()
                .pressScale(pressed)
                .clip(shape)
                .background(if (active) colors.accentSoft else Color.Transparent)
                .border(1.dp, if (active) colorMix(colors.accent, 0.35f, Color.Transparent, 0f) else Color.Transparent, shape)
                .clickable(interactionSource = interaction, indication = null, role = Role.Tab, onClick = onClick)
                .semantics {
                    contentDescription = label
                    selected = active
                },
            horizontalAlignment = Alignment.CenterHorizontally,
            verticalArrangement = Arrangement.spacedBy(5.dp, Alignment.CenterVertically),
        ) {
            Icon(DxIcons.Chat, contentDescription = null, tint = tint, modifier = Modifier.size(20.dp))
            Text(t("DM"), color = tint, fontSize = 10.sp, fontWeight = FontWeight.SemiBold, lineHeight = 12.sp)
        }
        countBadge(count).let { badge ->
            if (badge is Badge.Count) MentionBadge(badge.text, Modifier.align(Alignment.TopEnd).offset(x = 4.dp, y = (-4).dp))
        }
    }
}

@Composable
private fun Indicator(modifier: Modifier) {
    Box(modifier.clip(RoundedCornerShape(topEnd = 3.dp, bottomEnd = 3.dp)).background(Ember.colors.accent))
}

/** `MentionBadge`: red, not the accent, so it reads as "someone wants you" on every theme. */
@Composable
fun MentionBadge(text: String, modifier: Modifier = Modifier) {
    val colors = Ember.colors
    Box(
        modifier
            .heightIn(min = 16.dp)
            .widthIn(min = 16.dp)
            .clip(CircleShape)
            .background(colors.panelSolid)
            .padding(2.dp)
            .clip(CircleShape)
            .background(colors.danger)
            .padding(horizontal = 3.dp)
            .clearAndSetSemantics { contentDescription = text },
        contentAlignment = Alignment.Center,
    ) {
        Text(text, color = Color.White, fontSize = 9.sp, lineHeight = 12.sp, fontWeight = FontWeight.Bold)
    }
}

@Composable
fun UnreadDot(size: Int, ringed: Boolean, modifier: Modifier = Modifier) {
    val colors = Ember.colors
    val label = t("Unread messages")
    Box(
        modifier
            .size(size.dp + if (ringed) 4.dp else 0.dp)
            .clip(CircleShape)
            .background(if (ringed) colors.panelSolid else Color.Transparent)
            .padding(if (ringed) 2.dp else 0.dp)
            .clip(CircleShape)
            .background(colors.accent)
            .semantics { contentDescription = label },
    )
}

private fun Modifier.pressScale(pressed: Boolean): Modifier = graphicsLayer {
    val scale = if (pressed) 0.94f else 1f
    scaleX = scale
    scaleY = scale
}

@Composable
private fun Separator() {
    Box(Modifier.width(24.dp).height(1.dp).background(Ember.colors.border))
}

@Composable
private fun ServerHeader(label: String, dot: Dot) {
    val colors = Ember.colors
    val description = "$label · ${dot.text}"
    Row(
        Modifier
            .fillMaxWidth()
            .heightIn(min = 22.dp)
            .padding(horizontal = 4.dp)
            .semantics(mergeDescendants = true) { contentDescription = description },
        horizontalArrangement = Arrangement.Center,
        verticalAlignment = Alignment.CenterVertically,
    ) {
        StatusDot(dot)
        Text(
            label.uppercase(),
            color = colors.textDim,
            fontSize = 10.sp,
            maxLines = 1,
            overflow = TextOverflow.Ellipsis,
            modifier = Modifier.padding(start = 4.dp),
        )
    }
}

@Composable
private fun StatusDot(dot: Dot) {
    val pulse = pending(dot.pulse)
    val shape = CircleShape
    Box(
        Modifier
            .size(6.dp)
            .alpha(pulse)
            .clip(shape)
            .then(if (dot.hollow) Modifier.border(1.5.dp, dot.color, shape) else Modifier.background(dot.color)),
    )
}

/** `dxf-pending`: a slow fade while something is being asked. */
@Composable
private fun pending(on: Boolean): Float {
    if (!on) return 1f
    val transition = rememberInfiniteTransition(label = "pending")
    val alpha by transition.animateFloat(
        initialValue = 1f,
        targetValue = 0.35f,
        animationSpec = infiniteRepeatable(tween(900, easing = LinearEasing), RepeatMode.Reverse),
        label = "pending",
    )
    return alpha
}

@OptIn(ExperimentalFoundationApi::class)
@Composable
private fun GuildIcon(guild: Guild, selected: Boolean, hasMenu: Boolean, onClick: () -> Unit, onMenu: (Offset) -> Unit) {
    val colors = Ember.colors
    val shape = RoundedCornerShape(13.dp)
    val interaction = remember { MutableInteractionSource() }
    val pressed by interaction.collectIsPressedAsState()
    val press = remember { PressPoint() }
    val options = t("Guild settings")
    val hold: () -> Unit = { press.inRoot()?.let(onMenu) }
    Box(Modifier.sizeIn(minWidth = TouchTarget, minHeight = TouchTarget), contentAlignment = Alignment.Center) {
        if (selected) Indicator(Modifier.align(Alignment.CenterStart).offset(x = (-8).dp).size(3.dp, 22.dp))
        Box(
            Modifier
                .size(44.dp)
                .pressScale(pressed)
                .clip(shape)
                .background(if (selected) colors.accentSoft else Color.Transparent)
                .border(1.dp, if (selected) colorMix(colors.accent, 0.35f, Color.Transparent, 0f) else Color.Transparent, shape)
                .trackPress(press)
                .combinedClickable(
                    interactionSource = interaction,
                    indication = null,
                    role = Role.Tab,
                    onClickLabel = guild.name,
                    onLongClickLabel = if (hasMenu) options else null,
                    onLongClick = if (hasMenu) hold else null,
                    onClick = onClick,
                )
                .semantics {
                    contentDescription = guild.name
                    this.selected = selected
                },
            contentAlignment = Alignment.Center,
        ) {
            TileMark(guild.icon ?: Fingerprint.initials(guild.name), guild.iconImage, MediaVariant.Preview) {
                Text(it, color = if (selected) colors.accent else colors.text, fontSize = 12.sp, fontWeight = FontWeight.Medium)
            }
        }
        when (val badge = guildBadge(guild.unread, guild.mentions)) {
            is Badge.Count -> MentionBadge(badge.text, Modifier.align(Alignment.TopEnd).offset(x = 2.dp, y = (-2).dp))
            Badge.Dot -> UnreadDot(8, ringed = true, modifier = Modifier.align(Alignment.TopEnd).offset(x = 2.dp, y = (-2).dp))
            Badge.None -> Unit
        }
        if (guild.can.owner) OwnerGear(options, Modifier.align(Alignment.BottomEnd), onMenu)
    }
}

/** The cog an owner's tile wears; it opens the same menu a long press does. */
@Composable
private fun OwnerGear(label: String, modifier: Modifier, onMenu: (Offset) -> Unit) {
    val colors = Ember.colors
    val press = remember { PressPoint() }
    Box(
        modifier
            .size(22.dp)
            .trackPress(press)
            .clickable(role = Role.Button, onClickLabel = label) { press.inRoot()?.let(onMenu) },
        contentAlignment = Alignment.BottomEnd,
    ) {
        Box(
            Modifier.size(14.dp).clip(CircleShape).background(colors.panelSolid.copy(alpha = 0.8f)),
            contentAlignment = Alignment.Center,
        ) {
            Icon(DxIcons.Gear, contentDescription = label, tint = colors.textMuted, modifier = Modifier.size(10.dp))
        }
    }
}

/** `server_rail.rs` `OtherServer`: its guilds as last seen, each a way to switch there. */
@Composable
private fun OtherServer(server: KnownServer, rail: RailState, onSwitch: (KnownServer, String?) -> Unit) {
    val pending = rail.switchingTo == server.key
    Column(horizontalAlignment = Alignment.CenterHorizontally, verticalArrangement = Arrangement.spacedBy(10.dp)) {
        ServerHeader(server.label, reachStatus(server, rail))
        if (server.guilds.isEmpty()) {
            OtherGuildTile(serverInitials(server.label), null, server.label, Fingerprint.signatureAccent(server.key), pending) {
                onSwitch(server, null)
            }
        } else {
            for (guild in server.guilds) {
                key(guild.id) {
                    OtherGuildTile(guild.icon ?: serverInitials(guild.name), guild.iconImage, guild.name, Fingerprint.signatureAccent(guild.id), pending) {
                        onSwitch(server, guild.id)
                    }
                }
            }
        }
    }
}

@Composable
private fun OtherGuildTile(mark: String, image: String?, name: String, tint: Color, pending: Boolean, onClick: () -> Unit) {
    val shape = RoundedCornerShape(16.dp)
    val pulse = pending(pending)
    val description = if (pending) t("Checking it is up…") else name
    Box(
        Modifier
            .size(44.dp)
            .alpha(0.6f * pulse)
            .clip(shape)
            .background(colorMix(tint, 0.10f, Color.Transparent, 0f))
            .dashedBorder(Ember.colors.border, 16.dp)
            .clickable(role = Role.Button, onClickLabel = name, onClick = onClick)
            .semantics { contentDescription = description },
        contentAlignment = Alignment.Center,
    ) {
        // A server this client is not on is never asked through the current one: its icon is the cached copy or none.
        TileMark(mark, image, MediaVariant.Cached) {
            Text(it, color = tint, fontSize = 12.sp, fontWeight = FontWeight.Medium)
        }
    }
}

/** A tile's picture over its whole face, still (`data-gif-hover` never plays without a hover); the text mark until it draws. */
@Composable
private fun TileMark(mark: String, image: String?, variant: MediaVariant, text: @Composable (String) -> Unit) {
    val source = remember(image) { PictureSource.of(image) }
    var shown by remember(source) { mutableStateOf(false) }
    if (!shown) text(mark)
    Picture(source, null, Modifier.fillMaxSize(), variant = variant, contentScale = ContentScale.Crop, still = true) {
        shown = it is PictureState.Ready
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

@Composable
private fun AddServerButton() {
    val colors = Ember.colors
    val shape = RoundedCornerShape(8.dp)
    val label = t("Add a server")
    Box(
        Modifier
            .sizeIn(minWidth = TouchTarget, minHeight = TouchTarget)
            .clip(shape)
            .clickable(role = Role.Button, onClickLabel = label, onClick = AddServerSeam)
            .semantics { contentDescription = label },
        contentAlignment = Alignment.Center,
    ) {
        Text(t("+ server"), color = colors.textDim, fontSize = 10.sp)
    }
}
