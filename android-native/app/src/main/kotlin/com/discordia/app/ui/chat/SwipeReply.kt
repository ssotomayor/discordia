package com.discordia.app.ui.chat

import android.view.HapticFeedbackConstants
import androidx.compose.animation.core.Animatable
import androidx.compose.animation.core.FastOutSlowInEasing
import androidx.compose.animation.core.tween
import androidx.compose.foundation.gestures.awaitEachGesture
import androidx.compose.foundation.gestures.awaitFirstDown
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.input.pointer.PointerType
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.platform.LocalView
import androidx.compose.ui.unit.dp
import kotlin.math.abs
import kotlinx.coroutines.launch

/** `swipe-reply.js`, in dp: where the gesture is decided, where it arms, where it stops following. */
object SwipeReply {
    const val SLOP = 10f
    const val ARM = 56f
    const val LIMIT = 84f
    const val SETTLE_MS = 160

    enum class Decision { Undecided, Track, Abandon }

    /** Vertical is the list's scroll and rightward the pager's page turn: only a leftward pull tracks. */
    fun decide(dx: Float, dy: Float, slop: Float = SLOP): Decision = when {
        abs(dx) < slop && abs(dy) < slop -> Decision.Undecided
        dx > -slop || abs(dy) > abs(dx) -> Decision.Abandon
        else -> Decision.Track
    }

    fun pull(dx: Float): Float = (-dx).coerceIn(0f, LIMIT)

    /** Past the arm point the row follows at a third of the finger's pace. */
    fun shown(pull: Float): Float = if (pull <= ARM) pull else ARM + (pull - ARM) * 0.35f

    fun progress(pull: Float): Float = (pull / ARM).coerceAtMost(1f)

    fun armed(pull: Float): Boolean = pull >= ARM
}

/** The row's offset and the reply glyph's progress while a swipe runs. */
class SwipeState {
    val offset = Animatable(0f)
    val progress = Animatable(0f)
    var armed by mutableStateOf(false)
        internal set
}

/**
 * Swipe a row left to reply, by touch only. Decided at the platform's touch slop when that is
 * nearer than [SwipeReply.SLOP], or the pager and the list would claim the drag first.
 */
@Composable
fun rememberSwipeToReply(state: SwipeState, enabled: Boolean, onReply: () -> Unit): Modifier {
    val reply by rememberUpdatedState(onReply)
    val scope = rememberCoroutineScope()
    val view = LocalView.current
    if (!enabled) return Modifier
    return Modifier.pointerInput(state) {
        val dp = density
        val decideAt = minOf(SwipeReply.SLOP.dp.toPx(), viewConfiguration.touchSlop) / dp
        awaitEachGesture {
            val down = awaitFirstDown(requireUnconsumed = false)
            if (down.type != PointerType.Touch) return@awaitEachGesture
            var decision = SwipeReply.Decision.Undecided
            while (true) {
                val event = awaitPointerEvent()
                val change = event.changes.firstOrNull { it.id == down.id } ?: break
                if (!change.pressed) break
                val dx = (change.position.x - down.position.x) / dp
                val dy = (change.position.y - down.position.y) / dp
                if (decision == SwipeReply.Decision.Undecided) {
                    if (change.isConsumed) break
                    decision = SwipeReply.decide(dx, dy, decideAt)
                    if (decision == SwipeReply.Decision.Abandon) break
                    if (decision == SwipeReply.Decision.Undecided) continue
                }
                change.consume()
                val pull = SwipeReply.pull(dx)
                val armed = SwipeReply.armed(pull)
                if (armed != state.armed) {
                    state.armed = armed
                    if (armed) view.performHapticFeedback(HapticFeedbackConstants.CLOCK_TICK)
                }
                val shown = SwipeReply.shown(pull) * dp
                val progress = SwipeReply.progress(pull)
                scope.launch {
                    state.offset.snapTo(-shown)
                    state.progress.snapTo(progress)
                }
            }
            if (decision != SwipeReply.Decision.Track) return@awaitEachGesture
            val fire = state.armed
            state.armed = false
            scope.launch { state.offset.animateTo(0f, tween(SwipeReply.SETTLE_MS, easing = FastOutSlowInEasing)) }
            scope.launch { state.progress.animateTo(0f, tween(SwipeReply.SETTLE_MS, easing = FastOutSlowInEasing)) }
            if (fire) reply()
        }
    }
}
