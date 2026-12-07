package com.discordia.app.ui.shell

import com.discordia.app.ui.workspace.npubOf
import androidx.compose.animation.AnimatedVisibility
import androidx.compose.animation.expandVertically
import androidx.compose.animation.shrinkVertically
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.RowScope
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.WindowInsetsSides
import androidx.compose.foundation.layout.asPaddingValues
import androidx.compose.foundation.layout.consumeWindowInsets
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.navigationBars
import androidx.compose.foundation.layout.only
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.safeDrawing
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.sizeIn
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.windowInsetsPadding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.selection.selectable
import androidx.compose.foundation.selection.selectableGroup
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Icon
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.key
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.saveable.rememberSaveableStateHolder
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.shadow
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.layout.onSizeChanged
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import androidx.lifecycle.viewmodel.compose.viewModel
import com.discordia.app.i18n.LocalI18n
import com.discordia.app.i18n.t
import com.discordia.app.model.ConnectionStatus
import com.discordia.app.model.Identity
import com.discordia.app.model.Session
import com.discordia.app.nav.BackEntry
import com.discordia.app.nav.BackPriority
import com.discordia.app.theme.Ember
import com.discordia.app.theme.MonoFamily
import com.discordia.app.ui.AppViewModel
import com.discordia.app.ui.appearance.AppearanceSheet
import com.discordia.app.ui.appearance.AppearanceViewModel
import com.discordia.app.ui.call.CallPanel
import com.discordia.app.ui.call.CallViewModel
import com.discordia.app.ui.components.Avatar
import com.discordia.app.ui.components.Chrome
import com.discordia.app.ui.components.LocalChrome
import com.discordia.app.ui.components.DxIcons
import com.discordia.app.ui.home.HomeViewModel
import com.discordia.app.ui.home.ServersHome
import com.discordia.app.ui.profile.ProfileEditor
import com.discordia.app.ui.profile.ProfileViewModel
import com.discordia.app.ui.social.MessagesScreen
import com.discordia.app.ui.tools.BotCommandsSection
import com.discordia.app.ui.tools.ToolsViewModel
import com.discordia.app.ui.social.unreadTotal
import com.discordia.app.ui.workspace.ErrorToast
import com.discordia.app.ui.workspace.ProfileCardDialog
import com.discordia.app.ui.workspace.WorkspaceScreen
import com.discordia.app.ui.you.YouScreen

/**
 * The one shell: Servers, Messages and You over a bar that goes while a conversation is open.
 * Only the tab showing is composed, so only its Back handlers are registered.
 */
@Composable
fun AppShell(vm: AppViewModel, identity: Identity, session: Session?, onOpenSettings: () -> Unit) {
    val colors = Ember.colors
    val shell: ShellViewModel = viewModel(factory = AppViewModel.Factory)
    val home: HomeViewModel = viewModel(factory = AppViewModel.Factory)
    val calls: CallViewModel = viewModel(factory = AppViewModel.Factory)
    val appearance: AppearanceViewModel = viewModel(factory = AppViewModel.Factory)
    val profile: ProfileViewModel = viewModel(factory = AppViewModel.Factory)
    val tools: ToolsViewModel = viewModel(factory = AppViewModel.Factory)
    val core = vm.core
    val dms by core.dms.collectAsStateWithLifecycle()
    val relays by vm.relays.collectAsStateWithLifecycle()
    val status by vm.connection.collectAsStateWithLifecycle()
    val guilds by vm.guilds.collectAsStateWithLifecycle()
    val opened by core.dmNotificationOpen.collectAsStateWithLifecycle()
    val call by calls.call.collectAsStateWithLifecycle()
    val card by core.profileCard.collectAsStateWithLifecycle()
    val toast by core.errorToast.collectAsStateWithLifecycle()
    val holder = rememberSaveableStateHolder()
    var serverPageDeep by remember { mutableStateOf(false) }
    var dmChatShown by remember { mutableStateOf(false) }
    var barHeight by remember { mutableStateOf(0.dp) }
    val density = LocalDensity.current

    val tab = shell.tab
    val connected = session != null
    val inWorkspace = tab == ShellTab.Servers && connected
    val chrome = remember { Chrome() }
    val hidden = chrome.covers > 0 || tabsHidden(tab, connected, serverPageDeep, dmChatShown)

    // The workspace has no DM list any more: entering it while a DM is selected returns to the guild.
    fun leaveDms() {
        val selection = core.selection.value
        if (!selection.dmMode) return
        val guild = selection.guildId ?: guilds.firstOrNull()?.id ?: return
        vm.selectGuild(guild) {}
    }

    fun select(next: ShellTab) {
        if (next == ShellTab.Servers && connected) leaveDms()
        if (next != ShellTab.Messages) home.showChat(false)
        shell.show(next)
    }

    LaunchedEffect(opened) {
        val channel = opened ?: return@LaunchedEffect
        core.openDm(channel)
        shell.show(ShellTab.Messages)
        home.showChat(true)
        core.dmNotificationHandled()
    }
    val currentTab by rememberUpdatedState(tab)
    LaunchedEffect(core) {
        var previous = core.selection.value
        core.selection.collect { current ->
            val next = tabFor(previous, current, currentTab)
            previous = current
            when (next) {
                ShellTab.Messages -> {
                    shell.show(ShellTab.Messages)
                    home.showChat(true)
                }
                ShellTab.Servers -> {
                    home.showChat(false)
                    shell.chatAsked = true
                    shell.show(ShellTab.Servers)
                }
                else -> Unit
            }
        }
    }
    LaunchedEffect(session?.server?.key, guilds.isEmpty()) {
        if (inWorkspace) leaveDms()
    }
    BackEntry(BackPriority.SCREEN, enabled = tab != ShellTab.Servers) { select(ShellTab.Servers) }
    BackEntry(BackPriority.OVERLAY, enabled = !inWorkspace && card != null) { core.closeProfile() }

    CompositionLocalProvider(LocalChrome provides chrome) {
        Box(Modifier.fillMaxSize().background(colors.bg)) {
            Column(Modifier.fillMaxSize()) {
                val below = if (hidden) Modifier else Modifier.consumeWindowInsets(PaddingValues(bottom = barHeight))
                Box(Modifier.weight(1f).fillMaxWidth().then(below)) {
                    holder.SaveableStateProvider(tab.name) {
                        when (tab) {
                            ShellTab.Servers -> if (session == null) {
                                ServersHome(home)
                            } else {
                                key(session.server.key) {
                                    WorkspaceScreen(
                                        vm,
                                        session,
                                        onOpenSettings = onOpenSettings,
                                        onDeep = { serverPageDeep = it },
                                        chatAsked = shell.chatAsked,
                                        onChatOpened = { shell.chatAsked = false },
                                    )
                                }
                            }
                            ShellTab.Messages -> MessagesScreen(home, relays, onConversation = { dmChatShown = it })
                            ShellTab.You -> YouScreen(vm, identity, connected, onOpenSettings = onOpenSettings)
                        }
                    }
                }
                AnimatedVisibility(!hidden, enter = expandVertically(), exit = shrinkVertically()) {
                    ShellTabs(
                        tab = tab,
                        unread = unreadTotal(dms),
                        identity = identity,
                        reconnecting = connected && status == ConnectionStatus.Reconnecting,
                        onSelect = ::select,
                        modifier = Modifier.onSizeChanged { barHeight = with(density) { it.height.toDp() } },
                    )
                }
            }
            val navInset = WindowInsets.navigationBars.asPaddingValues().calculateBottomPadding()
            val reach = if (hidden) navInset else barHeight
            if (appearance.open) AppearanceSheet(appearance, navReach = reach)
            ProfileEditor(profile)
            if (call != null && !inWorkspace && tab != ShellTab.Messages && chrome.covers == 0) FloatingCall(calls, reach)
            if (!inWorkspace) {
                card?.let { shown ->
                    ProfileCardDialog(
                        shown,
                        onCopy = { home.copy(npubOf(shown.pubkey)) },
                        onContact = { core.setContact(shown.pubkey, !shown.isContact) },
                        onMessage = {
                            core.closeProfile()
                            core.startDm(shown.pubkey)
                            // Already the selected conversation: no change of selection will turn the tab.
                            val selection = core.selection.value
                            if (selection.dmMode && dms.any { it.peerPubkey == shown.pubkey && it.channelId == selection.channelId }) {
                                shell.show(ShellTab.Messages)
                                home.showChat(true)
                            }
                        },
                        onClose = core::closeProfile,
                    ) {
                        // A guild's bot met in a DM keeps its commands while that guild's server is connected.
                        val guildId = core.selection.collectAsStateWithLifecycle().value.guildId
                        if (connected && guildId != null) {
                            val commands by remember(guildId, shown.pubkey) { core.botCommands(guildId, shown.pubkey) }.collectAsStateWithLifecycle()
                            commands?.let { set -> BotCommandsSection(set) { command -> tools.press(guildId, set, command) } }
                        }
                    }
                }
                toast?.let { message ->
                    ErrorToast(
                        message,
                        onDismiss = core::dismissToast,
                        modifier = Modifier
                            .align(Alignment.BottomCenter)
                            .windowInsetsPadding(WindowInsets.safeDrawing.only(WindowInsetsSides.Horizontal))
                            .padding(start = 16.dp, end = 16.dp, bottom = reach + 16.dp),
                    )
                }
            }
        }
    }
}

/** `CallPanel` where no screen embeds it: a card at the top right, over the tab. */
@Composable
private fun FloatingCall(calls: CallViewModel, reach: Dp) {
    BoxWithConstraints(
        Modifier
            .fillMaxSize()
            .windowInsetsPadding(WindowInsets.safeDrawing.only(WindowInsetsSides.Top + WindowInsetsSides.Horizontal))
            .padding(top = 64.dp, end = 16.dp, bottom = reach + 16.dp),
        contentAlignment = Alignment.TopEnd,
    ) {
        val width = minOf(356.dp, maxWidth - 16.dp)
        Box(Modifier.width(width).heightIn(max = maxHeight).shadow(16.dp, RoundedCornerShape(14.dp)).verticalScroll(rememberScrollState())) {
            CallPanel(calls)
        }
    }
}

@Composable
private fun ShellTabs(
    tab: ShellTab,
    unread: Int,
    identity: Identity,
    reconnecting: Boolean,
    onSelect: (ShellTab) -> Unit,
    modifier: Modifier = Modifier,
) {
    val colors = Ember.colors
    val i18n = LocalI18n.current
    Column(modifier.fillMaxWidth().background(colors.panelSolid)) {
        Box(Modifier.fillMaxWidth().height(1.dp).background(colors.border))
        Row(
            Modifier
                .fillMaxWidth()
                .windowInsetsPadding(WindowInsets.navigationBars.only(WindowInsetsSides.Bottom + WindowInsetsSides.Horizontal))
                .padding(start = 4.dp, end = 4.dp, top = 6.dp)
                .selectableGroup(),
        ) {
            val servers = if (reconnecting) t("Servers") + ", " + t("Reconnecting") else t("Servers")
            TabItem(t("Servers"), servers, tab == ShellTab.Servers, { onSelect(ShellTab.Servers) }) { active ->
                TabIcon(DxIcons.Server, active)
                if (reconnecting) Dot(Modifier.align(Alignment.TopEnd).padding(end = 12.dp))
            }
            val messages = if (unread > 0) t("Messages") + ", " + i18n.plural("{0} unread message", "{0} unread messages", unread) else t("Messages")
            TabItem(t("Messages"), messages, tab == ShellTab.Messages, { onSelect(ShellTab.Messages) }) { active ->
                TabIcon(DxIcons.Chat, active)
                if (unread > 0) CountBadge(unread, Modifier.align(Alignment.TopEnd).padding(end = 6.dp))
            }
            TabItem(t("You"), t("You"), tab == ShellTab.You, { onSelect(ShellTab.You) }) {
                Avatar(identity.avatar, identity.displayName, size = 26.dp, modifier = Modifier.clearAndSetSemantics { })
            }
        }
    }
}

@Composable
private fun RowScope.TabItem(
    label: String,
    description: String,
    active: Boolean,
    onClick: () -> Unit,
    icon: @Composable androidx.compose.foundation.layout.BoxScope.(Boolean) -> Unit,
) {
    val colors = Ember.colors
    Column(
        Modifier
            .weight(1f)
            .heightIn(min = 58.dp)
            .clip(RoundedCornerShape(14.dp))
            .selectable(selected = active, role = Role.Tab, onClick = onClick)
            .semantics(mergeDescendants = true) { contentDescription = description }
            .padding(bottom = 4.dp),
        horizontalAlignment = Alignment.CenterHorizontally,
        verticalArrangement = Arrangement.spacedBy(4.dp, Alignment.CenterVertically),
    ) {
        Box(
            Modifier
                .size(width = 60.dp, height = 30.dp)
                .clip(RoundedCornerShape(15.dp))
                .then(if (active) Modifier.background(colors.accentSoft) else Modifier),
            contentAlignment = Alignment.Center,
        ) {
            icon(active)
        }
        Text(
            label,
            color = if (active) colors.text else colors.textMuted,
            fontSize = 12.sp,
            lineHeight = 15.sp,
            fontWeight = if (active) FontWeight.SemiBold else FontWeight.Medium,
            maxLines = 1,
            overflow = TextOverflow.Ellipsis,
            modifier = Modifier.padding(horizontal = 4.dp).clearAndSetSemantics { },
        )
    }
}

@Composable
private fun TabIcon(icon: ImageVector, active: Boolean) {
    val colors = Ember.colors
    Icon(icon, contentDescription = null, tint = if (active) colors.accentStrong else colors.textMuted, modifier = Modifier.size(22.dp))
}

@Composable
private fun Dot(modifier: Modifier) {
    Box(modifier.size(8.dp).clip(CircleShape).background(Ember.colors.warn))
}

@Composable
private fun CountBadge(count: Int, modifier: Modifier) {
    val colors = Ember.colors
    Box(
        modifier
            .sizeIn(minWidth = 18.dp, minHeight = 18.dp)
            .clip(CircleShape)
            .background(colors.accent)
            .padding(horizontal = 4.dp),
        contentAlignment = Alignment.Center,
    ) {
        Text(
            if (count > 99) "99+" else count.toString(),
            color = colors.onAccent,
            fontFamily = MonoFamily,
            fontSize = 10.sp,
            lineHeight = 12.sp,
            fontWeight = FontWeight.Bold,
            maxLines = 1,
        )
    }
}
