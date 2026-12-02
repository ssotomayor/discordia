package com.discordia.app.ui.workspace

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
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.sizeIn
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.KeyboardActions
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Icon
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.key
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.alpha
import androidx.compose.ui.draw.clip
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.platform.LocalConfiguration
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.selected
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.SpanStyle
import androidx.compose.ui.text.buildAnnotatedString
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.text.withStyle
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.em
import androidx.compose.ui.unit.sp
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import androidx.lifecycle.viewmodel.compose.viewModel
import com.discordia.app.i18n.LocalI18n
import com.discordia.app.i18n.t
import com.discordia.app.model.Channel
import com.discordia.app.model.ChannelKind
import com.discordia.app.model.ConnectionStatus
import com.discordia.app.model.DividerStyle
import com.discordia.app.model.DmRow
import com.discordia.app.model.Guild
import com.discordia.app.model.Selection
import com.discordia.app.theme.DisplayFamily
import com.discordia.app.theme.DisplayTracking
import com.discordia.app.theme.Ember
import com.discordia.app.theme.MonoFamily
import com.discordia.app.ui.AppViewModel
import com.discordia.app.ui.call.CallPanel
import com.discordia.app.ui.call.CallViewModel
import com.discordia.app.ui.chat.discriminator
import com.discordia.app.ui.components.Avatar
import com.discordia.app.ui.components.DxIcons
import com.discordia.app.ui.components.DxTextField
import com.discordia.app.ui.components.PressPoint
import com.discordia.app.ui.components.TouchTarget
import com.discordia.app.ui.components.dashedBorder
import com.discordia.app.ui.components.trackPress
import com.discordia.app.ui.social.RequestList
import com.discordia.app.ui.voice.VoiceViewModel

/** `channels.rs` `ChannelsColumn`: a guild's channels, or the DM list in DM mode, over the account panel. */
@Composable
fun ChannelsColumn(
    vm: WorkspaceViewModel,
    guild: Guild?,
    selection: Selection,
    status: ConnectionStatus,
    onOpenChat: () -> Unit,
    modifier: Modifier = Modifier,
) {
    val colors = Ember.colors
    val core = vm.core
    val channels by core.channels.collectAsStateWithLifecycle()
    val members by core.members.collectAsStateWithLifecycle()
    val myVoice by core.myVoice.collectAsStateWithLifecycle()
    val dmMode = selection.dmMode
    val canManage = !dmMode && guild?.can?.manageChannels == true
    var creating by rememberSaveable { mutableStateOf(false) }

    Column(modifier.fillMaxSize().background(colors.panelSolid)) {
        Heading(
            guild = guild,
            dmMode = dmMode,
            canManage = canManage,
            onInvite = InviteSeam,
            onCreate = { creating = !creating },
        )
        val guildId = guild?.id
        if (creating && canManage && guildId != null) {
            key(guildId) {
                CreateChannelForm { name, kind, style ->
                    if (name.isNotEmpty()) core.createChannel(guildId, name, kind, style)
                    creating = false
                }
            }
        }
        Box(Modifier.weight(1f).fillMaxWidth()) {
            if (dmMode) {
                DmList(vm, selection.channelId, onOpenChat)
            } else {
                val ordered = remember(channels, guildId) { orderedChannels(channels, guildId) }
                val selfIsMember = members.any { it.isSelf && !it.bot }
                GuildChannels(
                    vm = vm,
                    ordered = ordered,
                    selectedChannel = selection.channelId,
                    canManage = canManage,
                    myVoiceChannel = myVoice.channelId,
                    selfIsMember = selfIsMember,
                    connecting = status != ConnectionStatus.Ready,
                    onOpenChat = onOpenChat,
                )
            }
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

// Opens `GuildDialog::Invite`, which comes with the settings step (#566).
private val InviteSeam: () -> Unit = {}

/** `dxf-channels-heading`: 56 dp, the guild's name and the live event, then invite and create. */
@Composable
private fun Heading(guild: Guild?, dmMode: Boolean, canManage: Boolean, onInvite: () -> Unit, onCreate: () -> Unit) {
    val colors = Ember.colors
    Row(
        Modifier.fillMaxWidth().height(56.dp).padding(start = 13.dp, end = 5.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Row(Modifier.weight(1f), verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            Text(
                when {
                    dmMode -> t("Direct Messages")
                    guild != null -> guild.name
                    else -> t("No guild")
                },
                color = colors.text,
                fontFamily = DisplayFamily,
                letterSpacing = DisplayTracking,
                fontWeight = FontWeight.SemiBold,
                fontSize = 16.sp,
                maxLines = 1,
                overflow = TextOverflow.Ellipsis,
                modifier = Modifier.weight(1f, fill = false).semantics { heading() },
            )
            if (!dmMode) guild?.liveEvent?.let { LiveEventBadge(it) }
        }
        if (!dmMode && guild?.can?.invite == true) {
            val label = t("Invite people")
            Box(
                Modifier
                    .sizeIn(minWidth = TouchTarget, minHeight = TouchTarget)
                    .clip(RoundedCornerShape(8.dp))
                    .clickable(role = Role.Button, onClickLabel = label, onClick = onInvite),
                contentAlignment = Alignment.Center,
            ) {
                Icon(DxIcons.UserPlus, contentDescription = label, tint = colors.textMuted, modifier = Modifier.size(16.dp))
            }
        }
        if (canManage) {
            val label = t("Create a channel")
            Box(
                Modifier
                    .sizeIn(minWidth = TouchTarget, minHeight = TouchTarget)
                    .clickable(role = Role.Button, onClickLabel = label, onClick = onCreate)
                    .semantics { contentDescription = label },
                contentAlignment = Alignment.Center,
            ) {
                Box(
                    Modifier.size(24.dp).dashedBorder(colors.border, 4.dp),
                    contentAlignment = Alignment.Center,
                ) {
                    Text("+", color = colors.textMuted, fontSize = 14.sp, lineHeight = 14.sp)
                }
            }
        }
    }
    Box(Modifier.fillMaxWidth().height(1.dp).background(colors.mobileLine))
}

/** `events::LiveEventBadge`; its dot does not pulse yet. */
@Composable
private fun LiveEventBadge(name: String) {
    val colors = Ember.colors
    val description = t("Happening now: {0}", name)
    Row(
        Modifier
            .widthIn(max = 176.dp)
            .height(20.dp)
            .clip(CircleShape)
            .background(colors.accentSoft)
            .padding(horizontal = 6.dp)
            .semantics(mergeDescendants = true) { contentDescription = description },
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(4.dp),
    ) {
        Box(Modifier.size(6.dp).clip(CircleShape).background(colors.accent))
        Text(name, color = colors.accent, fontSize = 10.5.sp, fontWeight = FontWeight.Medium, maxLines = 1, overflow = TextOverflow.Ellipsis)
    }
}

/** `CreateChannelForm`: a name, its kind, and a divider's style; an empty name just closes it. */
@Composable
private fun CreateChannelForm(onDone: (String, ChannelKind, DividerStyle) -> Unit) {
    val colors = Ember.colors
    var name by rememberSaveable { mutableStateOf("") }
    var kind by rememberSaveable { mutableStateOf(ChannelKind.Text.name) }
    var style by rememberSaveable { mutableStateOf(DividerStyle.Title.name) }
    val picked = ChannelKind.valueOf(kind)
    val dividing = picked == ChannelKind.Divider
    val submit = { onDone(name.trim(), picked, DividerStyle.valueOf(style)) }
    Column(Modifier.fillMaxWidth().padding(8.dp), verticalArrangement = Arrangement.spacedBy(6.dp)) {
        DxTextField(
            value = name,
            onValueChange = { name = it.take(CHANNEL_NAME_MAX) },
            placeholder = if (dividing) t("Divider text or emoji…") else t("Channel name…"),
            fontSize = 12f,
            keyboardOptions = KeyboardOptions(imeAction = ImeAction.Done),
            keyboardActions = KeyboardActions(onDone = { submit() }),
        )
        Row(horizontalArrangement = Arrangement.spacedBy(4.dp)) {
            ToggleChip(t("# Text"), picked == ChannelKind.Text) { kind = ChannelKind.Text.name }
            ToggleChip(t("♪ Voice"), picked == ChannelKind.Voice) { kind = ChannelKind.Voice.name }
            ToggleChip(t("— Divider"), dividing) { kind = ChannelKind.Divider.name }
            ChipButton(t("Add"), colors.accent, colors.border, onClick = submit)
        }
        if (dividing) {
            DividerStylePicker(DividerStyle.valueOf(style)) { style = it.name }
        }
    }
    Box(Modifier.fillMaxWidth().height(1.dp).background(colors.border))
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
    val base = Modifier
        .fillMaxWidth()
        .padding(top = 10.dp, bottom = 2.dp)
        .heightIn(min = 24.dp)
    val held = if (onMenu == null) {
        base
    } else {
        base.trackPress(press).combinedClickable(onLongClickLabel = label, onLongClick = hold, onClick = {})
    }
    Row(
        held.padding(horizontal = 8.dp),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(8.dp),
    ) {
        if (channel.divider == DividerStyle.Centered) Rule()
        Text(
            channel.name.uppercase(),
            color = colors.textDim,
            fontSize = 10.sp,
            fontWeight = FontWeight.SemiBold,
            letterSpacing = 0.08.em,
            maxLines = 1,
            overflow = TextOverflow.Ellipsis,
            modifier = Modifier.semantics { heading() },
        )
        Rule()
        if (channel.access != null) Lock()
    }
}

@Composable
private fun RowScope.Rule() {
    Box(Modifier.weight(1f).height(1.dp).background(Ember.colors.border))
}

@Composable
fun Lock() {
    val description = t("Hidden from everyone but the roles and people allowed")
    Text("🔒", color = Ember.colors.textDim, fontSize = 10.sp, modifier = Modifier.semantics { contentDescription = description })
}

/** `dxf-text-channel`: 44 dp, mobile-muted whatever its state, the panel behind the one being read. */
@OptIn(ExperimentalFoundationApi::class)
@Composable
private fun TextChannelRow(channel: Channel, active: Boolean, onMenu: (Channel, Offset) -> Unit, onClick: () -> Unit) {
    val colors = Ember.colors
    val press = remember { PressPoint() }
    val hold: () -> Unit = { press.inRoot()?.let { onMenu(channel, it) } }
    val shape = RoundedCornerShape(12.dp)
    val strong = active || channel.unread
    Box(Modifier.fillMaxWidth()) {
        if (active) {
            Box(
                Modifier
                    .align(Alignment.CenterStart)
                    .offset(x = (-8).dp)
                    .size(3.dp, 18.dp)
                    .clip(RoundedCornerShape(topEnd = 3.dp, bottomEnd = 3.dp))
                    .background(colors.accent),
            )
        }
        Row(
            Modifier
                .fillMaxWidth()
                .heightIn(min = 44.dp)
                .clip(shape)
                .background(if (active) colors.panel2 else Color.Transparent)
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
            horizontalArrangement = Arrangement.spacedBy(8.dp),
        ) {
            Text("#", color = colors.mobileMuted.copy(alpha = 0.7f), fontFamily = MonoFamily, fontSize = 13.sp)
            val badge = channelBadge(channel.unread, channel.mentions)
            Row(Modifier.weight(1f), verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                Text(
                    channel.name,
                    color = colors.mobileMuted,
                    fontSize = 13.5.sp,
                    fontWeight = if (strong) FontWeight.Medium else FontWeight.Normal,
                    maxLines = 1,
                    overflow = TextOverflow.Ellipsis,
                    modifier = Modifier.weight(1f, fill = false),
                )
                if (badge == Badge.Dot) UnreadDot(6, ringed = false)
            }
            if (badge is Badge.Count) CountPill(badge.text, colors.danger, Color.White)
            if (channel.muted) Marker("🔕", t("Muted"))
            if (channel.readOnly) Marker("🔒", t("Read-only"))
        }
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
private fun Marker(glyph: String, description: String) {
    Text(glyph, color = Ember.colors.textDim, fontSize = 10.sp, modifier = Modifier.semantics { contentDescription = description })
}

@Composable
private fun DmList(vm: WorkspaceViewModel, selected: String?, onOpenChat: () -> Unit) {
    val core = vm.core
    val dms by core.dms.collectAsStateWithLifecycle()
    val requests by core.dmRequests.collectAsStateWithLifecycle()
    var showRequests by rememberSaveable { mutableStateOf(false) }
    Column(
        Modifier
            .fillMaxSize()
            .verticalScroll(rememberScrollState())
            .padding(horizontal = 6.dp, vertical = 12.dp),
        verticalArrangement = Arrangement.spacedBy(4.dp),
    ) {
        StartDmByKey { pubkey ->
            core.startDm(pubkey)
            onOpenChat()
        }
        if (requests > 0 || showRequests) {
            RequestsToggle(requests) { showRequests = !showRequests }
        }
        if (showRequests) RequestList(core, onOpenChat)
        if (dms.isEmpty()) {
            Text(
                t("No conversations yet. Paste someone's npub above, or click a member."),
                color = Ember.colors.textDim,
                fontSize = 12.sp,
                lineHeight = 19.sp,
                modifier = Modifier.padding(horizontal = 8.dp),
            )
        }
        for (dm in dms) {
            key(dm.channelId) {
                DmRowItem(dm, dm.channelId == selected, onMenu = { at -> vm.show(Overlay.DmMenu(dm.channelId, at)) }) {
                    core.openDm(dm.channelId)
                    onOpenChat()
                }
            }
        }
    }
}

@Composable
private fun RequestsToggle(count: Int, onClick: () -> Unit) {
    val colors = Ember.colors
    Row(
        Modifier
            .fillMaxWidth()
            .heightIn(min = TouchTarget)
            .clip(RoundedCornerShape(4.dp))
            .clickable(role = Role.Button, onClick = onClick)
            .padding(horizontal = 8.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Text(t("Requests"), color = colors.textMuted, fontSize = 14.sp, modifier = Modifier.weight(1f))
        Text(count.toString(), color = colors.textDim, fontFamily = MonoFamily, fontSize = 10.sp)
    }
}

/** `dxf-dm-row`; its ✕ shows only on hover, which a phone has none of. A long press opens `dm_menu.rs`. */
@OptIn(ExperimentalFoundationApi::class)
@Composable
private fun DmRowItem(dm: DmRow, active: Boolean, onMenu: (Offset) -> Unit, onClick: () -> Unit) {
    val colors = Ember.colors
    val shape = RoundedCornerShape(12.dp)
    val muted = t("Muted")
    val press = remember { PressPoint() }
    Row(
        Modifier
            .fillMaxWidth()
            .heightIn(min = 56.dp)
            .clip(shape)
            .background(if (active) colors.accentSoft else Color.Transparent)
            .trackPress(press)
            .combinedClickable(
                role = Role.Button,
                onLongClickLabel = if (dm.muted) t("Unmute this conversation") else t("Mute this conversation"),
                onLongClick = { press.inRoot()?.let(onMenu) },
                onClick = onClick,
            )
            .semantics { selected = active }
            .padding(7.dp),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(10.dp),
    ) {
        Avatar(dm.avatar, dm.name, size = 34.dp, fontSize = 12f)
        Text(
            buildDmName(dm.name, discriminator(dm.peerPubkey), if (active) colors.accent else colors.text, colors.mobileMuted),
            fontSize = 14.sp,
            maxLines = 1,
            overflow = TextOverflow.Ellipsis,
            modifier = Modifier
                .weight(1f)
                .alpha(if (dm.muted) 0.6f else 1f)
                .then(if (dm.muted) Modifier.semantics { contentDescription = "${dm.name}, $muted" } else Modifier),
        )
        val badge = countBadge(dm.unread)
        if (badge is Badge.Count) CountPill(badge.text, colors.accent, Color(0xFF1A1206))
    }
}

private fun buildDmName(name: String, disc: String, nameColor: Color, discColor: Color) = buildAnnotatedString {
    withStyle(SpanStyle(color = nameColor)) { append(name) }
    withStyle(SpanStyle(color = discColor, fontFamily = MonoFamily, fontSize = 10.sp)) { append(" #$disc") }
}

/** `StartDmByKey`: Enter checks the key as `pubkey_from_input` does; an error stays until the next edit. */
@Composable
private fun StartDmByKey(onStart: (String) -> Unit) {
    val colors = Ember.colors
    val i18n = LocalI18n.current
    var input by rememberSaveable { mutableStateOf("") }
    var error by rememberSaveable { mutableStateOf<String?>(null) }
    val start = {
        val raw = input.trim()
        if (raw.isNotEmpty()) {
            pubkeyFromInput(raw)
                .onSuccess {
                    error = null
                    input = ""
                    onStart(it)
                }
                .onFailure { error = it.message }
        }
    }
    Column(Modifier.fillMaxWidth().padding(start = 6.dp, end = 6.dp, bottom = 10.dp), verticalArrangement = Arrangement.spacedBy(4.dp)) {
        DxTextField(
            value = input,
            onValueChange = {
                input = it
                error = null
            },
            placeholder = t("npub1… or hex key"),
            fontSize = 12f,
            keyboardOptions = KeyboardOptions(imeAction = ImeAction.Go),
            keyboardActions = KeyboardActions(onGo = { start() }),
            modifier = Modifier.background(colors.bg, RoundedCornerShape(12.dp)),
        )
        error?.let {
            Text(i18n.message(it), color = colors.danger, fontSize = 10.sp, modifier = Modifier.padding(horizontal = 4.dp))
        }
    }
}
