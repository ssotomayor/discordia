package com.discordia.app.ui.chat

import androidx.compose.foundation.layout.Arrangement
import com.discordia.app.ui.tools.ToolPanel
import com.discordia.app.ui.components.TouchTarget
import com.discordia.app.ui.components.SectionLabel
import com.discordia.app.ui.components.RowChevron
import com.discordia.app.ui.components.IconAction
import com.discordia.app.ui.components.GroupedRow
import com.discordia.app.ui.components.BottomSheet
import com.discordia.app.ui.components.Avatar
import androidx.compose.ui.unit.em
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.draw.clip
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.material3.Icon
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.clickable
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxScope
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.RowScope
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.key
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Rect
import androidx.compose.ui.layout.Layout
import androidx.compose.ui.layout.onGloballyPositioned
import androidx.compose.ui.layout.positionInRoot
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontStyle
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.IntOffset
import androidx.compose.ui.unit.IntSize
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.lifecycle.Lifecycle
import androidx.lifecycle.compose.LocalLifecycleOwner
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import androidx.lifecycle.viewmodel.compose.viewModel
import com.discordia.app.i18n.LocalI18n
import com.discordia.app.i18n.t
import com.discordia.app.model.ChatWindow
import com.discordia.app.model.FileLimits
import com.discordia.app.model.UnicodeEmoji
import com.discordia.app.nav.BackEntry
import com.discordia.app.nav.BackPriority
import com.discordia.app.theme.DisplayFamily
import com.discordia.app.theme.DisplayTracking
import com.discordia.app.theme.Ember
import com.discordia.app.theme.MonoFamily
import com.discordia.app.ui.AppViewModel
import com.discordia.app.ui.call.CallButton
import com.discordia.app.ui.call.CallViewModel
import com.discordia.app.ui.components.DxIcons
import com.discordia.app.ui.tools.ChatToolsPanel
import com.discordia.app.ui.tools.GuildEventsButton
import com.discordia.app.ui.tools.ResultActions
import com.discordia.app.ui.tools.ToolsViewModel
import com.discordia.app.ui.voice.VoiceViewModel
import kotlinx.coroutines.flow.MutableStateFlow

/** Where a conversation's header leads: back to the list it came from, and what belongs to its place. */
class ChatNav(
    val onBack: () -> Unit,
    /** The guild's name, under a channel's. */
    val place: String? = null,
    /** A channel's member list. */
    val onMembers: (() -> Unit)? = null,
    /** A DM's other person: their picture, and their profile on a tap. */
    val peerAvatar: String? = null,
    val onPeer: (() -> Unit)? = null,
    /** The guild's Files & retention page, for whoever may set its limits. */
    val onFiles: (() -> Unit)? = null,
)

/** `ChatView` on a phone: header, history, who is typing, composer; the long-press menu over all of it. */
@Composable
fun ChatPane(vm: ChatViewModel, nav: ChatNav, modifier: Modifier = Modifier, media: @Composable () -> Unit = {}) {
    val colors = Ember.colors
    val window by vm.window.collectAsStateWithLifecycle()
    Box(modifier.fillMaxSize().background(colors.bg)) {
        Column(Modifier.fillMaxSize()) {
            media()
            val open = window
            if (open == null) {
                Box(Modifier.weight(1f).fillMaxWidth(), contentAlignment = Alignment.Center) {
                    Text(t("Pick a conversation"), color = colors.textDim, fontSize = 13.sp)
                }
            } else {
                key(open.channelId) { Conversation(open, vm, nav, Modifier.weight(1f)) }
            }
        }
    }
}

@Composable
private fun Conversation(window: ChatWindow, vm: ChatViewModel, nav: ChatNav, modifier: Modifier) {
    val colors = Ember.colors
    val i18n = LocalI18n.current
    val viewer: ImageViewerModel = viewModel(factory = AppViewModel.Factory)
    LaunchedEffect(window.channelId) { vm.open(window.channelId) }
    MarkReadWhileShown(window, vm)

    var overlay by remember { mutableStateOf<RowOverlay?>(null) }
    var origin by remember { mutableStateOf(Offset.Zero) }
    var reactAnchor by remember { mutableStateOf<Rect?>(null) }
    var sheet by rememberSaveable { mutableStateOf(false) }
    BackEntry(BackPriority.OVERLAY, enabled = overlay != null) { overlay = null }
    BackEntry(BackPriority.OVERLAY, enabled = vm.panel != null) { vm.showPanel(null) }
    BackEntry(BackPriority.OVERLAY, enabled = vm.reacting != null) { vm.closeReactions() }
    val tools: ToolsViewModel = viewModel(factory = AppViewModel.Factory)
    val core = tools.core
    val selection by core.selection.collectAsStateWithLifecycle()
    val members by core.members.collectAsStateWithLifecycle()
    val guildId = selection.guildId.takeIf { !window.isDm }
    val noLimits = remember { MutableStateFlow<FileLimits?>(null) }
    val limits by remember(guildId) { guildId?.let(core::fileLimits) ?: noLimits }.collectAsStateWithLifecycle()
    val toolsShown = !window.isDm && window.stickers
    if (toolsShown) LaunchedEffect(window.channelId) { core.openChatTools(window.channelId) }
    val toolPanel = tools.panel?.takeIf { toolsShown && tools.panelChannel == window.channelId }
    BackEntry(BackPriority.OVERLAY, enabled = toolPanel != null) { tools.closePanel() }
    val customEmoji = remember(window.customEmoji) { window.customEmoji.mapTo(HashSet()) { it.shortcode } }
    val pictures = remember(window.customEmoji) { window.customEmoji.associate { it.shortcode to it.media } }
    val recent by vm.recentEmoji.collectAsStateWithLifecycle()
    val unicode = remember(vm) { vm.unicodeEmoji() }
    val saving = remember(vm) { EmojiSaving(vm::saveEmoji, vm::removeSavedEmoji) }
    val calls: CallViewModel = viewModel(factory = AppViewModel.Factory)
    val voice: VoiceViewModel = viewModel(factory = AppViewModel.Factory)
    val actions = remember(vm, viewer, calls, voice) {
        RowActions(
            onLongPress = { row, at, bounds -> overlay = RowOverlay.Menu(row, at - origin, bounds.translate(-origin)) },
            onSwipeReply = vm::swipeReply,
            onReaction = vm::toggleReaction,
            onJump = vm::jumpToQuoted,
            onLink = vm::openLink,
            onRetry = vm::retry,
            onAuthor = vm::openProfile,
            onEditChange = vm::onEditChange,
            onEditSave = vm::saveEdit,
            onEditCancel = vm::cancelEdit,
            onImage = { viewer.open(ViewerTarget.Media(it.media)) },
            onDownload = vm::download,
            onDirectFile = vm::acceptDirectFile,
            directFileComplete = vm::directFileComplete,
            directFileBusy = { vm.liveTransfer },
            downloadOf = { vm.downloads[it] },
            onDmImage = { viewer.open(ViewerTarget.Dm(it.id)) },
            onDmImageAction = vm::retryDmImage,
            onDmImageCancel = vm::cancelDmImage,
            onDmImageWatch = vm::watchDmImage,
            onViewOnce = { row -> vm.openViewOnce(row) { bytes -> viewer.open(ViewerTarget.Held(bytes)) } },
            viewOnceOpening = { it in vm.viewOnce.opening },
            callBack = { window.dmPeer?.let { CallButton(calls, it, redial = true) } },
            voiceInvite = { row -> VoiceInviteRowCard(voice, row) },
            onVote = vm::vote,
            onEndPoll = vm::endPoll,
        )
    }
    val results = remember(vm, tools) {
        ResultActions(
            onJump = tools::jumpToResult,
            onLongPress = { row, at, bounds -> overlay = RowOverlay.Menu(row, at - origin, bounds.translate(-origin)) },
            onLink = vm::openLink,
        )
    }

    val draft = vm.draft
    val caret = draft.selection.min.coerceIn(0, draft.text.length)
    var dismissedAt by remember { mutableStateOf<String?>(null) }
    val token = completionToken(draft.text.substring(0, caret))?.takeIf { dismissedAt != draft.text }
    val suggestions = remember(token, window.customEmoji) {
        token?.let { suggestionsFor(it, { vm.mentionCandidates(window.channelId) }, window.customEmoji, vm::unicodeEmoji) }.orEmpty()
    }
    var selected by remember(token) { mutableIntStateOf(0) }
    val pick: (Int) -> Unit = { index -> suggestions.getOrNull(index)?.let(vm::pick) }
    val reactingRow = vm.reacting?.let { id -> window.rows.firstOrNull { it.id == id } }

    CompositionLocalProvider(LocalEmojiPictures provides pictures) {
        Box(modifier.fillMaxWidth().onGloballyPositioned { origin = it.positionInRoot() }) {
            Column(Modifier.fillMaxSize()) {
                Header(window, nav) {
                    if (window.isDm) {
                        window.dmPeer?.let { CallButton(calls, it) }
                        IconAction(DxIcons.Bookmark, t("Saved messages"), tools::openBookmarks, iconSize = 22.dp)
                    } else {
                        if (guildId != null) GuildEventsButton(core, guildId) { tools.openEvents(guildId) }
                        if (toolsShown) {
                            IconAction(DxIcons.Search, t("Search messages"), { tools.toggle(window.channelId, ToolPanel.Search) }, iconSize = 22.dp)
                        }
                        nav.onMembers?.let { IconAction(DxIcons.Users, t("Members"), it, iconSize = 22.dp) }
                        IconAction(DxIcons.MoreVertical, t("More"), { sheet = true }, iconSize = 22.dp)
                    }
                }
                Box(Modifier.weight(1f).fillMaxWidth()) {
                    when {
                        window.loading -> HistorySkeleton()
                        window.rows.isEmpty() -> Box(Modifier.fillMaxSize(), contentAlignment = Alignment.Center) {
                            Text(if (window.isDm) t("No messages yet. Say hi 👋") else t("No messages yet."), color = colors.textDim, fontSize = 12.sp)
                        }
                        else -> MessageList(window, vm, overlay?.row?.id ?: reactingRow?.id, actions)
                    }
                    if (token != null && suggestions.isNotEmpty()) {
                        SuggestionList(
                            token,
                            suggestions,
                            selected.coerceIn(0, suggestions.lastIndex),
                            customEmoji,
                            onPick = pick,
                            modifier = Modifier.align(Alignment.BottomCenter),
                        )
                    }
                    ComposerPanelHost(window, vm, recent, unicode, saving) {
                        vm.showPanel(null)
                        tools.openPoll(window.channelId)
                    }
                }
                typingLabel(window.typing, i18n)?.let {
                    Text(
                        it,
                        color = colors.textDim,
                        fontSize = 11.sp,
                        fontStyle = FontStyle.Italic,
                        maxLines = 1,
                        overflow = TextOverflow.Ellipsis,
                        modifier = Modifier.padding(start = 16.dp, end = 16.dp, bottom = 4.dp).heightIn(min = 16.dp),
                    )
                }
                if (window.isDm && vm.liveTransfer) {
                    androidx.compose.material3.TextButton(onClick = vm::cancelDirectFile) {
                        Text(t("Direct file transfer") + " · " + t("Cancel"))
                    }
                }
                Composer(
                    window = window,
                    draft = draft,
                    reply = vm.reply?.takeIf { it.channelId == window.channelId },
                    error = vm.sendError,
                    focusRequests = vm.focusRequests,
                    suggesting = token != null && suggestions.isNotEmpty(),
                    chipCodes = customEmoji,
                    attach = vm.attach,
                    panel = vm.panel,
                    onDraft = {
                        dismissedAt = null
                        vm.onDraftChange(window.channelId, it, customEmoji)
                    },
                    onSend = { vm.submit(window.channelId) },
                    onPick = { pick(selected) },
                    onMove = { down ->
                        val n = suggestions.size
                        if (n > 0) {
                            selected = if (down) (selected + 1) % n else (selected + n - 1) % n
                        }
                    },
                    onDismissSuggestions = { dismissedAt = draft.text },
                    onFormat = vm::format,
                    onCancelReply = vm::cancelReply,
                    attachActions = AttachActions(
                        onPanel = vm::togglePanel,
                        onRemove = vm::removeAttachment,
                        onViewOnce = vm::toggleViewOnce,
                        onEnlarge = { viewer.open(ViewerTarget.Local(it.path)) },
                        onPasteImage = { vm.pasteImage(window.channelId) },
                    ),
                )
            }
            if (toolPanel != null) {
                ChatToolsPanel(tools, window.channelId, window.name, members, customEmoji, results)
            }
            if (sheet) {
                ChatSheet(
                    window,
                    onPins = if (toolsShown) {
                        {
                            sheet = false
                            tools.toggle(window.channelId, ToolPanel.Pins)
                        }
                    } else {
                        null
                    },
                    onSaved = {
                        sheet = false
                        tools.openBookmarks()
                    },
                    onFiles = nav.onFiles?.takeIf { limits?.canEdit == true }?.let { open ->
                        {
                            sheet = false
                            open()
                        }
                    },
                    onClose = { sheet = false },
                )
            }
            when (val shown = overlay) {
                null -> Unit
                is RowOverlay.Menu -> {
                    OverlayScrim { overlay = null }
                    MessageMenu(
                        shown,
                        window.quickReactions,
                        customEmoji,
                        onReact = { emoji ->
                            overlay = null
                            vm.reactPicked(shown.row, emoji)
                        },
                    ) { action ->
                        overlay = null
                        when (action) {
                            // On a phone the composer is not focused for a reply from the menu (`composer_focus_key`).
                            MenuAction.Reply -> vm.startReply(shown.row)
                            MenuAction.React -> {
                                reactAnchor = shown.rowBounds
                                vm.openReactions(shown.row)
                            }
                            MenuAction.CopyMessage -> vm.copy(shown.row)
                            MenuAction.Edit -> vm.startEdit(shown.row)
                            MenuAction.Bookmark -> vm.bookmark(shown.row)
                            MenuAction.Pin -> vm.pin(shown.row)
                            MenuAction.Delete -> {
                                overlay = RowOverlay.ConfirmDelete(shown.row, shown.rowBounds)
                            }
                        }
                    }
                }
                is RowOverlay.ConfirmDelete -> {
                    OverlayScrim { overlay = null }
                    DeleteConfirm(shown, onYes = {
                        overlay = null
                        vm.delete(shown.row)
                    }, onNo = { overlay = null })
                }
            }
            if (reactingRow != null) {
                OverlayScrim { vm.closeReactions() }
                ReactionPicker(reactAnchor, window, recent, unicode, saving, onClose = vm::closeReactions) { emoji ->
                    vm.closeReactions()
                    vm.reactPicked(reactingRow, emoji)
                }
            }
        }
    }
}

/**
 * The composer's popovers, over the bottom of the history as they sit above the composer: the
 * emoji, GIF and sticker panels at the right, the attach menu over its button at the left.
 */
@Composable
private fun BoxScope.ComposerPanelHost(
    window: ChatWindow,
    vm: ChatViewModel,
    recent: List<String>,
    unicode: List<UnicodeEmoji>,
    saving: EmojiSaving,
    onPoll: () -> Unit,
) {
    val panel = vm.panel ?: return
    val shelf by vm.stickers.collectAsStateWithLifecycle()
    val close = { vm.showPanel(null) }
    OverlayScrim(onDismiss = close)
    val right = Modifier.align(Alignment.BottomEnd).padding(end = 12.dp, bottom = 8.dp)
    when (panel) {
        ComposerPanel.Emoji -> EmojiPicker(
            custom = window.customEmoji,
            recent = recent,
            unicode = unicode,
            isDm = window.isDm,
            saving = saving,
            onPick = vm::pickEmoji,
            onEscape = close,
            modifier = right,
        )
        ComposerPanel.Gifs -> if (window.gifs) {
            GifPicker(vm::searchGifs, onPick = { vm.sendGif(window.channelId, it) }, onClose = close, modifier = right)
        }
        ComposerPanel.Stickers -> if (window.stickers) {
            StickerPicker(
                shelf,
                vm.stickerDraft,
                StickerActions(
                    onSend = { vm.sendSticker(window.channelId, it) },
                    onDelete = vm::deleteSticker,
                    onPickImage = vm::pickStickerImage,
                    onName = vm::nameSticker,
                    onCreate = vm::createSticker,
                ),
                onClose = close,
                modifier = right,
            )
        }
        ComposerPanel.Attach -> AttachMenu(
            files = window.files,
            poll = window.polls,
            onImage = { vm.pickImage(window.channelId) },
            onFile = { vm.pickFile(window.channelId) },
            onDirectFile = if (window.isDm && !vm.liveTransfer) ({ vm.sendDirectFile(window.channelId) }) else null,
            onPoll = onPoll,
            modifier = Modifier.align(Alignment.BottomStart).padding(start = 12.dp, bottom = 8.dp),
        )
    }
}

/** `ReactionPicker`: the full picker where the hover bar's ☺ would be, above the row when it fits. */
@Composable
private fun ReactionPicker(
    rowBounds: Rect?,
    window: ChatWindow,
    recent: List<String>,
    unicode: List<UnicodeEmoji>,
    saving: EmojiSaving,
    onClose: () -> Unit,
    onPick: (String) -> Unit,
) {
    val density = LocalDensity.current
    val anchor = rowBounds?.let {
        with(density) { Rect(it.right - 44.dp.toPx(), it.top - 12.dp.toPx(), it.right - 16.dp.toPx(), it.top + 16.dp.toPx()) }
    }
    val margin = with(density) { 8.dp.roundToPx() }
    val gap = with(density) { 6.dp.roundToPx() }
    Layout(
        content = {
            EmojiPicker(
                custom = window.customEmoji,
                recent = recent,
                unicode = unicode,
                isDm = window.isDm,
                saving = saving,
                onPick = { pick -> recentKey(pick)?.let(onPick) },
                onEscape = onClose,
            )
        },
        modifier = Modifier.fillMaxSize(),
    ) { measurables, constraints ->
        val bounds = IntSize(constraints.maxWidth, constraints.maxHeight)
        val placeable = measurables.firstOrNull()?.measure(constraints.copy(minWidth = 0, minHeight = 0))
        layout(bounds.width, bounds.height) {
            placeable?.let {
                val size = IntSize(it.width, it.height)
                val at = if (anchor != null) {
                    popoverOrigin(anchor, size, bounds, margin, gap)
                } else {
                    IntOffset(bounds.width - size.width - margin, bounds.height - size.height - margin)
                }
                it.place(at)
            }
        }
    }
}

/**
 * `ChatView`'s read effect: a channel open while the app is in front is marked read. A DM is the
 * core's to read (`use_dm_pane`): it is told the pane is on screen and checks the foreground itself.
 */
@Composable
private fun MarkReadWhileShown(window: ChatWindow, vm: ChatViewModel) {
    val lifecycle = LocalLifecycleOwner.current.lifecycle
    val state by lifecycle.currentStateFlow.collectAsState()
    val foreground = state.isAtLeast(Lifecycle.State.RESUMED)
    if (window.isDm) {
        DisposableEffect(window.channelId) {
            vm.setDmPaneOpen(true)
            onDispose { vm.setDmPaneOpen(false) }
        }
        return
    }
    LaunchedEffect(window.channelId, window.unread, foreground) {
        if (foreground && window.unread) vm.markRead(window.channelId)
    }
}

/** A channel: back, its name over the guild's, then its tools. A DM: back, the person, then Call and Saved. */
@Composable
private fun Header(window: ChatWindow, nav: ChatNav, tools: @Composable RowScope.() -> Unit) {
    val colors = Ember.colors
    Row(
        Modifier
            .fillMaxWidth()
            .heightIn(min = 58.dp)
            .drawBehind { drawRect(colors.edge, topLeft = Offset(0f, size.height - 1.dp.toPx())) }
            .padding(horizontal = 2.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        IconAction(DxIcons.ArrowLeft, t("Back"), nav.onBack, tint = colors.text, iconSize = 24.dp)
        if (window.isDm) DmTitle(window, nav) else ChannelTitle(window, nav.place)
        tools()
    }
}

@Composable
private fun RowScope.ChannelTitle(window: ChatWindow, place: String?) {
    val colors = Ember.colors
    Column(Modifier.weight(1f).padding(vertical = 6.dp)) {
        Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(3.dp)) {
            Text("#", color = colors.textDim, fontSize = 17.sp, fontWeight = FontWeight.Medium)
            Text(
                window.name,
                color = colors.text,
                fontFamily = DisplayFamily,
                letterSpacing = DisplayTracking,
                fontWeight = FontWeight.Bold,
                fontSize = 17.sp,
                maxLines = 1,
                overflow = TextOverflow.Ellipsis,
                modifier = Modifier.semantics { heading() },
            )
        }
        if (place != null) {
            Text(
                place.uppercase(),
                color = colors.textDim,
                fontFamily = MonoFamily,
                fontSize = 10.sp,
                lineHeight = 13.sp,
                fontWeight = FontWeight.Medium,
                letterSpacing = 0.04.em,
                maxLines = 1,
                overflow = TextOverflow.Ellipsis,
            )
        }
    }
}

/** The person, whose name opens their profile, over what carries the conversation. */
@Composable
private fun RowScope.DmTitle(window: ChatWindow, nav: ChatNav) {
    val colors = Ember.colors
    val tip = t("End-to-end encrypted and sent over Nostr relays, not through this server. The relays cannot read it and cannot see who sent it. Your conversation follows your key to any server.")
    val open = nav.onPeer
    Row(
        Modifier
            .weight(1f)
            .heightIn(min = TouchTarget)
            .clip(RoundedCornerShape(12.dp))
            .then(if (open != null) Modifier.clickable(role = Role.Button, onClickLabel = t("Click to view profile"), onClick = open) else Modifier)
            .padding(horizontal = 4.dp, vertical = 4.dp),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(10.dp),
    ) {
        Avatar(nav.peerAvatar, window.name, size = 36.dp, fontSize = 14f, corner = 10.dp)
        Column(Modifier.weight(1f)) {
            Text(
                window.name,
                color = colors.text,
                fontFamily = DisplayFamily,
                letterSpacing = DisplayTracking,
                fontWeight = FontWeight.Bold,
                fontSize = 16.sp,
                maxLines = 1,
                overflow = TextOverflow.Ellipsis,
                modifier = Modifier.semantics { heading() },
            )
            Row(
                Modifier.semantics(mergeDescendants = true) { contentDescription = tip },
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.spacedBy(4.dp),
            ) {
                Icon(DxIcons.Lock, contentDescription = null, tint = colors.up, modifier = Modifier.size(11.dp))
                Text(
                    t("End-to-end encrypted · via relays"),
                    color = colors.textDim,
                    fontSize = 11.sp,
                    lineHeight = 14.sp,
                    maxLines = 1,
                    overflow = TextOverflow.Ellipsis,
                )
            }
        }
    }
}

/** The channel's ⋮: what the header no longer has room for. */
@Composable
private fun ChatSheet(window: ChatWindow, onPins: (() -> Unit)?, onSaved: () -> Unit, onFiles: (() -> Unit)?, onClose: () -> Unit) {
    val colors = Ember.colors
    BottomSheet(onDismiss = onClose) {
        Column(Modifier.padding(start = 20.dp, end = 20.dp, top = 6.dp, bottom = 10.dp), verticalArrangement = Arrangement.spacedBy(4.dp)) {
            Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(4.dp)) {
                Text("#", color = colors.textDim, fontSize = 17.sp, fontWeight = FontWeight.Medium)
                Text(
                    window.name,
                    color = colors.text,
                    fontFamily = DisplayFamily,
                    letterSpacing = DisplayTracking,
                    fontWeight = FontWeight.Bold,
                    fontSize = 18.sp,
                    modifier = Modifier.semantics { heading() },
                )
            }
            window.topic?.let { Text(it, color = colors.textMuted, fontSize = 13.sp, lineHeight = 19.sp) }
        }
        Column(Modifier.padding(start = 6.dp, end = 6.dp, bottom = 6.dp)) {
            if (onPins != null) GroupedRow(t("Pinned messages"), icon = DxIcons.Pin, minHeight = 60.dp, onClick = onPins)
            GroupedRow(t("Saved messages"), icon = DxIcons.Bookmark, subtitle = t("Yours, from any channel"), minHeight = 60.dp, onClick = onSaved)
            if (onFiles != null) {
                Box(Modifier.padding(horizontal = 14.dp, vertical = 4.dp).fillMaxWidth().height(1.dp).background(colors.edge))
                SectionLabel(t("Guild settings"), Modifier.padding(start = 14.dp, end = 14.dp, top = 8.dp, bottom = 2.dp))
                GroupedRow(
                    t("Files & retention"),
                    icon = DxIcons.Folder,
                    subtitle = t("Upload sizes, how long things are kept"),
                    minHeight = 60.dp,
                    onClick = onFiles,
                ) { RowChevron() }
            }
        }
    }
}
