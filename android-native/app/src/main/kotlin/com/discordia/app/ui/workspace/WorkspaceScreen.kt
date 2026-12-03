package com.discordia.app.ui.workspace

import androidx.compose.animation.core.LinearEasing
import androidx.compose.animation.core.tween
import androidx.compose.foundation.ExperimentalFoundationApi
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.RowScope
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.WindowInsetsSides
import androidx.compose.foundation.layout.asPaddingValues
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.imePadding
import androidx.compose.foundation.layout.navigationBars
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.only
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.safeDrawing
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.windowInsetsPadding
import androidx.compose.foundation.pager.HorizontalPager
import androidx.compose.foundation.pager.PagerState
import androidx.compose.foundation.pager.rememberPagerState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.material3.Icon
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.derivedStateOf
import androidx.compose.runtime.getValue
import androidx.compose.runtime.key
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.runtime.snapshotFlow
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.layout.onGloballyPositioned
import androidx.compose.ui.layout.positionInRoot
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.selected
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import androidx.lifecycle.viewmodel.compose.viewModel
import com.discordia.app.i18n.t
import com.discordia.app.model.ConnectionStatus
import com.discordia.app.model.Guild
import com.discordia.app.model.Selection
import com.discordia.app.model.Session
import com.discordia.app.model.VideoKind
import com.discordia.app.nav.BackEntry
import com.discordia.app.nav.BackPriority
import com.discordia.app.theme.Ember
import com.discordia.app.theme.GuildAccent
import com.discordia.app.ui.AppViewModel
import com.discordia.app.ui.chat.ChatPane
import com.discordia.app.ui.chat.ChatViewModel
import com.discordia.app.ui.components.DxIcons
import com.discordia.app.ui.social.DmMenu
import com.discordia.app.model.CropShape
import com.discordia.app.ui.appearance.AppearanceSheet
import com.discordia.app.ui.appearance.AppearanceViewModel
import com.discordia.app.ui.connection.ConnectionDialog
import com.discordia.app.ui.profile.CropEditor
import com.discordia.app.ui.profile.ProfileEditor
import com.discordia.app.ui.profile.ProfileViewModel
import com.discordia.app.ui.media.CameraSetupDialog
import com.discordia.app.ui.media.FullscreenStream
import com.discordia.app.ui.media.InlineView
import com.discordia.app.ui.media.MediaKeys
import com.discordia.app.ui.media.MediaStrip
import com.discordia.app.ui.media.StreamViewFollower
import com.discordia.app.ui.media.mediaChatTarget
import com.discordia.app.ui.media.mediaKeys
import com.discordia.app.ui.media.mediaPanelVisible
import com.discordia.app.ui.media.mediaStarted
import com.discordia.app.ui.voice.SignalInfo
import com.discordia.app.ui.voice.SoundboardPopover
import com.discordia.app.ui.tools.BotCommandsSection
import com.discordia.app.ui.tools.ToolsViewModel
import com.discordia.app.ui.voice.VoiceInviteDialog
import com.discordia.app.model.GuildTab
import com.discordia.app.ui.guild.AddGuildSheet
import com.discordia.app.ui.guild.GuildAccentDialog
import com.discordia.app.ui.guild.GuildInviteDialog
import com.discordia.app.ui.guild.GuildSettingsSheet
import com.discordia.app.ui.guild.GuildSettingsViewModel
import com.discordia.app.ui.agents.AgentsViewModel
import com.discordia.app.ui.apps.IntegrationsSheet
import com.discordia.app.ui.apps.IntegrationsViewModel
import com.discordia.app.ui.server.ServerSettingsSheet
import com.discordia.app.ui.server.ServerSettingsViewModel
import com.discordia.app.ui.voice.VoiceMenu
import com.discordia.app.ui.voice.VoiceMenuActions
import com.discordia.app.ui.voice.VoiceViewModel

private val NAV_HEIGHT = 56.dp

/**
 * `mobile_workspace.rs` `MobileWorkspace`: Channels, Chat and Members side by side in a pager
 * over a bottom bar. Every page stays composed, so a list's scroll survives turning away from it.
 */
@OptIn(ExperimentalFoundationApi::class)
@Composable
fun WorkspaceScreen(vm: AppViewModel, session: Session, onOpenSettings: () -> Unit) {
    val colors = Ember.colors
    val chat: ChatViewModel = viewModel(factory = AppViewModel.Factory)
    val workspace: WorkspaceViewModel = viewModel(factory = AppViewModel.Factory)
    val core = workspace.core
    val status by vm.connection.collectAsStateWithLifecycle()
    val known by vm.knownServers.collectAsStateWithLifecycle()
    val guilds by vm.guilds.collectAsStateWithLifecycle()
    val selection by vm.selection.collectAsStateWithLifecycle()
    val rail by core.rail.collectAsStateWithLifecycle()
    val appearance by core.appearance.collectAsStateWithLifecycle()

    val appearanceVm: AppearanceViewModel = viewModel(factory = AppViewModel.Factory)
    val agents: AgentsViewModel = viewModel(factory = AppViewModel.Factory)
    val serverSettings: ServerSettingsViewModel = viewModel(factory = AppViewModel.Factory)
    val profile: ProfileViewModel = viewModel(factory = AppViewModel.Factory)
    val calls: VoiceViewModel = viewModel(factory = AppViewModel.Factory)
    val channels by core.channels.collectAsStateWithLifecycle()
    val myVoice by core.myVoice.collectAsStateWithLifecycle()
    val video by core.video.collectAsStateWithLifecycle()
    val account by core.myAccount.collectAsStateWithLifecycle()

    var tab by rememberSaveable { mutableIntStateOf(MobileTab.Channels.ordinal) }
    var menuOpen by rememberSaveable { mutableStateOf(false) }
    var connectionOpen by rememberSaveable { mutableStateOf(false) }
    val openConnection = { connectionOpen = true }
    val pager = rememberPagerState(initialPage = tab) { MobileTab.entries.size }
    var railPick by remember { mutableStateOf<String?>(null) }
    val guild = guilds.firstOrNull { it.id == selection.guildId }

    BackEntry(BackPriority.SCREEN) { vm.disconnect() }
    BackEntry(BackPriority.CONTENT, enabled = tab != MobileTab.Channels.ordinal) { tab = MobileTab.Channels.ordinal }
    BackEntry(BackPriority.OVERLAY, enabled = menuOpen) { menuOpen = false }

    SelectionFollower(selection.dmMode to selection.channelId, railPick = { railPick }, onClearPick = { railPick = null }) {
        tab = MobileTab.Chat.ordinal
    }
    PagerFollower(pager, tab) { tab = it }
    val mediaVisible = mediaPanelVisible(tab == MobileTab.Chat.ordinal, myVoice.channelId, selection, channels)
    MediaFollower(
        visible = mediaVisible,
        keys = mediaKeys(myVoice.sharing, myVoice.cameraOn, video.tiles),
        onVisible = core::setVideoVisible,
    ) {
        mediaChatTarget(myVoice.channelId, selection, channels)?.let(core::selectChannel)
        tab = MobileTab.Chat.ordinal
    }
    StreamViewFollower(calls, remember(video.tiles) { video.tiles.filter { it.kind == VideoKind.Screen && it.watching && !it.isSelf }.map { it.pubkey } })

    val showMembers by remember {
        derivedStateOf {
            tab == MobileTab.Members.ordinal ||
                pager.settledPage == MobileTab.Members.ordinal ||
                pager.currentPage + pager.currentPageOffsetFraction > MobileTab.Chat.ordinal
        }
    }
    val navInset = WindowInsets.navigationBars.asPaddingValues().calculateBottomPadding()
    val accent = guildAccentToApply(selection.dmMode, appearance.keepMyAccent, guild?.accent)

    GuildAccent(accent?.let { Color(it) }) {
        Box(
            Modifier
                .fillMaxSize()
                .background(colors.bg)
                .windowInsetsPadding(WindowInsets.safeDrawing.only(WindowInsetsSides.Top + WindowInsetsSides.Horizontal)),
        ) {
            // The resized WebView kept the bar above the keyboard, with the composer on top of it.
            Column(Modifier.fillMaxSize().imePadding()) {
                HorizontalPager(
                    state = pager,
                    modifier = Modifier.weight(1f).fillMaxWidth(),
                    beyondViewportPageCount = MobileTab.entries.size - 1,
                    key = { it },
                ) { page ->
                    val active = page == tab
                    val pageModifier = if (active) Modifier.fillMaxSize() else Modifier.fillMaxSize().clearAndSetSemantics { }
                    when (MobileTab.entries[page]) {
                        MobileTab.Channels -> Row(pageModifier.background(colors.bg)) {
                            ServerRail(
                                known = known,
                                current = session.server,
                                status = status,
                                guilds = guilds,
                                selectedGuild = selection.guildId,
                                dmMode = selection.dmMode,
                                rail = rail,
                                operator = session.isOperator,
                                onDms = {
                                    core.selectDms()
                                    tab = MobileTab.Channels.ordinal
                                },
                                onPickGuild = { id ->
                                    val before = selection.channelId
                                    vm.selectGuild(id) { picked ->
                                        if (picked != null && picked != before) railPick = picked
                                    }
                                },
                                onGuildMenu = { id, at -> workspace.show(Overlay.GuildMenu(id, at, Overlay.GuildMenu.Mode.Menu)) },
                                onSwitch = { server, guildId -> core.requestSwitch(server.key, guildId) },
                                onAddGuild = { workspace.show(Overlay.AddGuild) },
                                onAddServer = { workspace.show(Overlay.AddServer) },
                                modifier = Modifier.width(64.dp),
                            )
                            Box(Modifier.width(1.dp).fillMaxHeight().background(colors.mobileLine))
                            ChannelsColumn(
                                vm = workspace,
                                guild = guild,
                                selection = selection,
                                status = status,
                                onOpenChat = { tab = MobileTab.Chat.ordinal },
                                modifier = Modifier.weight(1f),
                            )
                        }
                        MobileTab.Chat -> ChatPane(chat, modifier = pageModifier) {
                            MediaStrip(calls, account?.pubkey, mediaVisible)
                        }
                        MobileTab.Members -> if (showMembers) {
                            MembersPane(workspace, guild, selection.dmMode, onBackToChat = { tab = MobileTab.Chat.ordinal }, modifier = pageModifier)
                        } else {
                            Box(pageModifier.background(colors.panelSolid))
                        }
                    }
                }
                BottomNav(
                    tab = tab,
                    menuOpen = menuOpen,
                    reconnecting = status == ConnectionStatus.Reconnecting,
                    dmMode = selection.dmMode,
                    onTab = { next ->
                        if (menuOpen) menuOpen = false
                        if (tab != next) tab = next
                    },
                    onMore = { menuOpen = !menuOpen },
                )
            }
            if (menuOpen) {
                MoreMenu(
                    operator = session.isOperator && status == ConnectionStatus.Ready,
                    navReach = NAV_HEIGHT + navInset,
                    onDismiss = { menuOpen = false },
                    onAction = { action ->
                        menuOpen = false
                        when (action) {
                            MoreAction.Disconnect -> vm.disconnect()
                            MoreAction.Settings -> onOpenSettings()
                            MoreAction.Appearance -> appearanceVm.show(true)
                            MoreAction.Connection -> openConnection()
                            MoreAction.Agents -> agents.show()
                            MoreAction.ServerSettings -> serverSettings.show()
                        }
                    },
                )
            }
            WorkspaceOverlays(workspace, calls, guilds, selection, navReach = NAV_HEIGHT + navInset, onManageAgents = agents::show)
            if (serverSettings.open) {
                if (session.isOperator) ServerSettingsSheet(serverSettings) else LaunchedEffect(Unit) { serverSettings.close() }
            }
            if (appearanceVm.open) AppearanceSheet(appearanceVm, navReach = NAV_HEIGHT + navInset)
            ProfileEditor(profile)
            chat.stickerCrop?.let { crop ->
                CropEditor(
                    core,
                    crop.path,
                    CropShape.Sticker,
                    onCancel = chat::stickerCropCancelled,
                    onApply = chat::stickerCropped,
                    onOriginal = chat::stickerOriginal,
                    originalBytes = crop.bytes,
                    originalLimit = crop.limit,
                )
            }
            if (connectionOpen) ConnectionDialog(core) { connectionOpen = false }
        }
    }
}

/**
 * Everything that floats over the pages, mounted here and not inside one (trap 22): the long-press
 * menus at the finger, then the dialogs, then the toast.
 */
@Composable
private fun WorkspaceOverlays(
    vm: WorkspaceViewModel,
    calls: VoiceViewModel,
    guilds: List<Guild>,
    selection: Selection,
    navReach: Dp,
    onManageAgents: () -> Unit,
) {
    val core = vm.core
    val channels by core.channels.collectAsStateWithLifecycle()
    val members by core.members.collectAsStateWithLifecycle()
    val roles by core.roles.collectAsStateWithLifecycle()
    val myVoice by core.myVoice.collectAsStateWithLifecycle()
    val profile by core.profileCard.collectAsStateWithLifecycle()
    val switchPrompt by core.switchPrompt.collectAsStateWithLifecycle()
    val rules by core.rulesPrompt.collectAsStateWithLifecycle()
    val toast by core.errorToast.collectAsStateWithLifecycle()
    val occupants by core.voiceOccupants.collectAsStateWithLifecycle()
    val video by core.video.collectAsStateWithLifecycle()
    val tools: ToolsViewModel = viewModel(factory = AppViewModel.Factory)
    val guildSettings: GuildSettingsViewModel = viewModel(factory = AppViewModel.Factory)
    val integrations: IntegrationsViewModel = viewModel(factory = AppViewModel.Factory)
    var origin by remember { mutableStateOf(Offset.Zero) }
    val close = { vm.show(null) }
    val openSettings = { guildId: String, tab: GuildTab ->
        guildSettings.open(guildId, tab)
        vm.show(Overlay.Settings(guildId, tab))
    }
    val overlay = vm.overlay

    BackEntry(BackPriority.OVERLAY, enabled = overlay != null) { vm.show(null) }
    BackEntry(BackPriority.OVERLAY, enabled = profile != null) { core.closeProfile() }
    BackEntry(BackPriority.OVERLAY, enabled = switchPrompt != null) { core.cancelSwitch() }
    BackEntry(BackPriority.OVERLAY, enabled = rules != null) { core.declineRules() }
    BackEntry(BackPriority.OVERLAY, enabled = myVoice.soundboardOpen) { core.toggleSoundboard() }
    BackEntry(BackPriority.OVERLAY, enabled = calls.streamView is InlineView.Fullscreen) { calls.showInline(InlineView.Mosaic) }

    Box(Modifier.fillMaxSize().onGloballyPositioned { origin = it.positionInRoot() }) {
        FullscreenStream(calls, video.tiles)
        if (myVoice.soundboardOpen) {
            val guildId = channels.firstOrNull { it.id == myVoice.channelId }?.guildId
            SoundboardPopover(
                calls,
                myVoice,
                anchor = calls.soundboardAnchor?.let { it - origin },
                canManage = guilds.firstOrNull { it.id == guildId }?.can?.manageGuild == true,
                onAddSounds = {
                    core.toggleSoundboard()
                    guildId?.let { openSettings(it, GuildTab.Soundboard) }
                },
            )
        }
        when (overlay) {
            null -> Unit
            is Overlay.ChannelMenu -> {
                val channel = channels.firstOrNull { it.id == overlay.channelId }
                val owner = guilds.firstOrNull { it.id == channel?.guildId }
                if (channel == null || owner == null) {
                    LaunchedEffect(overlay) { vm.show(null) }
                } else {
                    val order = orderedChannels(channels, channel.guildId)
                    ChannelMenu(
                        channel = channel,
                        at = overlay.at - origin,
                        mode = overlay.mode,
                        order = order,
                        canManage = owner.can.manageChannels,
                        canInvite = canInviteToVoice(channel, myVoice.channelId, members.any { it.isSelf && !it.bot }),
                        actions = ChannelMenuActions(
                            onMode = { vm.show(overlay.copy(mode = it)) },
                            onInvite = { vm.show(Overlay.VoiceInvite(channel.id)) },
                            onMute = {
                                core.setChannelMuted(channel.id, it)
                                close()
                            },
                            onAccess = { vm.show(Overlay.ChannelAccess(channel.id)) },
                            onMove = { target ->
                                core.reorderChannels(channel.guildId, reorderPositions(order, channel.id, target))
                                close()
                            },
                            onReadOnly = {
                                core.setChannelReadOnly(channel.id, it)
                                close()
                            },
                            onMarkdown = {
                                core.setChannelMarkdown(channel.id, it)
                                close()
                            },
                            onSave = { name, topic, divider -> core.updateChannel(channel.id, name, topic, divider) },
                            onDelete = {
                                core.deleteChannel(channel.id)
                                close()
                            },
                            onClose = close,
                        ),
                    )
                }
            }
            is Overlay.MemberMenu -> {
                val member = members.firstOrNull { it.pubkey == overlay.pubkey }
                val guildId = selection.guildId
                if (member == null || guildId == null) {
                    LaunchedEffect(overlay) { vm.show(null) }
                } else {
                    MemberMenu(
                        member = member,
                        at = overlay.at - origin,
                        mode = overlay.mode,
                        roles = roles,
                        actions = MemberMenuActions(
                            onMode = { vm.show(overlay.copy(mode = it)) },
                            onRole = { role, assigned -> core.setRole(guildId, member.pubkey, role, assigned) },
                            onDisconnect = {
                                core.disconnectVoice(guildId, member.pubkey)
                                close()
                            },
                            onKick = {
                                core.kick(guildId, member.pubkey)
                                close()
                            },
                            onBan = {
                                core.ban(guildId, member.pubkey)
                                close()
                            },
                            onAddXp = {
                                core.addXp(guildId, member.pubkey, it)
                                close()
                            },
                            onSetXp = {
                                core.setXp(guildId, member.pubkey, it)
                                close()
                            },
                            onClose = close,
                        ),
                    )
                }
            }
            is Overlay.GuildMenu -> {
                val guild = guilds.firstOrNull { it.id == overlay.guildId }
                if (guild == null) {
                    LaunchedEffect(overlay) { vm.show(null) }
                } else {
                    GuildMenu(
                        guild = guild,
                        at = overlay.at - origin,
                        mode = overlay.mode,
                        candidates = { core.membersOf(guild.id) },
                        actions = GuildMenuActions(
                            onMode = { vm.show(overlay.copy(mode = it)) },
                            onInvite = { vm.show(Overlay.Invite(guild.id)) },
                            onAccent = { vm.show(Overlay.Accent(guild.id)) },
                            onSettings = { openSettings(guild.id, GuildTab.Overview) },
                            onIntegrations = {
                                integrations.open(guild.id)
                                vm.show(Overlay.Integrations(guild.id))
                            },
                            onRoles = { openSettings(guild.id, GuildTab.Roles) },
                            onMute = {
                                core.setGuildMuted(guild.id, it)
                                close()
                            },
                            onDefault = {
                                core.setDefaultGuild(if (it) guild.id else null)
                                close()
                            },
                            onTransfer = {
                                core.transferOwnership(guild.id, it)
                                close()
                            },
                            onDelete = {
                                core.deleteGuild(guild.id)
                                close()
                            },
                            onLeave = {
                                core.leaveGuild(guild.id)
                                close()
                            },
                            onClose = close,
                        ),
                    )
                }
            }
            is Overlay.DmMenu -> DmMenu(core, overlay.channelId, overlay.at - origin, onClose = close)
            is Overlay.VoiceMenu -> {
                // Whoever it was opened on may leave the call, or we may; the menu goes with them.
                val occupant = occupants.firstOrNull { it.pubkey == overlay.pubkey }
                if (occupant == null) {
                    LaunchedEffect(overlay) { vm.show(null) }
                } else {
                    VoiceMenu(
                        occupant,
                        myVoice.pingMs,
                        overlay.at - origin,
                        VoiceMenuActions(
                            onVolume = { core.setUserVolume(occupant.pubkey, it) },
                            onLocalMute = { core.setUserMuted(occupant.pubkey, it) },
                            onProfile = {
                                core.openProfile(occupant.pubkey)
                                close()
                            },
                            onDisconnect = {
                                channels.firstOrNull { it.id == occupant.channelId }?.let { core.disconnectVoice(it.guildId, occupant.pubkey) }
                                close()
                            },
                            onClose = close,
                        ),
                    )
                }
            }
            is Overlay.VoiceDiagnostics -> {
                val occupant = occupants.firstOrNull { it.pubkey == overlay.pubkey && it.signal != null }
                if (occupant == null) {
                    LaunchedEffect(overlay) { vm.show(null) }
                } else {
                    SignalInfo(occupant, myVoice.pingMs, overlay.at - origin, onClose = close)
                }
            }
            is Overlay.VoiceInvite -> key(overlay.channelId) { VoiceInviteDialog(core, overlay.channelId, onClose = close) }
            is Overlay.CameraSetup -> {
                if (myVoice.channelId == null) {
                    LaunchedEffect(overlay) { vm.show(null) }
                } else {
                    key(overlay.channelId) { CameraSetupDialog(calls, overlay.channelId, onClose = close) }
                }
            }
            is Overlay.Invite -> key(overlay.guildId) { GuildInviteDialog(core, overlay.guildId, onCopy = vm::copy, onClose = close) }
            Overlay.AddGuild -> AddGuildSheet(core, onClose = close)
            Overlay.AddServer -> AddServerDialog(core, onClose = close)
            is Overlay.Settings -> key(overlay.guildId) {
                GuildSettingsSheet(guildSettings, overlay.guildId) {
                    guildSettings.close()
                    close()
                }
            }
            is Overlay.Integrations -> key(overlay.guildId) {
                IntegrationsSheet(integrations, overlay.guildId, onManageAgents = onManageAgents) {
                    integrations.close()
                    close()
                }
            }
            is Overlay.Accent -> {
                val guild = guilds.firstOrNull { it.id == overlay.guildId }
                if (guild == null) {
                    LaunchedEffect(overlay) { vm.show(null) }
                } else {
                    key(guild.id) { GuildAccentDialog(guild, onApply = { vm.setGuildAccent(guild.id, it) }, onClose = close) }
                }
            }
            is Overlay.ChannelAccess -> {
                val channel = channels.firstOrNull { it.id == overlay.channelId }
                val owner = guilds.firstOrNull { it.id == channel?.guildId }
                if (channel == null || owner == null) {
                    LaunchedEffect(overlay) { vm.show(null) }
                } else {
                    key(channel.id) {
                        ChannelAccessDialog(
                            channel = channel,
                            roles = roles,
                            members = members,
                            canManage = owner.can.manageChannels,
                            onSave = {
                                core.setChannelAccess(channel.id, it)
                                close()
                            },
                            onClose = close,
                        )
                    }
                }
            }
        }
        profile?.let { card ->
            ProfileCardDialog(
                card,
                onCopy = { vm.copy(card.pubkey) },
                onContact = { core.setContact(card.pubkey, !card.isContact) },
                // `open_conversation` turns no page, so the person stays where the card was opened.
                onMessage = {
                    core.closeProfile()
                    core.startDm(card.pubkey)
                },
                onClose = core::closeProfile,
            ) {
                val guildId = selection.guildId
                if (guildId != null) {
                    val commands by remember(guildId, card.pubkey) { core.botCommands(guildId, card.pubkey) }.collectAsStateWithLifecycle()
                    commands?.let { set -> BotCommandsSection(set) { command -> tools.press(guildId, set, command) } }
                }
            }
        }
        switchPrompt?.let { SwitchConfirmDialog(it, onSwitch = core::confirmSwitch, onStay = core::cancelSwitch) }
        rules?.let { RulesPromptDialog(it, onAccept = core::acceptRules, onDecline = core::declineRules) }
        val notice = calls.notice
        (toast ?: notice)?.let { message ->
            ErrorToast(
                message,
                onDismiss = if (toast != null) core::dismissToast else calls::dismissNotice,
                modifier = Modifier.align(Alignment.BottomCenter).padding(start = 16.dp, end = 16.dp, bottom = navReach + 8.dp),
            )
        }
    }
}

/** Turns to Chat when the selection changes from elsewhere, by the rule of [opensChat]. */
@Composable
private fun SelectionFollower(
    current: Pair<Boolean, String?>,
    railPick: () -> String?,
    onClearPick: () -> Unit,
    onOpenChat: () -> Unit,
) {
    var previous by remember { mutableStateOf(current) }
    LaunchedEffect(current) {
        if (current == previous) return@LaunchedEffect
        val pick = railPick()
        val open = opensChat(
            previous = Selection(previous.first, null, previous.second),
            current = Selection(current.first, null, current.second),
            railPick = pick,
        )
        previous = current
        if (pick != null) onClearPick()
        if (open) onOpenChat()
    }
}

/**
 * Tells the room whether the strip is drawn, and once more that it is when the workspace goes, as
 * `use_drop` did. Media starting turns to its chat ([onStarted], `open_media_chat`).
 */
@Composable
private fun MediaFollower(visible: Boolean, keys: MediaKeys, onVisible: (Boolean) -> Unit, onStarted: () -> Unit) {
    val tell by rememberUpdatedState(onVisible)
    LaunchedEffect(visible) { tell(visible) }
    DisposableEffect(Unit) { onDispose { tell(true) } }
    var previous by remember { mutableStateOf(keys) }
    LaunchedEffect(keys) {
        val old = previous
        previous = keys
        if (mediaStarted(old, keys)) onStarted()
    }
}

/** Keeps the pager on [tab], and [tab] on wherever a swipe settles. */
@OptIn(ExperimentalFoundationApi::class)
@Composable
private fun PagerFollower(pager: PagerState, tab: Int, onSettled: (Int) -> Unit) {
    val settled by rememberUpdatedState(onSettled)
    LaunchedEffect(tab) {
        val position = pager.currentPage + pager.currentPageOffsetFraction
        if (position == tab.toFloat()) return@LaunchedEffect
        val millis = pageTurnMillis(position, tab)
        if (millis < 1) {
            pager.scrollToPage(tab)
        } else {
            pager.animateScrollToPage(tab, animationSpec = tween(millis, easing = LinearEasing))
        }
    }
    LaunchedEffect(pager) {
        snapshotFlow { pager.settledPage }.collect { page -> settled(page) }
    }
}

@Composable
private fun BottomNav(
    tab: Int,
    menuOpen: Boolean,
    reconnecting: Boolean,
    dmMode: Boolean,
    onTab: (Int) -> Unit,
    onMore: () -> Unit,
) {
    val colors = Ember.colors
    Column(Modifier.fillMaxWidth().background(colors.panelSolid)) {
        Box(Modifier.fillMaxWidth().height(1.dp).background(colors.mobileLine))
        Row(
            Modifier
                .fillMaxWidth()
                .windowInsetsPadding(WindowInsets.navigationBars.only(WindowInsetsSides.Bottom))
                .height(NAV_HEIGHT - 1.dp),
        ) {
            NavButton(DxIcons.ChannelList, t("Channels"), tab == MobileTab.Channels.ordinal && !menuOpen) { onTab(MobileTab.Channels.ordinal) }
            NavButton(DxIcons.Chat, t("Chat"), tab == MobileTab.Chat.ordinal && !menuOpen) { onTab(MobileTab.Chat.ordinal) }
            NavButton(DxIcons.Users, if (dmMode) t("Profile") else t("Members"), tab == MobileTab.Members.ordinal && !menuOpen) {
                onTab(MobileTab.Members.ordinal)
            }
            NavButton(
                if (menuOpen) DxIcons.Close else DxIcons.More,
                t("More"),
                menuOpen,
                badge = reconnecting,
                onClick = onMore,
            )
        }
    }
}

@Composable
private fun RowScope.NavButton(
    icon: ImageVector,
    label: String,
    active: Boolean,
    badge: Boolean = false,
    onClick: () -> Unit,
) {
    val colors = Ember.colors
    val tint = if (active) colors.accent else colors.textMuted
    Column(
        Modifier
            .weight(1f)
            .fillMaxHeight()
            .clickable(role = Role.Tab, onClick = onClick)
            .semantics(mergeDescendants = true) {
                selected = active
                contentDescription = label
            },
        horizontalAlignment = Alignment.CenterHorizontally,
        verticalArrangement = Arrangement.spacedBy(4.dp, Alignment.CenterVertically),
    ) {
        Box {
            Icon(icon, contentDescription = null, tint = tint, modifier = Modifier.size(21.dp))
            if (badge) {
                Box(
                    Modifier
                        .align(Alignment.TopEnd)
                        .offset(x = 4.dp, y = (-2).dp)
                        .size(8.dp)
                        .clip(CircleShape)
                        .background(colors.warn),
                )
            }
        }
        Text(
            label,
            color = tint,
            fontSize = 11.sp,
            lineHeight = 14.sp,
            fontWeight = if (active) FontWeight.SemiBold else FontWeight.Normal,
            maxLines = 1,
        )
    }
}
