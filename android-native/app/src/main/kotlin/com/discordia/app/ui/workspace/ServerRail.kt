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
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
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
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.selected
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.Dp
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
import com.discordia.app.theme.MonoFamily
import com.discordia.app.theme.colorMix
import com.discordia.app.ui.components.DxIcons
import com.discordia.app.ui.components.Picture
import com.discordia.app.ui.components.PictureState
import com.discordia.app.ui.components.TouchTarget
import com.discordia.app.ui.components.dashedBorder

/**
 * `guilds.rs` `GuildsSidebar` beside the channel list: the server's chip, its guilds, a tile for
 * a new one, the other servers this account knows, and Add server pinned at the foot.
 */
@Composable
fun ServerRail(
    known: List<KnownServer>,
    current: KnownServer,
    status: ConnectionStatus,
    guilds: List<Guild>,
    selectedGuild: String?,
    rail: RailState,
    operator: Boolean,
    onServerMenu: () -> Unit,
    onPickGuild: (String) -> Unit,
    onGuildMenu: (String) -> Unit,
    onSwitch: (KnownServer, String?) -> Unit,
    onAddGuild: () -> Unit,
    onAddServer: () -> Unit,
    modifier: Modifier = Modifier,
) {
    val others = known.filter { it.key != current.key }
    Column(modifier.fillMaxHeight().padding(vertical = 8.dp), horizontalAlignment = Alignment.CenterHorizontally) {
        Column(
            Modifier.weight(1f).fillMaxWidth().verticalScroll(rememberScrollState()),
            horizontalAlignment = Alignment.CenterHorizontally,
            verticalArrangement = Arrangement.spacedBy(10.dp),
        ) {
            ServerChip(current.label, liveStatus(status), onServerMenu)
            Separator()
            for (guild in guilds) {
                key(guild.id) {
                    GuildIcon(
                        guild,
                        selected = guild.id == selectedGuild,
                        hasMenu = hasGuildMenu(guild, operator),
                        onClick = { onPickGuild(guild.id) },
                        onMenu = { onGuildMenu(guild.id) },
                    )
                }
            }
            LabelledTile(t("New guild"), t("Add a guild on this server"), DxIcons.Plus, dashed = true, onClick = onAddGuild)
            for (server in others) {
                key(server.key) {
                    Separator()
                    OtherServer(server, rail, onSwitch)
                }
            }
        }
        LabelledTile(t("Add server"), t("Add a server"), DxIcons.Server, dashed = false, onClick = onAddServer, modifier = Modifier.padding(top = 8.dp))
    }
}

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

@Composable
private fun Indicator(modifier: Modifier) {
    Box(modifier.clip(RoundedCornerShape(topEnd = 3.dp, bottomEnd = 3.dp)).background(Ember.colors.text))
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
        Text(text, color = colors.onDanger, fontSize = 9.sp, lineHeight = 12.sp, fontWeight = FontWeight.Bold)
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

/** The server this session is on: its state, a short name, and the menu that leaves or inspects it. */
@Composable
private fun ServerChip(label: String, dot: Dot, onClick: () -> Unit) {
    val colors = Ember.colors
    val shape = RoundedCornerShape(14.dp)
    val description = "$label · ${dot.text}"
    Column(
        Modifier
            .width(56.dp)
            .heightIn(min = 60.dp)
            .clip(shape)
            .border(1.dp, colors.edgeStrong, shape)
            .clickable(role = Role.Button, onClickLabel = t("Server menu"), onClick = onClick)
            .semantics(mergeDescendants = true) { contentDescription = description }
            .padding(vertical = 6.dp),
        horizontalAlignment = Alignment.CenterHorizontally,
        verticalArrangement = Arrangement.spacedBy(3.dp, Alignment.CenterVertically),
    ) {
        StatusDot(dot, 8.dp)
        Text(
            serverInitials(label).ifEmpty { "·" },
            color = colors.textMuted,
            fontFamily = MonoFamily,
            fontSize = 10.sp,
            lineHeight = 12.sp,
            fontWeight = FontWeight.SemiBold,
            maxLines = 1,
        )
        Icon(DxIcons.ChevronDown, contentDescription = null, tint = colors.textDim, modifier = Modifier.size(14.dp))
    }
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
private fun StatusDot(dot: Dot, size: Dp = 6.dp) {
    val pulse = pending(dot.pulse)
    val shape = CircleShape
    Box(
        Modifier
            .size(size)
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
private fun GuildIcon(guild: Guild, selected: Boolean, hasMenu: Boolean, onClick: () -> Unit, onMenu: () -> Unit) {
    val colors = Ember.colors
    val shape = RoundedCornerShape(16.dp)
    val interaction = remember { MutableInteractionSource() }
    val pressed by interaction.collectIsPressedAsState()
    Box(Modifier.fillMaxWidth().heightIn(min = TouchTarget), contentAlignment = Alignment.Center) {
        if (selected) Indicator(Modifier.align(Alignment.CenterStart).size(4.dp, 24.dp))
        Box(
            Modifier
                .size(48.dp)
                .pressScale(pressed)
                .clip(shape)
                .background(if (selected) colors.accentSoft else colors.panel)
                .border(1.dp, if (selected) colorMix(colors.accent, 0.4f, Color.Transparent, 0f) else colors.border, shape)
                .combinedClickable(
                    interactionSource = interaction,
                    indication = null,
                    role = Role.Tab,
                    onClickLabel = guild.name,
                    onLongClickLabel = if (hasMenu) t("Guild menu") else null,
                    onLongClick = if (hasMenu) onMenu else null,
                    onClick = onClick,
                )
                .semantics {
                    contentDescription = guild.name
                    this.selected = selected
                },
            contentAlignment = Alignment.Center,
        ) {
            TileMark(guild.icon ?: Fingerprint.initials(guild.name), guild.iconImage, MediaVariant.Preview) {
                Text(it, color = if (selected) colors.accentStrong else colors.text, fontFamily = MonoFamily, fontSize = 11.sp, fontWeight = FontWeight.SemiBold)
            }
        }
        when (val badge = guildBadge(guild.unread, guild.mentions)) {
            is Badge.Count -> MentionBadge(badge.text, Modifier.align(Alignment.TopEnd).padding(end = 8.dp))
            Badge.Dot -> UnreadDot(8, ringed = true, modifier = Modifier.align(Alignment.TopEnd).padding(end = 8.dp))
            Badge.None -> Unit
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
            .size(48.dp)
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

/** A tile that says what it is for under it; [label] may wrap, [description] is what TalkBack reads. */
@Composable
private fun LabelledTile(label: String, description: String, icon: ImageVector, dashed: Boolean, onClick: () -> Unit, modifier: Modifier = Modifier) {
    val colors = Ember.colors
    val shape = RoundedCornerShape(16.dp)
    Column(
        modifier
            .fillMaxWidth()
            .clickable(role = Role.Button, onClickLabel = description, onClick = onClick)
            .semantics(mergeDescendants = true) { contentDescription = description },
        horizontalAlignment = Alignment.CenterHorizontally,
        verticalArrangement = Arrangement.spacedBy(3.dp),
    ) {
        Box(
            Modifier
                .size(48.dp)
                .clip(shape)
                .then(if (dashed) Modifier.dashedBorder(colors.borderStrong, 16.dp) else Modifier.background(colors.panel).border(1.dp, colors.border, shape)),
            contentAlignment = Alignment.Center,
        ) {
            Icon(icon, contentDescription = null, tint = colors.textMuted, modifier = Modifier.size(22.dp))
        }
        Text(
            label,
            color = colors.textDim,
            fontSize = 10.sp,
            lineHeight = 12.sp,
            fontWeight = FontWeight.Medium,
            textAlign = TextAlign.Center,
            maxLines = 2,
            overflow = TextOverflow.Ellipsis,
            modifier = Modifier.padding(horizontal = 2.dp).clearAndSetSemantics { },
        )
    }
}
