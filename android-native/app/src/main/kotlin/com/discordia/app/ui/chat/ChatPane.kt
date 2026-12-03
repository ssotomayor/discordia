package com.discordia.app.ui.chat

import androidx.compose.foundation.background
import androidx.compose.foundation.border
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
import androidx.compose.runtime.rememberUpdatedState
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
import com.discordia.app.ui.tools.ChatToolButtons
import com.discordia.app.ui.tools.ChatToolsPanel
import com.discordia.app.ui.tools.GuildEventsButton
import com.discordia.app.ui.tools.HeaderTool
import com.discordia.app.ui.tools.ResultActions
import com.discordia.app.ui.tools.ToolsViewModel
import com.discordia.app.ui.voice.VoiceViewModel
import kotlinx.coroutines.flow.MutableStateFlow

/** `ChatView` on a phone: header, history, who is typing, composer; the long-press menu over all of it. */
@Composable
fun ChatPane(vm: ChatViewModel, modifier: Modifier = Modifier, media: @Composable () -> Unit = {}) {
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
                key(open.channelId) { Conversation(open, vm, Modifier.weight(1f)) }
            }
        }
    }
}

@Composable
private fun Conversation(window: ChatWindow, vm: ChatViewModel, modifier: Modifier) {
    val colors = Ember.colors
    val i18n = LocalI18n.current
    val viewer: ImageViewerModel = viewModel(factory = AppViewModel.Factory)
    LaunchedEffect(window.channelId) { vm.open(window.channelId) }
    MarkReadWhileShown(window, vm)

    var overlay by remember { mutableStateOf<RowOverlay?>(null) }
    var origin by remember { mutableStateOf(Offset.Zero) }
    var reactAnchor by remember { mutableStateOf<Rect?>(null) }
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
                Header(window, calls) {
                    if (guildId != null) GuildEventsButton(core, guildId) { tools.openEvents(guildId) }
                    if (toolsShown) ChatToolButtons(toolPanel, limits?.canEdit == true) { tools.toggle(window.channelId, it) }
                    HeaderTool(DxIcons.Bookmark, t("Saved messages"), active = false, onClick = tools::openBookmarks)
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
                        modifier = Modifier.padding(start = 16.dp, end = 16.dp, bottom = 4.dp).height(16.dp),
                    )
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
                ChatToolsPanel(tools, window.channelId, guildId, members, customEmoji, limits, results)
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

@Composable
private fun Header(window: ChatWindow, calls: CallViewModel, tools: @Composable RowScope.() -> Unit) {
    val colors = Ember.colors
    Row(
        Modifier
            .fillMaxWidth()
            .height(48.dp)
            .drawBehind { drawRect(colors.border, topLeft = Offset(0f, size.height - 1.dp.toPx())) }
            .padding(start = 14.dp, end = 6.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        HeaderTitle(window, calls)
        tools()
    }
}

/** The name, a DM's call button and badge, and the topic, yielding width to the tools after them. */
@Composable
private fun RowScope.HeaderTitle(window: ChatWindow, calls: CallViewModel) {
    val colors = Ember.colors
    Row(Modifier.weight(1f), verticalAlignment = Alignment.CenterVertically) {
        Text(if (window.isDm) "@" else "#", color = colors.textDim, fontFamily = MonoFamily, fontSize = 16.sp)
        Text(
            window.name,
            color = colors.text,
            fontFamily = DisplayFamily,
            letterSpacing = DisplayTracking,
            fontWeight = FontWeight.Bold,
            fontSize = 16.sp,
            maxLines = 1,
            overflow = TextOverflow.Ellipsis,
            modifier = Modifier.padding(start = 12.dp).weight(1f, fill = false).semantics { heading() },
        )
        if (window.isDm) {
            Box(Modifier.weight(1f))
            window.dmPeer?.let { CallButton(calls, it) }
            val tip = t("End-to-end encrypted and sent over Nostr relays, not through this server. The relays cannot read it and cannot see who sent it. Your conversation follows your key to any server.")
            val badge = RoundedCornerShape(4.dp)
            Text(
                t("🔒 private · relays"),
                color = colors.textDim,
                fontSize = 10.sp,
                maxLines = 1,
                modifier = Modifier
                    .padding(start = 12.dp)
                    .border(1.dp, colors.border, badge)
                    .semantics { contentDescription = tip }
                    .padding(horizontal = 6.dp, vertical = 2.dp),
            )
        }
        window.topic?.let {
            Text(
                it,
                color = colors.textDim,
                fontSize = 12.5.sp,
                maxLines = 1,
                overflow = TextOverflow.Ellipsis,
                modifier = Modifier
                    .weight(1f, fill = false)
                    .padding(start = 12.dp)
                    .drawBehind { drawRect(colors.borderStrong, size = size.copy(width = 1.dp.toPx())) }
                    .padding(start = 12.dp),
            )
        }
    }
}
