package com.discordia.app.ui.chat

import androidx.compose.animation.core.Animatable
import androidx.compose.animation.core.CubicBezierEasing
import androidx.compose.animation.core.RepeatMode
import androidx.compose.animation.core.animateFloat
import androidx.compose.animation.core.infiniteRepeatable
import androidx.compose.animation.core.rememberInfiniteTransition
import androidx.compose.animation.core.tween
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.gestures.scrollBy
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.LazyListState
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.runtime.snapshotFlow
import androidx.compose.runtime.withFrameNanos
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.em
import androidx.compose.ui.unit.sp
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import com.discordia.app.i18n.Language
import com.discordia.app.i18n.LocalI18n
import com.discordia.app.i18n.t
import com.discordia.app.model.ChatWindow
import com.discordia.app.theme.Ember
import com.discordia.app.ui.tools.CommandNoteCard
import java.time.LocalDate
import java.time.ZoneId
import kotlinx.coroutines.launch

/**
 * Newest first in a reversed list, so the bottom holds still as rows grow and older pages land
 * above unseen; `ScrollLogic.kt` holds `SCROLL_JS`'s opening and following rules.
 */
@Composable
fun MessageList(
    window: ChatWindow,
    vm: ChatViewModel,
    activeRow: String?,
    actions: RowActions,
    modifier: Modifier = Modifier,
) {
    val zone = remember { ZoneId.systemDefault() }
    val i18n = LocalI18n.current
    val customEmoji = remember(window.customEmoji) { window.customEmoji.mapTo(HashSet()) { it.shortcode } }
    val places = remember(window.rows, zone) { placeRows(window.rows, zone).asReversed() }
    val keys = remember(places) { places.map { it.row.id } }
    val list = rememberLazyListState()
    val scope = rememberCoroutineScope()
    var following by rememberSaveable { mutableStateOf(true) }
    var placed by rememberSaveable { mutableStateOf(false) }
    val ours = remember { ScrollFlag() }
    val flash = remember { Animatable(0f) }
    var flashId by remember { mutableStateOf<String?>(null) }
    val notesFlow = remember(window.channelId) { vm.commandNotes(window.channelId) }
    val notes by notesFlow.collectAsStateWithLifecycle()
    val jumpFlow = remember(window.channelId) { vm.messageJump(window.channelId) }
    val pendingJump by jumpFlow.collectAsStateWithLifecycle()
    val jump = pendingJump?.takeIf { !it.loading }?.messageId?.takeIf { it in keys }

    LaunchedEffect(keys.isNotEmpty()) {
        if (placed || keys.isEmpty()) return@LaunchedEffect
        placed = true
        ours.scroll {
            when (val open = opening(keys, window.firstUnreadId, vm.kept(window.channelId))) {
                Opening.Bottom -> list.scrollToItem(0)
                is Opening.Kept -> list.scrollToItem(open.index + notes.size, open.offset)
                is Opening.Unread -> {
                    val at = open.index + notes.size
                    list.scrollToItem(at)
                    withFrameNanos { }
                    val height = list.layoutInfo.visibleItemsInfo.firstOrNull { it.index == at }?.size ?: 0
                    list.scrollBy(-unreadLift(list.layoutInfo.viewportSize.height, height).toFloat())
                }
            }
        }
        following = !list.canScrollBackward
    }
    LaunchedEffect(list) {
        snapshotFlow { !list.canScrollBackward to list.isScrollInProgress }.collect { (atBottom, scrolling) ->
            following = stillFollowing(following, atBottom, personScrolling = scrolling && !ours.active)
        }
    }
    val newest = keys.firstOrNull()
    LaunchedEffect(newest) {
        if (placed && following && newest != null) ours.scroll { list.scrollToItem(0) }
    }
    val seenFollow = rememberSaveable { mutableIntStateOf(vm.followRequests) }
    LaunchedEffect(vm.followRequests) {
        if (vm.followRequests == seenFollow.intValue) return@LaunchedEffect
        seenFollow.intValue = vm.followRequests
        following = true
        ours.scroll { list.scrollToItem(0) }
    }
    LaunchedEffect(notes.size) {
        if (placed && following && notes.isNotEmpty()) ours.scroll { list.scrollToItem(0) }
    }
    LaunchedEffect(jump, placed) {
        val target = jump ?: return@LaunchedEffect
        if (!placed) return@LaunchedEffect
        // Private answers sit below the newest row, so a row's place in the list is after them.
        val index = keys.indexOf(target).let { if (it < 0) it else it + notes.size }
        // Its own scope: clearing the jump changes this effect's key, which would cancel the glow.
        if (index >= 0) {
            scope.launch {
                ours.scroll { centre(list, index) }
                flashId = target
                flash.snapTo(1f)
                flash.animateTo(0f, tween(JUMP_FLASH_MILLIS, easing = CSS_EASE_OUT))
            }
        }
        vm.jumpDone()
    }
    DisposableEffect(window.channelId) {
        onDispose {
            val key = list.layoutInfo.visibleItemsInfo.firstOrNull()?.key as? String
            vm.keep(window.channelId, if (following || key == null) null else ScrollAnchor(key, list.firstVisibleItemScrollOffset))
        }
    }

    val today = LocalDate.now(zone)
    val english = i18n.language == Language.English
    LazyColumn(
        state = list,
        reverseLayout = true,
        modifier = modifier.fillMaxSize(),
        contentPadding = PaddingValues(vertical = 16.dp),
    ) {
        items(notes.asReversed(), key = { "note:" + it.invocationId }, contentType = { "note" }) { note ->
            CommandNoteCard(note) { vm.dismissNote(note.invocationId) }
        }
        items(places, key = { it.row.id }, contentType = { "row" }) { place ->
            MessageItem(
                place = place,
                unreadHere = place.row.id == window.firstUnreadId,
                day = place.day?.let { dayLabel(it, today, english, i18n) },
                customEmoji = customEmoji,
                editText = vm.editing?.takeIf { it.messageId == place.row.id }?.text,
                highlighted = activeRow == place.row.id,
                flash = flash.takeIf { flashId == place.row.id },
                zone = zone,
                actions = actions,
            )
        }
        if (window.hasOlder) {
            item(key = OLDER_KEY, contentType = OLDER_KEY) {
                LoadEarlier(window.loadingOlder) { vm.loadOlder(window.channelId) }
            }
        }
    }
}

private const val OLDER_KEY = "older"

/** CSS `ease-out`, which `JUMP_JS` animates with. */
private val CSS_EASE_OUT = CubicBezierEasing(0f, 0f, 0.58f, 1f)

/** Set while a scroll is ours, so it never reads as the reader leaving the bottom. */
private class ScrollFlag {
    var active = false
        private set

    suspend fun scroll(block: suspend () -> Unit) {
        active = true
        try {
            block()
        } finally {
            active = false
        }
    }
}

/** `JUMP_JS`: `scrollIntoView({ block: 'center' })`. */
private suspend fun centre(list: LazyListState, index: Int) {
    list.scrollToItem(index)
    withFrameNanos { }
    val height = list.layoutInfo.visibleItemsInfo.firstOrNull { it.index == index }?.size ?: 0
    val lift = (list.layoutInfo.viewportSize.height - height) / 2
    if (lift > 0) list.scrollBy(-lift.toFloat())
}

@Composable
private fun LoadEarlier(loading: Boolean, onClick: () -> Unit) {
    val colors = Ember.colors
    val shape = RoundedCornerShape(4.dp)
    Box(Modifier.fillMaxWidth().padding(bottom = 12.dp), contentAlignment = Alignment.Center) {
        Box(
            Modifier
                .heightIn(min = 36.dp)
                .clip(shape)
                .border(1.dp, colors.border, shape)
                .clickable(enabled = !loading, role = Role.Button, onClick = onClick)
                .graphicsLayer { alpha = if (loading) 0.6f else 1f }
                .padding(horizontal = 12.dp, vertical = 4.dp),
            contentAlignment = Alignment.Center,
        ) {
            Text(
                (if (loading) t("Loading earlier messages…") else t("Load earlier messages")).uppercase(),
                color = colors.textMuted,
                fontSize = 11.sp,
                letterSpacing = 0.05.em,
            )
        }
    }
}

/** `SKELETON_ROWS`: name and body widths, so the rows do not read as a table. */
private val SKELETON_ROWS = listOf(0.22f to 0.64f, 0.16f to 0.82f, 0.28f to 0.46f, 0.18f to 0.72f, 0.24f to 0.58f, 0.14f to 0.38f)

/** `HistorySkeleton`: rows settled at the bottom, pulsing, fading in after a beat. */
@Composable
fun HistorySkeleton(modifier: Modifier = Modifier) {
    val colors = Ember.colors
    val label = t("Loading messages…")
    val pulse = rememberInfiniteTransition(label = "skeleton")
    val alpha by pulse.animateFloat(
        initialValue = 0.45f,
        targetValue = 0.9f,
        animationSpec = infiniteRepeatable(tween(700), RepeatMode.Reverse),
        label = "pulse",
    )
    val entrance = remember { Animatable(0f) }
    LaunchedEffect(Unit) { entrance.animateTo(1f, tween(200, delayMillis = 150)) }
    Column(
        modifier
            .fillMaxSize()
            .graphicsLayer { this.alpha = entrance.value }
            .semantics { contentDescription = label }
            .padding(16.dp),
        verticalArrangement = Arrangement.spacedBy(18.dp, Alignment.Bottom),
    ) {
        for ((name, body) in SKELETON_ROWS) {
            Row(horizontalArrangement = Arrangement.spacedBy(12.dp)) {
                Box(Modifier.size(36.dp).graphicsLayer { this.alpha = alpha }.clip(CircleShape).background(colors.borderStrong))
                Column(Modifier.weight(1f).padding(top = 4.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
                    Bar(name, alpha)
                    Bar(body, alpha)
                }
            }
        }
    }
}

@Composable
private fun Bar(fraction: Float, alpha: Float) {
    Box(
        Modifier
            .fillMaxWidth(fraction)
            .height(10.dp)
            .graphicsLayer { this.alpha = alpha }
            .clip(RoundedCornerShape(6.dp))
            .background(Ember.colors.borderStrong),
    )
}
