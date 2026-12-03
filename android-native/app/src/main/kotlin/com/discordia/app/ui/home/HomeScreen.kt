package com.discordia.app.ui.home

import androidx.compose.foundation.Image
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.WindowInsetsSides
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.only
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.safeDrawing
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.sizeIn
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.layout.windowInsetsPadding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Icon
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.shadow
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.platform.LocalConfiguration
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import androidx.lifecycle.viewmodel.compose.viewModel
import com.discordia.app.BuildConfig
import com.discordia.app.R
import com.discordia.app.i18n.t
import com.discordia.app.model.Identity
import com.discordia.app.model.RelayCount
import com.discordia.app.nav.BackEntry
import com.discordia.app.ui.agents.AgentsViewModel
import com.discordia.app.nav.BackPriority
import com.discordia.app.theme.DisplayFamily
import com.discordia.app.theme.DisplayTracking
import com.discordia.app.theme.Ember
import com.discordia.app.theme.colorMix
import com.discordia.app.ui.AppViewModel
import com.discordia.app.ui.call.CallPanel
import com.discordia.app.ui.call.CallViewModel
import com.discordia.app.ui.components.Avatar
import com.discordia.app.ui.components.DxIcons
import com.discordia.app.ui.components.PopupNote
import com.discordia.app.ui.components.TouchTarget
import com.discordia.app.ui.social.MobileSocial
import com.discordia.app.ui.social.unreadTotal
import com.discordia.app.ui.workspace.ErrorToast
import com.discordia.app.ui.workspace.ProfileCardDialog

/** `home.rs` `HomeView` on a phone: the top bar, then the way into a server, or Social in its place. */
@Composable
fun HomeScreen(vm: AppViewModel, identity: Identity, onOpenSettings: () -> Unit) {
    val colors = Ember.colors
    val home: HomeViewModel = viewModel(factory = AppViewModel.Factory)
    val account: AccountViewModel = viewModel(factory = AppViewModel.Factory)
    val calls: CallViewModel = viewModel(factory = AppViewModel.Factory)
    val agents: AgentsViewModel = viewModel(factory = AppViewModel.Factory)
    val core = home.core
    val relays by vm.relays.collectAsStateWithLifecycle()
    val dms by core.dms.collectAsStateWithLifecycle()
    val opened by core.dmNotificationOpen.collectAsStateWithLifecycle()
    val call by calls.call.collectAsStateWithLifecycle()
    val profile by core.profileCard.collectAsStateWithLifecycle()
    val toast by core.errorToast.collectAsStateWithLifecycle()
    var relayDetail by remember { mutableStateOf(false) }

    LaunchedEffect(opened) {
        val channel = opened ?: return@LaunchedEffect
        core.openDm(channel)
        home.showSocial(true)
        home.showChat(true)
        core.dmNotificationHandled()
    }
    BackEntry(BackPriority.SCREEN, enabled = home.social) { home.showSocial(false) }
    BackEntry(BackPriority.OVERLAY, enabled = home.accountOpen) { home.showAccount(false) }
    BackEntry(BackPriority.OVERLAY, enabled = relayDetail) { relayDetail = false }
    BackEntry(BackPriority.OVERLAY, enabled = profile != null) { core.closeProfile() }

    Box(Modifier.fillMaxSize().background(colors.bg)) {
        Column(
            Modifier
                .fillMaxSize()
                .windowInsetsPadding(WindowInsets.safeDrawing.only(WindowInsetsSides.Horizontal + WindowInsetsSides.Bottom)),
        ) {
            TopBar(
                identity = identity,
                relays = relays,
                unread = unreadTotal(dms),
                social = home.social,
                onRelays = { relayDetail = !relayDetail },
                onAgents = agents::show,
                onSocial = {
                    home.showAccount(false)
                    home.showSocial(!home.social)
                },
                onSettings = {
                    home.showAccount(false)
                    onOpenSettings()
                },
                onAccount = { home.showAccount(!home.accountOpen) },
            )
            if (home.social) {
                MobileSocial(home, onClose = { home.showSocial(false) }, modifier = Modifier.weight(1f))
            } else {
                Body(home, Modifier.weight(1f))
                Text(
                    BuildConfig.VERSION_NAME,
                    color = colors.textDim,
                    fontSize = 12.sp,
                    textAlign = TextAlign.End,
                    modifier = Modifier.fillMaxWidth().padding(horizontal = 20.dp, vertical = 8.dp),
                )
            }
        }
        if (relayDetail) RelayDetail(relays) { relayDetail = false }
        if (home.accountOpen) AccountMenu(account, identity) { home.showAccount(false) }
        if (!home.social && call != null) FloatingCall(calls)
        profile?.let { card ->
            ProfileCardDialog(
                card,
                onCopy = { home.copy(card.pubkey) },
                onContact = { core.setContact(card.pubkey, !card.isContact) },
                onMessage = {
                    core.closeProfile()
                    core.startDm(card.pubkey)
                    home.showSocial(true)
                },
                onClose = core::closeProfile,
            )
        }
        toast?.let { message ->
            ErrorToast(
                message,
                onDismiss = core::dismissToast,
                modifier = Modifier
                    .align(Alignment.BottomCenter)
                    .windowInsetsPadding(WindowInsets.safeDrawing)
                    .padding(start = 16.dp, end = 16.dp, bottom = 16.dp),
            )
        }
    }
}

@Composable
private fun Body(home: HomeViewModel, modifier: Modifier) {
    val colors = Ember.colors
    Column(
        modifier
            .fillMaxWidth()
            .verticalScroll(rememberScrollState()),
        horizontalAlignment = Alignment.CenterHorizontally,
    ) {
        Column(Modifier.widthIn(max = 706.dp).fillMaxWidth()) {
            Column(Modifier.padding(start = 28.dp, end = 28.dp, top = 20.dp)) {
                Text(
                    t("Go to a server"),
                    color = colors.text,
                    fontFamily = DisplayFamily,
                    letterSpacing = DisplayTracking,
                    fontWeight = FontWeight.SemiBold,
                    fontSize = 20.sp,
                )
                Text(
                    t("Reconnect to your last one, or join with a code from a friend."),
                    color = colors.textMuted,
                    fontSize = 13.sp,
                    modifier = Modifier.padding(top = 6.dp),
                )
            }
            ConnectForm(home, Modifier.padding(start = 28.dp, end = 28.dp, top = 16.dp, bottom = 20.dp))
        }
    }
}

@Composable
private fun TopBar(
    identity: Identity,
    relays: RelayCount,
    unread: Int,
    social: Boolean,
    onRelays: () -> Unit,
    onAgents: () -> Unit,
    onSocial: () -> Unit,
    onSettings: () -> Unit,
    onAccount: () -> Unit,
) {
    val colors = Ember.colors
    // mobile.css narrows the brand column and drops the Social label at 360 px and below.
    val narrow = LocalConfiguration.current.screenWidthDp <= 360
    Row(
        Modifier
            .fillMaxWidth()
            .background(colors.bg)
            .windowInsetsPadding(WindowInsets.safeDrawing.only(WindowInsetsSides.Top))
            .heightIn(min = 66.dp)
            .padding(top = 4.dp, bottom = 9.dp, end = 8.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Box(Modifier.width(if (narrow) 56.dp else 64.dp), contentAlignment = Alignment.Center) {
            Image(painterResource(R.drawable.discordia_logo), contentDescription = null, modifier = Modifier.size(44.dp))
        }
        RelayPill(relays, onRelays, Modifier.padding(start = 3.dp))
        Box(Modifier.weight(1f))
        Row(verticalAlignment = Alignment.CenterVertically) {
            ToolButton(t("Agents"), onClick = onAgents) {
                Icon(DxIcons.Bot, contentDescription = null, tint = colors.mobileMuted, modifier = Modifier.size(19.dp))
            }
            val socialLabel = if (unread > 0) t("Social") + " $unread" else t("Social")
            ToolButton(socialLabel, onClick = onSocial, wide = true, active = social) {
                val tint = if (social) colors.accent else colors.mobileMuted
                Icon(DxIcons.Users, contentDescription = null, tint = tint, modifier = Modifier.size(19.dp))
                if (!narrow) Text(t("Social"), color = tint, fontSize = 13.sp, modifier = Modifier.padding(start = 6.dp))
                if (unread > 0) {
                    Text(unread.toString(), color = colors.accent, fontSize = 13.sp, fontWeight = FontWeight.SemiBold, modifier = Modifier.padding(start = 6.dp))
                }
            }
            ToolButton(t("Settings"), onClick = onSettings) {
                Icon(DxIcons.Gear, contentDescription = null, tint = colors.mobileMuted, modifier = Modifier.size(19.dp))
            }
            ToolButton(t("Account"), onClick = onAccount) {
                Avatar(identity.avatar, identity.displayName, size = 44.dp)
            }
        }
    }
    Box(Modifier.fillMaxWidth().height(1.dp).background(colors.mobileLine))
}

@Composable
private fun RelayPill(relays: RelayCount, onClick: () -> Unit, modifier: Modifier = Modifier) {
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
private fun RelayDetail(relays: RelayCount, onDismiss: () -> Unit) {
    val colors = Ember.colors
    DropBackdrop(onDismiss)
    val shape = RoundedCornerShape(8.dp)
    Column(
        Modifier
            .windowInsetsPadding(WindowInsets.safeDrawing.only(WindowInsetsSides.Top + WindowInsetsSides.Horizontal))
            .padding(start = 60.dp, top = 66.dp, end = 16.dp)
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

/** `dxf-home-account-menu`: the identity card under the header, over a backdrop that closes it. */
@Composable
private fun AccountMenu(vm: AccountViewModel, identity: Identity, onDismiss: () -> Unit) {
    DropBackdrop(onDismiss)
    BoxWithConstraints(
        Modifier
            .fillMaxSize()
            .windowInsetsPadding(WindowInsets.safeDrawing)
            .padding(top = 66.dp, end = 8.dp, bottom = 8.dp),
        contentAlignment = Alignment.TopEnd,
    ) {
        val width = minOf(320.dp, maxWidth - 8.dp)
        AccountCard(
            vm,
            identity,
            Modifier
                .width(width)
                .heightIn(max = maxHeight)
                .shadow(16.dp, RoundedCornerShape(16.dp))
                .verticalScroll(rememberScrollState()),
        )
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

/** `CallPanel` outside Social: a card at the top right, over everything. */
@Composable
private fun FloatingCall(calls: CallViewModel) {
    BoxWithConstraints(
        Modifier
            .fillMaxSize()
            .windowInsetsPadding(WindowInsets.safeDrawing)
            .padding(top = 72.dp, end = 20.dp, bottom = 24.dp),
        contentAlignment = Alignment.TopEnd,
    ) {
        val width = minOf(356.dp, maxWidth - 20.dp)
        Box(Modifier.width(width).heightIn(max = maxHeight).shadow(16.dp, RoundedCornerShape(14.dp)).verticalScroll(rememberScrollState())) {
            CallPanel(calls)
        }
    }
}

@Composable
private fun ToolButton(
    label: String,
    onClick: () -> Unit,
    wide: Boolean = false,
    active: Boolean = false,
    content: @Composable () -> Unit,
) {
    val colors = Ember.colors
    val shape = RoundedCornerShape(12.dp)
    Box(
        Modifier
            .sizeIn(minWidth = TouchTarget, minHeight = TouchTarget)
            .clip(shape)
            .clickable(role = Role.Button, onClickLabel = label, onClick = onClick)
            .semantics(mergeDescendants = true) { contentDescription = label },
        contentAlignment = Alignment.Center,
    ) {
        Row(
            Modifier
                .heightIn(min = 44.dp)
                .widthIn(min = 44.dp)
                .clip(shape)
                .background(if (active) colors.accentSoft else colors.panel2)
                .border(1.dp, if (active) colors.accent else colors.border, shape)
                .padding(horizontal = if (wide) 8.dp else 0.dp),
            horizontalArrangement = Arrangement.Center,
            verticalAlignment = Alignment.CenterVertically,
        ) {
            content()
        }
    }
}
