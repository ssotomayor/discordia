package com.discordia.app.ui.workspace

import androidx.compose.foundation.ExperimentalFoundationApi
import com.discordia.app.ui.components.Picture
import com.discordia.app.media.PictureSource
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.graphics.Brush
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.combinedClickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.RowScope
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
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
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.platform.LocalConfiguration
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.selected
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.em
import androidx.compose.ui.unit.sp
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import androidx.lifecycle.viewmodel.compose.viewModel
import com.discordia.app.i18n.t
import com.discordia.app.model.Channel
import com.discordia.app.model.ChannelKind
import com.discordia.app.model.ConnectionStatus
import com.discordia.app.model.DividerStyle
import com.discordia.app.model.Guild
import com.discordia.app.model.Selection
import com.discordia.app.theme.DisplayFamily
import com.discordia.app.theme.DisplayTracking
import com.discordia.app.theme.Ember
import com.discordia.app.ui.AppViewModel
import com.discordia.app.ui.call.CallPanel
import com.discordia.app.ui.call.CallViewModel
import com.discordia.app.ui.components.DxIcons
import com.discordia.app.ui.components.IconAction
import com.discordia.app.ui.components.PressPoint
import com.discordia.app.ui.components.SectionLabel
import com.discordia.app.ui.components.TouchTarget
import com.discordia.app.ui.components.trackPress
import com.discordia.app.ui.voice.VoiceViewModel

/** `channels.rs` `ChannelsColumn`: the guild's name and menu, its channels, then my own strip. */
@Composable
fun ChannelsColumn(
    vm: WorkspaceViewModel,
    guild: Guild?,
    selection: Selection,
    status: ConnectionStatus,
    operator: Boolean,
    onOpenChat: () -> Unit,
    modifier: Modifier = Modifier,
) {
    val colors = Ember.colors
    val core = vm.core
    val channels by core.channels.collectAsStateWithLifecycle()
    val members by core.members.collectAsStateWithLifecycle()
    val myVoice by core.myVoice.collectAsStateWithLifecycle()
    val canManage = guild?.can?.manageChannels == true

    Column(modifier.fillMaxSize().background(colors.panelSolid)) {
        guild?.banner?.let { GuildBanner(it) }
        Heading(
            guild = guild,
            hasMenu = guild != null && hasGuildMenu(guild, operator),
            onMenu = { guild?.let { vm.show(Overlay.GuildMenu(it.id, Overlay.GuildMenu.Mode.Menu)) } },
            onInvite = { guild?.let { vm.show(Overlay.Invite(it.id)) } },
        )
        val guildId = guild?.id
        Box(Modifier.weight(1f).fillMaxWidth()) {
            val ordered = remember(channels, guildId) { orderedChannels(channels, guildId) }
            val selfIsMember = members.any { it.isSelf && !it.bot }
            GuildChannels(
                vm = vm,
                ordered = ordered,
                selectedChannel = selection.channelId.takeIf { !selection.dmMode },
                canManage = canManage,
                myVoiceChannel = myVoice.channelId,
                selfIsMember = selfIsMember,
                connecting = status != ConnectionStatus.Ready,
                onOpenChat = onOpenChat,
            )
        }
        val dmCall by core.dmCall.collectAsStateWithLifecycle()
        if (dmCall != null) {
            val calls: CallViewModel = viewModel(factory = AppViewModel.Factory)
            val reach = (LocalConfiguration.current.screenHeightDp * 0.45f).dp
            Box(Modifier.fillMaxWidth().heightIn(max = reach).verticalScroll(rememberScrollState())) {
                CallPanel(calls, embedded = true)
            }
        }
        UserPanel(vm, myVoice)
    }
}

/** `channels.rs`' banner: 112 dp, cropped to fill, fading into the panel below. */
@Composable
private fun GuildBanner(banner: String) {
    val colors = Ember.colors
    val source = remember(banner) { PictureSource.of(banner) }
    Box(Modifier.fillMaxWidth().height(112.dp).background(colors.bg2)) {
        Picture(source, t("guild banner"), Modifier.matchParentSize(), contentScale = ContentScale.Crop)
        Box(Modifier.matchParentSize().background(Brush.verticalGradient(0.4f to Color.Transparent, 1f to colors.panelSolid)))
    }
}

/** The guild's name opens its sheet; the live event sits beside it, and Invite keeps a button of its own. */
@Composable
private fun Heading(guild: Guild?, hasMenu: Boolean, onMenu: () -> Unit, onInvite: () -> Unit) {
    val colors = Ember.colors
    Row(
        Modifier.fillMaxWidth().heightIn(min = 60.dp).padding(start = 6.dp, end = 4.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Row(
            Modifier
                .weight(1f)
                .heightIn(min = TouchTarget)
                .clip(RoundedCornerShape(12.dp))
                .then(if (hasMenu) Modifier.clickable(role = Role.Button, onClickLabel = t("Guild menu"), onClick = onMenu) else Modifier)
                .padding(horizontal = 8.dp),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(2.dp),
        ) {
            Text(
                guild?.name ?: t("No guild"),
                color = colors.text,
                fontFamily = DisplayFamily,
                letterSpacing = DisplayTracking,
                fontWeight = FontWeight.Bold,
                fontSize = 16.sp,
                lineHeight = 19.sp,
                maxLines = 2,
                overflow = TextOverflow.Ellipsis,
                modifier = Modifier.weight(1f, fill = false).semantics { heading() },
            )
            if (hasMenu) Icon(DxIcons.ChevronDown, contentDescription = null, tint = colors.textMuted, modifier = Modifier.size(20.dp))
        }
        guild?.liveEvent?.let { LiveEventBadge(it) }
        if (guild?.can?.invite == true) IconAction(DxIcons.UserPlus, t("Invite people"), onInvite, iconSize = 21.dp)
    }
    Box(Modifier.fillMaxWidth().height(1.dp).background(colors.edge))
}

/** `events::LiveEventBadge`; its dot does not pulse yet. */
@Composable
private fun LiveEventBadge(name: String) {
    val colors = Ember.colors
    val description = t("Happening now: {0}", name)
    Row(
        Modifier
            .widthIn(max = 120.dp)
            .heightIn(min = 22.dp)
            .clip(CircleShape)
            .background(colors.accentSoft)
            .padding(horizontal = 8.dp)
            .semantics(mergeDescendants = true) { contentDescription = description },
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(4.dp),
    ) {
        Box(Modifier.size(6.dp).clip(CircleShape).background(colors.accent))
        Text(name, color = colors.accentStrong, fontSize = 11.sp, fontWeight = FontWeight.Medium, maxLines = 1, overflow = TextOverflow.Ellipsis)
    }
}

@Composable
fun DividerStylePicker(style: DividerStyle, onPick: (DividerStyle) -> Unit) {
    Row(horizontalArrangement = Arrangement.spacedBy(4.dp)) {
        ToggleChip(t("Title ——"), style == DividerStyle.Title) { onPick(DividerStyle.Title) }
        ToggleChip(t("—— Line ——"), style == DividerStyle.Centered) { onPick(DividerStyle.Centered) }
    }
}

/** `ToggleChip`: uppercase, wide, accent outline when on. */
@Composable
private fun RowScope.ToggleChip(label: String, on: Boolean, onClick: () -> Unit) {
    val colors = Ember.colors
    Box(Modifier.weight(1f).semantics { selected = on }) {
        ChipButton(label, if (on) colors.accent else colors.textDim, if (on) colors.accent else colors.border, Modifier.fillMaxWidth(), onClick)
    }
}

@Composable
private fun ChipButton(label: String, color: Color, border: Color, modifier: Modifier = Modifier, onClick: () -> Unit) {
    val shape = RoundedCornerShape(4.dp)
    Box(
        modifier
            .heightIn(min = TouchTarget)
            .clickable(role = Role.Button, onClick = onClick),
        contentAlignment = Alignment.Center,
    ) {
        Text(
            label.uppercase(),
            color = color,
            fontSize = 10.sp,
            letterSpacing = 0.08.em,
            maxLines = 1,
            overflow = TextOverflow.Ellipsis,
            modifier = Modifier.fillMaxWidth().border(1.dp, border, shape).padding(horizontal = 4.dp, vertical = 4.dp),
        )
    }
}

@Composable
private fun GuildChannels(
    vm: WorkspaceViewModel,
    ordered: List<Channel>,
    selectedChannel: String?,
    canManage: Boolean,
    myVoiceChannel: String?,
    selfIsMember: Boolean,
    connecting: Boolean,
    onOpenChat: () -> Unit,
) {
    val core = vm.core
    val calls: VoiceViewModel = viewModel(factory = AppViewModel.Factory)
    val occupants by core.voiceOccupants.collectAsStateWithLifecycle()
    val menu: (Channel, Offset) -> Unit = { channel, at ->
        vm.show(Overlay.ChannelMenu(channel.id, at, Overlay.ChannelMenu.Mode.Menu))
    }
    val occupantActions = remember(vm, core) {
        OccupantActions(
            onProfile = core::openProfile,
            onMenu = { pubkey, at -> vm.show(Overlay.VoiceMenu(pubkey, at)) },
            onSignal = { pubkey, at -> vm.show(Overlay.VoiceDiagnostics(pubkey, at)) },
            onWatchScreen = core::toggleWatchScreen,
            onWatchCamera = core::toggleWatchCamera,
        )
    }
    Column(
        Modifier
            .fillMaxSize()
            .verticalScroll(rememberScrollState())
            .padding(horizontal = 8.dp, vertical = 12.dp),
    ) {
        if (ordered.isEmpty()) {
            Hint(if (connecting) t("Connecting…") else t("No channels yet."))
        }
        for (channel in ordered) {
            key(channel.id) {
                val invite = canInviteToVoice(channel, myVoiceChannel, selfIsMember)
                val holdable = opensChannelMenu(channel.kind, canManage, invite)
                when {
                    channel.kind.isDivider -> DividerRow(channel, if (holdable) menu else null)
                    channel.kind == ChannelKind.Voice -> VoiceChannelRow(
                        channel = channel,
                        connected = myVoiceChannel == channel.id,
                        canInvite = invite,
                        occupants = occupants.filter { it.channelId == channel.id },
                        inThisCall = myVoiceChannel == channel.id,
                        onJoin = { calls.join(channel.id) },
                        onMenu = if (holdable) menu else null,
                        onInvite = { vm.show(Overlay.VoiceInvite(it)) },
                        occupantActions = occupantActions,
                    )
                    else -> TextChannelRow(channel, channel.id == selectedChannel, onMenu = menu) {
                        core.selectChannel(channel.id)
                        onOpenChat()
                    }
                }
            }
        }
    }
}

@Composable
private fun Hint(text: String) {
    Text(text, color = Ember.colors.textDim, fontSize = 12.sp, modifier = Modifier.padding(8.dp))
}

@OptIn(ExperimentalFoundationApi::class)
@Composable
private fun DividerRow(channel: Channel, onMenu: ((Channel, Offset) -> Unit)?) {
    val colors = Ember.colors
    val press = remember { PressPoint() }
    val hold: () -> Unit = { press.inRoot()?.let { onMenu?.invoke(channel, it) } }
    val label = t("Edit divider")
    val base = Modifier.fillMaxWidth().heightIn(min = if (onMenu == null) 32.dp else TouchTarget)
    val held = if (onMenu == null) {
        base
    } else {
        base.trackPress(press).combinedClickable(onLongClickLabel = label, onLongClick = hold, onClick = {})
    }
    // Always from the left: a "line" divider keeps its rule after the text, so the two styles still differ.
    Row(
        held.padding(start = 8.dp, end = 8.dp, top = 12.dp, bottom = 4.dp),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(8.dp),
    ) {
        SectionLabel(channel.name, Modifier.weight(1f, fill = false))
        if (channel.divider == DividerStyle.Centered) Box(Modifier.weight(1f).height(1.dp).background(colors.border))
        if (channel.access != null) Lock(channel.isHidden)
    }
}

@Composable
fun Lock(hidden: Boolean = true) {
    Icon(
        DxIcons.Lock,
        contentDescription = if (hidden) {
            t("Hidden from everyone but the roles and people allowed")
        } else {
            t("Everyone sees who is inside; only the roles, people or rank it names can join")
        },
        tint = Ember.colors.textDim,
        modifier = Modifier.size(14.dp),
    )
}

/** A text channel, the soft accent behind the one being read. */
@OptIn(ExperimentalFoundationApi::class)
@Composable
private fun TextChannelRow(channel: Channel, active: Boolean, onMenu: (Channel, Offset) -> Unit, onClick: () -> Unit) {
    val colors = Ember.colors
    val press = remember { PressPoint() }
    val hold: () -> Unit = { press.inRoot()?.let { onMenu(channel, it) } }
    val shape = RoundedCornerShape(12.dp)
    val strong = active || channel.unread
    Row(
        Modifier
            .fillMaxWidth()
            .heightIn(min = TouchTarget)
            .clip(shape)
            .background(if (active) colors.accentSoft else Color.Transparent)
            .trackPress(press)
            .combinedClickable(
                role = Role.Button,
                onLongClickLabel = t("More"),
                onLongClick = hold,
                onClick = onClick,
            )
            .semantics { selected = active }
            .padding(horizontal = 10.dp),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(10.dp),
    ) {
        Icon(DxIcons.Hash, contentDescription = null, tint = if (active) colors.accentStrong else colors.textDim, modifier = Modifier.size(18.dp))
        val badge = channelBadge(channel.unread, channel.mentions)
        Row(Modifier.weight(1f), verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            Text(
                channel.name,
                color = if (strong) colors.text else colors.textMuted,
                fontSize = 14.5.sp,
                fontWeight = FontWeight.Medium,
                maxLines = 1,
                overflow = TextOverflow.Ellipsis,
                modifier = Modifier.weight(1f, fill = false),
            )
            if (badge == Badge.Dot) UnreadDot(6, ringed = false)
        }
        if (badge is Badge.Count) CountPill(badge.text, colors.danger, colors.onDanger)
        if (channel.muted) Marker(DxIcons.BellOff, t("Muted"))
        if (channel.readOnly) Marker(DxIcons.Lock, t("Read-only"))
    }
}

@Composable
fun CountPill(text: String, background: Color, color: Color) {
    Box(
        Modifier
            .heightIn(min = 20.dp)
            .widthIn(min = 20.dp)
            .clip(CircleShape)
            .background(background)
            .padding(horizontal = 6.dp)
            .semantics { contentDescription = text },
        contentAlignment = Alignment.Center,
    ) {
        Text(text, color = color, fontSize = 11.5.sp, lineHeight = 14.sp, fontWeight = FontWeight.Bold)
    }
}

@Composable
private fun Marker(icon: ImageVector, description: String) {
    Icon(icon, contentDescription = description, tint = Ember.colors.textDim, modifier = Modifier.size(15.dp))
}
