package com.discordia.app.ui.chat

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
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
import androidx.compose.ui.layout.onGloballyPositioned
import androidx.compose.ui.layout.positionInRoot
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontStyle
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.lifecycle.Lifecycle
import androidx.lifecycle.compose.LocalLifecycleOwner
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import com.discordia.app.i18n.LocalI18n
import com.discordia.app.i18n.t
import com.discordia.app.model.ChatWindow
import com.discordia.app.nav.BackEntry
import com.discordia.app.nav.BackPriority
import com.discordia.app.theme.DisplayFamily
import com.discordia.app.theme.DisplayTracking
import com.discordia.app.theme.Ember
import com.discordia.app.theme.MonoFamily

/** `ChatView` on a phone: header, history, who is typing, composer; the long-press menu over all of it. */
@Composable
fun ChatPane(vm: ChatViewModel, modifier: Modifier = Modifier) {
    val colors = Ember.colors
    val window by vm.window.collectAsStateWithLifecycle()
    Box(modifier.fillMaxSize().background(colors.bg)) {
        Column(Modifier.fillMaxSize()) {
            MediaSeam()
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

/** Camera and screen previews above the chat (`MobileMedia`) come with the voice phase. */
@Composable
private fun MediaSeam() {
}

@Composable
private fun Conversation(window: ChatWindow, vm: ChatViewModel, modifier: Modifier) {
    val colors = Ember.colors
    val i18n = LocalI18n.current
    LaunchedEffect(window.channelId) { vm.open(window.channelId) }
    MarkReadWhileShown(window, vm)

    var overlay by remember { mutableStateOf<RowOverlay?>(null) }
    var origin by remember { mutableStateOf(Offset.Zero) }
    BackEntry(BackPriority.OVERLAY, enabled = overlay != null) { overlay = null }
    val jumps = remember { JumpRequests() }
    val customEmoji = remember(window.customEmoji) { window.customEmoji.mapTo(HashSet()) { it.shortcode } }
    val actions = remember(vm, jumps) {
        RowActions(
            onLongPress = { row, at, bounds -> overlay = RowOverlay.Menu(row, at - origin, bounds.translate(-origin)) },
            onSwipeReply = vm::swipeReply,
            onReaction = vm::toggleReaction,
            onJump = jumps::jump,
            onLink = vm::openLink,
            onRetry = vm::retry,
            onAuthor = vm::openProfile,
            onEditChange = vm::onEditChange,
            onEditSave = vm::saveEdit,
            onEditCancel = vm::cancelEdit,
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

    Box(modifier.fillMaxWidth().onGloballyPositioned { origin = it.positionInRoot() }) {
        Column(Modifier.fillMaxSize()) {
            Header(window)
            Box(Modifier.weight(1f).fillMaxWidth()) {
                when {
                    window.loading -> HistorySkeleton()
                    window.rows.isEmpty() -> Box(Modifier.fillMaxSize(), contentAlignment = Alignment.Center) {
                        Text(if (window.isDm) t("No messages yet. Say hi 👋") else t("No messages yet."), color = colors.textDim, fontSize = 12.sp)
                    }
                    else -> MessageList(window, vm, overlay?.row?.id, actions, jumps)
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
                        // The reaction picker comes with the emoji picker's step.
                        MenuAction.React -> Unit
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
    }
}

/** `ChatView`'s read effect: a channel open while the app is in front is marked read. */
@Composable
private fun MarkReadWhileShown(window: ChatWindow, vm: ChatViewModel) {
    val lifecycle = LocalLifecycleOwner.current.lifecycle
    val state by lifecycle.currentStateFlow.collectAsState()
    val foreground = state.isAtLeast(Lifecycle.State.RESUMED)
    LaunchedEffect(window.channelId, window.unread, foreground) {
        if (foreground && window.unread && !window.isDm) vm.markRead(window.channelId)
    }
}

@Composable
private fun Header(window: ChatWindow) {
    val colors = Ember.colors
    Row(
        Modifier
            .fillMaxWidth()
            .height(48.dp)
            .drawBehind { drawRect(colors.border, topLeft = Offset(0f, size.height - 1.dp.toPx())) }
            .padding(horizontal = 14.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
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
        window.topic?.let {
            Text(
                it,
                color = colors.textDim,
                fontSize = 12.5.sp,
                maxLines = 1,
                overflow = TextOverflow.Ellipsis,
                modifier = Modifier
                    .padding(start = 12.dp)
                    .drawBehind { drawRect(colors.borderStrong, size = size.copy(width = 1.dp.toPx())) }
                    .padding(start = 12.dp),
            )
        }
    }
}
