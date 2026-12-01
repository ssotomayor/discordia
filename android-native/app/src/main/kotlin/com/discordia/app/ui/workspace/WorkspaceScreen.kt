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
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.derivedStateOf
import androidx.compose.runtime.getValue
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
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.selected
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import androidx.lifecycle.viewmodel.compose.viewModel
import com.discordia.app.i18n.t
import com.discordia.app.model.ChannelKind
import com.discordia.app.model.ConnectionStatus
import com.discordia.app.model.Selection
import com.discordia.app.model.Session
import com.discordia.app.nav.BackEntry
import com.discordia.app.nav.BackPriority
import com.discordia.app.theme.Ember
import com.discordia.app.ui.AppViewModel
import com.discordia.app.ui.chat.ChatPane
import com.discordia.app.ui.chat.ChatViewModel
import com.discordia.app.ui.components.DxIcons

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
    val status by vm.connection.collectAsStateWithLifecycle()
    val known by vm.knownServers.collectAsStateWithLifecycle()
    val guilds by vm.guilds.collectAsStateWithLifecycle()
    val channels by vm.channels.collectAsStateWithLifecycle()
    val members by vm.members.collectAsStateWithLifecycle()
    val selection by vm.selection.collectAsStateWithLifecycle()

    var tab by rememberSaveable { mutableIntStateOf(MobileTab.Channels.ordinal) }
    var menuOpen by rememberSaveable { mutableStateOf(false) }
    val pager = rememberPagerState(initialPage = tab) { MobileTab.entries.size }
    var railPick by remember { mutableStateOf<String?>(null) }

    BackEntry(BackPriority.SCREEN) { vm.disconnect() }
    BackEntry(BackPriority.CONTENT, enabled = tab != MobileTab.Channels.ordinal) { tab = MobileTab.Channels.ordinal }
    BackEntry(BackPriority.OVERLAY, enabled = menuOpen) { menuOpen = false }

    SelectionFollower(selection.dmMode to selection.channelId, railPick = { railPick }, onClearPick = { railPick = null }) {
        tab = MobileTab.Chat.ordinal
    }
    PagerFollower(pager, tab) { tab = it }

    val showMembers by remember {
        derivedStateOf {
            tab == MobileTab.Members.ordinal ||
                pager.settledPage == MobileTab.Members.ordinal ||
                pager.currentPage + pager.currentPageOffsetFraction > MobileTab.Chat.ordinal
        }
    }
    val navInset = WindowInsets.navigationBars.asPaddingValues().calculateBottomPadding()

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
                            selectedGuild = selection.guildId.takeUnless { selection.dmMode },
                            onPickGuild = { id ->
                                val before = selection.channelId
                                vm.selectGuild(id) { picked ->
                                    if (picked != null && picked != before) railPick = picked
                                }
                            },
                            onSwitchServer = { vm.connect(it.key) },
                            modifier = Modifier.width(64.dp),
                        )
                        Box(Modifier.width(1.dp).fillMaxHeight().background(colors.mobileLine))
                        ChannelsColumn(
                            guild = guilds.firstOrNull { it.id == selection.guildId },
                            channels = channels,
                            selectedChannel = selection.channelId,
                            connecting = status != ConnectionStatus.Ready,
                            onPickChannel = { channel ->
                                // A voice channel joins the call, which comes with phase 7 (#566).
                                if (channel.kind == ChannelKind.Text) {
                                    vm.selectChannel(channel.id)
                                    tab = MobileTab.Chat.ordinal
                                }
                            },
                            modifier = Modifier.weight(1f),
                        )
                    }
                    MobileTab.Chat -> ChatPane(chat, modifier = pageModifier)
                    MobileTab.Members -> if (showMembers) {
                        MembersPane(members, onBackToChat = { tab = MobileTab.Chat.ordinal }, modifier = pageModifier)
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
                        // Appearance, Agents, Server Settings and the topology view arrive with phase 8 (#566).
                        MoreAction.Appearance, MoreAction.Agents, MoreAction.ServerSettings, MoreAction.Connection -> Unit
                    }
                },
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
