package com.gromi.app.ui.social

import com.gromi.app.ui.workspace.npubOf
import androidx.compose.foundation.ExperimentalFoundationApi
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.combinedClickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.imePadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.safeDrawing
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.sizeIn
import androidx.compose.foundation.layout.windowInsetsPadding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.text.KeyboardActions
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Icon
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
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
import androidx.compose.ui.layout.onGloballyPositioned
import androidx.compose.ui.layout.positionInRoot
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.selected
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import androidx.lifecycle.viewmodel.compose.viewModel
import com.gromi.app.core.Core
import com.gromi.app.i18n.LocalI18n
import com.gromi.app.i18n.t
import com.gromi.app.model.Contact
import com.gromi.app.model.DmRow
import com.gromi.app.model.RelayCount
import com.gromi.app.nav.BackEntry
import com.gromi.app.nav.BackPriority
import com.gromi.app.theme.Gromi
import com.gromi.app.theme.MonoFamily
import com.gromi.app.theme.colorMix
import com.gromi.app.ui.AppViewModel
import com.gromi.app.ui.call.CallPanel
import com.gromi.app.ui.call.CallViewModel
import com.gromi.app.ui.chat.ChatNav
import com.gromi.app.ui.chat.ChatPane
import com.gromi.app.ui.chat.ChatViewModel
import com.gromi.app.ui.components.Avatar
import com.gromi.app.ui.components.CodeField
import com.gromi.app.ui.components.DxIcons
import com.gromi.app.ui.components.FieldShape
import com.gromi.app.ui.components.PressPoint
import com.gromi.app.ui.components.ScreenTitle
import com.gromi.app.ui.components.SegmentedControl
import com.gromi.app.ui.components.trackPress
import com.gromi.app.ui.home.HomeViewModel
import com.gromi.app.ui.workspace.ProfileCardDialog
import com.gromi.app.ui.workspace.pubkeyFromInput
import java.time.ZoneId

private enum class ListView { Chats, Friends }

/**
 * The Messages tab, the same with or without a session: DMs travel over relays. Back leaves the
 * conversation first (`SOCIAL_CHAT`), then the tab (`SCREEN`, in the shell).
 */
@Composable
fun MessagesScreen(home: HomeViewModel, relays: RelayCount, onConversation: (Boolean) -> Unit, modifier: Modifier = Modifier) {
    val core = home.core
    val chatVm: ChatViewModel = viewModel(factory = AppViewModel.Factory)
    val calls: CallViewModel = viewModel(factory = AppViewModel.Factory)
    val selection by core.selection.collectAsStateWithLifecycle()
    val dms by core.dms.collectAsStateWithLifecycle()
    val peerCard by core.dmProfile.collectAsStateWithLifecycle()
    var relayDetail by rememberSaveable { mutableStateOf(false) }
    var peerSheet by rememberSaveable(selection.channelId) { mutableStateOf(false) }
    var menu by remember { mutableStateOf<DmMenuAt?>(null) }
    var origin by remember { mutableStateOf(Offset.Zero) }
    val inChat = home.chat && selection.dmMode && selection.channelId != null

    BackEntry(BackPriority.SOCIAL_CHAT, enabled = inChat) { home.showChat(false) }
    // What is on screen, not what was asked for: a row's tap asks before the core has selected it.
    LaunchedEffect(inChat) { onConversation(inChat) }
    DisposableEffect(Unit) { onDispose { onConversation(false) } }

    Box(modifier.fillMaxSize().onGloballyPositioned { origin = it.positionInRoot() }) {
        BoxWithConstraints(Modifier.fillMaxSize().windowInsetsPadding(WindowInsets.safeDrawing).imePadding()) {
            val callReach = maxHeight * 0.4f
            Column(Modifier.fillMaxSize()) {
                Box(Modifier.weight(1f).fillMaxWidth()) {
                    if (inChat) {
                        val peer = dms.firstOrNull { it.channelId == selection.channelId }
                        ChatPane(
                            chatVm,
                            ChatNav(
                                onBack = { home.showChat(false) },
                                peerAvatar = peer?.avatar,
                                onPeer = { peerSheet = true },
                            ),
                        )
                    } else {
                        MessagesList(
                            core,
                            relays,
                            selected = selection.channelId.takeIf { selection.dmMode },
                            onRelays = { relayDetail = true },
                            onOpen = { home.showChat(true) },
                            onMenu = { menu = it },
                        )
                    }
                }
                Box(Modifier.fillMaxWidth().heightIn(max = callReach).verticalScroll(rememberScrollState())) {
                    CallPanel(calls, embedded = true)
                }
            }
        }
        menu?.let { at -> DmMenu(core, at.channelId, at.at - origin) { menu = null } }
        if (relayDetail) RelaySheet(relays) { relayDetail = false }
        val card = peerCard
        if (peerSheet && inChat && card != null) {
            ProfileCardDialog(
                card,
                onCopy = { home.copy(npubOf(card.pubkey)) },
                onContact = { core.setContact(card.pubkey, !card.isContact) },
                onMessage = {},
                onClose = { peerSheet = false },
                embedded = true,
            )
        }
    }
}

/** Where a row was long-pressed, as `DmMenu::at` keeps the context menu's point. */
internal data class DmMenuAt(val channelId: String, val at: Offset)

/** Relay health, a box that finds a conversation or starts one by key, requests, then chats or contacts. */
@Composable
private fun MessagesList(
    core: Core,
    relays: RelayCount,
    selected: String?,
    onRelays: () -> Unit,
    onOpen: () -> Unit,
    onMenu: (DmMenuAt) -> Unit,
) {
    val colors = Gromi.colors
    val i18n = LocalI18n.current
    var filter by rememberSaveable { mutableStateOf("") }
    var error by rememberSaveable { mutableStateOf<String?>(null) }
    var view by rememberSaveable { mutableStateOf(ListView.Chats) }
    var showRequests by rememberSaveable { mutableStateOf(false) }
    val requests by core.dmRequests.collectAsStateWithLifecycle()
    Column(Modifier.fillMaxSize()) {
        ScreenTitle(t("Messages")) { RelayPill(relays, onRelays, Modifier.padding(end = 4.dp)) }
        Column(
            Modifier.weight(1f).fillMaxWidth().verticalScroll(rememberScrollState()).padding(start = 12.dp, end = 12.dp, bottom = 16.dp),
            verticalArrangement = Arrangement.spacedBy(12.dp),
        ) {
            val start = {
                val typed = filter.trim()
                if (typed.isNotEmpty()) {
                    pubkeyFromInput(typed)
                        .onSuccess { peer ->
                            core.startDm(peer)
                            filter = ""
                            error = null
                            onOpen()
                        }
                        .onFailure { if (looksLikeKey(typed)) error = it.message }
                }
            }
            Column(verticalArrangement = Arrangement.spacedBy(4.dp)) {
                CodeField(
                    filter,
                    {
                        filter = it
                        error = null
                    },
                    placeholder = t("Search, or paste an npub…"),
                    label = t("Search, or paste an npub…"),
                    keyboardOptions = KeyboardOptions(imeAction = ImeAction.Go),
                    keyboardActions = KeyboardActions(onGo = { start() }),
                ) {
                    Icon(DxIcons.Edit, contentDescription = null, tint = colors.textDim, modifier = Modifier.padding(end = 12.dp).size(20.dp))
                }
                error?.let { Text(i18n.message(it), color = colors.danger, fontSize = 12.sp, modifier = Modifier.padding(horizontal = 4.dp)) }
            }
            if (requests > 0 || showRequests) {
                RequestsRow(requests, showRequests) { showRequests = !showRequests }
                if (showRequests) Column { RequestList(core, onOpen) }
            }
            SegmentedControl(
                listOf(ListView.Chats to t("Chats"), ListView.Friends to t("Friends")),
                selected = view,
                onSelect = { view = it },
                modifier = Modifier.fillMaxWidth(),
                fill = true,
            )
            Column {
                when (view) {
                    ListView.Chats -> Chats(core, filter, selected, onOpen, onMenu)
                    ListView.Friends -> Friends(core, filter, onOpen)
                }
            }
        }
    }
}

@Composable
private fun RequestsRow(count: Int, open: Boolean, onClick: () -> Unit) {
    val colors = Gromi.colors
    Row(
        Modifier
            .fillMaxWidth()
            .heightIn(min = 52.dp)
            .clip(FieldShape)
            .background(colorMix(colors.accent, 0.08f, Color.Transparent, 0f))
            .border(1.dp, colorMix(colors.accent, 0.3f, Color.Transparent, 0f), FieldShape)
            .clickable(role = Role.Button, onClick = onClick)
            .padding(horizontal = 10.dp),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(12.dp),
    ) {
        Icon(DxIcons.UserPlus, contentDescription = null, tint = colors.accentStrong, modifier = Modifier.size(21.dp))
        Text(t("Requests"), color = colors.text, fontSize = 14.sp, fontWeight = FontWeight.Medium, modifier = Modifier.weight(1f))
        if (count > 0) CountBadge(count)
        Icon(if (open) DxIcons.ChevronDown else DxIcons.ChevronRight, contentDescription = null, tint = colors.textDim, modifier = Modifier.size(20.dp))
    }
}

@Composable
private fun CountBadge(count: Int) {
    val colors = Gromi.colors
    Box(
        Modifier.sizeIn(minWidth = 22.dp, minHeight = 22.dp).clip(CircleShape).background(colors.accent).padding(horizontal = 6.dp),
        contentAlignment = Alignment.Center,
    ) {
        Text(count.toString(), color = colors.onAccent, fontFamily = MonoFamily, fontSize = 11.sp, lineHeight = 14.sp, fontWeight = FontWeight.Bold)
    }
}

@Composable
private fun EmptyNote(text: String) {
    Text(text, color = Gromi.colors.textDim, fontSize = 13.sp, lineHeight = 20.sp, modifier = Modifier.padding(horizontal = 8.dp, vertical = 12.dp))
}

@Composable
private fun Friends(core: Core, filter: String, onOpen: () -> Unit) {
    val contacts by core.contacts.collectAsStateWithLifecycle()
    val me by core.activeIdentity.collectAsStateWithLifecycle()
    val shown = contacts.filter { it.pubkey != me?.pubkey && (filter.isBlank() || it.name.contains(filter.trim(), ignoreCase = true)) }
    if (shown.isEmpty()) EmptyNote(if (filter.isBlank()) t("No contacts yet.") else t("Nobody by that name."))
    for (contact in shown) {
        key(contact.pubkey) {
            ContactRow(contact) {
                core.startDm(contact.pubkey)
                onOpen()
            }
        }
    }
}

@Composable
private fun ContactRow(contact: Contact, onClick: () -> Unit) {
    Row(
        Modifier
            .fillMaxWidth()
            .heightIn(min = 60.dp)
            .clip(FieldShape)
            .clickable(role = Role.Button, onClick = onClick)
            .padding(horizontal = 8.dp, vertical = 6.dp),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(12.dp),
    ) {
        Avatar(contact.avatar, contact.name, size = 46.dp, key = contact.pubkey, corner = 14.dp)
        Text(contact.name, color = Gromi.colors.text, fontSize = 15.sp, fontWeight = FontWeight.SemiBold, maxLines = 1, overflow = TextOverflow.Ellipsis, modifier = Modifier.weight(1f))
    }
}

@Composable
private fun Chats(core: Core, filter: String, selected: String?, onOpen: () -> Unit, onMenu: (DmMenuAt) -> Unit) {
    val dms by core.dms.collectAsStateWithLifecycle()
    val shown = remember(dms, filter) { byRecency(dms).filter { matchesFilter(it, filter) } }
    val zone = remember { ZoneId.systemDefault() }
    if (shown.isEmpty()) {
        EmptyNote(if (filter.isBlank() || dms.isEmpty()) t("No conversations yet. Paste someone's npub above — no server needed.") else t("Nobody by that name."))
    }
    for (row in shown) {
        key(row.channelId) {
            ConversationRow(
                row,
                active = row.channelId == selected,
                zone = zone,
                onOpen = {
                    core.openDm(row.channelId)
                    onOpen()
                },
                onMenu = { at -> onMenu(DmMenuAt(row.channelId, at)) },
            )
        }
    }
}

/** A conversation: who, the last thing said and when, and how many are unread. */
@OptIn(ExperimentalFoundationApi::class)
@Composable
private fun ConversationRow(row: DmRow, active: Boolean, zone: ZoneId, onOpen: () -> Unit, onMenu: (Offset) -> Unit) {
    val colors = Gromi.colors
    val i18n = LocalI18n.current
    val press = remember { PressPoint() }
    val muted = t("Muted")
    val preview = row.last?.let { last ->
        when (val p = previewOf(last)) {
            is DmPreview.Call -> i18n.t(p.label)
            is DmPreview.Image -> if (p.mine) t("You: {0}", t("📎 image")) else t("📎 image")
            is DmPreview.Text -> {
                val body = when (p.body) {
                    "[Encrypted file]" -> t("File")
                    "[Encrypted image]" -> t("📎 image")
                    else -> p.body
                }
                if (p.mine) t("You: {0}", body) else body
            }
        }
    }
    Row(
        Modifier
            .fillMaxWidth()
            .heightIn(min = 68.dp)
            .clip(FieldShape)
            .background(if (active) colors.panel2 else Color.Transparent)
            .trackPress(press)
            .combinedClickable(
                role = Role.Button,
                onLongClickLabel = if (row.muted) t("Unmute this conversation") else t("Mute this conversation"),
                onLongClick = { press.inRoot()?.let(onMenu) },
                onClick = onOpen,
            )
            .semantics { selected = active }
            .padding(horizontal = 8.dp, vertical = 8.dp),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(12.dp),
    ) {
        Avatar(row.avatar, row.name, size = 46.dp, key = row.peerPubkey, corner = 14.dp)
        Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(2.dp)) {
            Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                Text(
                    row.name,
                    color = colors.text,
                    fontSize = 15.sp,
                    fontWeight = FontWeight.SemiBold,
                    maxLines = 1,
                    overflow = TextOverflow.Ellipsis,
                    modifier = Modifier
                        .weight(1f)
                        .alpha(if (row.muted) 0.6f else 1f)
                        .then(if (row.muted) Modifier.semantics { contentDescription = "${row.name}, $muted" } else Modifier),
                )
                if (row.muted) Icon(DxIcons.BellOff, contentDescription = null, tint = colors.textDim, modifier = Modifier.size(14.dp))
                row.last?.let { Text(clockTime(it.atMillis, zone), color = colors.textDim, fontFamily = MonoFamily, fontSize = 11.sp) }
            }
            Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                Text(
                    preview.orEmpty(),
                    color = if (row.unread > 0) colors.text else colors.textMuted,
                    fontSize = 13.sp,
                    maxLines = 1,
                    overflow = TextOverflow.Ellipsis,
                    modifier = Modifier.weight(1f),
                )
                if (row.unread > 0) CountBadge(row.unread)
            }
        }
    }
}
