package com.discordia.app.ui.components

import androidx.compose.animation.core.Animatable
import androidx.compose.animation.core.tween
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.gestures.Orientation
import androidx.compose.foundation.gestures.draggable
import androidx.compose.foundation.gestures.rememberDraggableState
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.WindowInsetsSides
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.imePadding
import androidx.compose.foundation.layout.navigationBars
import androidx.compose.foundation.layout.only
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.safeDrawing
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.layout.windowInsetsPadding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.paneTitle
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.discordia.app.nav.BackEntry
import com.discordia.app.nav.BackPriority
import com.discordia.app.theme.DisplayFamily
import com.discordia.app.theme.DisplayTracking
import com.discordia.app.theme.Ember
import kotlinx.coroutines.launch

/**
 * A sheet from the bottom edge over a scrim: the handle drags it away, as do Back and a tap
 * outside. It never grows past most of the screen, so in landscape its body scrolls. Mount it
 * at a screen's root, like every overlay (trap 22). [scroll] off is for a body with its own list.
 */
@Composable
fun BottomSheet(
    onDismiss: () -> Unit,
    modifier: Modifier = Modifier,
    title: String? = null,
    backPriority: Int = BackPriority.OVERLAY,
    scroll: Boolean = true,
    content: @Composable ColumnScope.() -> Unit,
) {
    val colors = Ember.colors
    val shape = RoundedCornerShape(topStart = 26.dp, topEnd = 26.dp)
    val scope = rememberCoroutineScope()
    val drop = remember { Animatable(1f) }
    val drag = remember { Animatable(0f) }
    val release = with(LocalDensity.current) { 96.dp.toPx() }
    LaunchedEffect(Unit) { drop.animateTo(0f, tween(180)) }
    BackEntry(backPriority) { onDismiss() }
    CoversChrome()

    Box(Modifier.fillMaxSize()) {
        Backdrop(dim = true, onDismiss = onDismiss)
        BoxWithConstraints(
            Modifier
                .fillMaxSize()
                .windowInsetsPadding(WindowInsets.safeDrawing.only(WindowInsetsSides.Top + WindowInsetsSides.Horizontal))
                .imePadding(),
            contentAlignment = Alignment.BottomCenter,
        ) {
            val limit = maxHeight * 0.92f
            Column(
                modifier
                    .widthIn(max = 560.dp)
                    .fillMaxWidth()
                    .heightIn(max = limit)
                    .graphicsLayer { translationY = drop.value * size.height + drag.value }
                    .clip(shape)
                    .background(colors.panelSolid)
                    .border(1.dp, colors.edgeStrong, shape)
                    .clickable(interactionSource = remember { MutableInteractionSource() }, indication = null, onClick = {})
                    .semantics { if (title != null) paneTitle = title },
            ) {
                Column(
                    Modifier
                        .fillMaxWidth()
                        .draggable(
                            orientation = Orientation.Vertical,
                            state = rememberDraggableState { delta ->
                                scope.launch { drag.snapTo((drag.value + delta).coerceAtLeast(0f)) }
                            },
                            onDragStopped = { velocity ->
                                if (drag.value > release || velocity > 1200f) onDismiss() else drag.animateTo(0f, tween(140))
                            },
                        ),
                    horizontalAlignment = Alignment.CenterHorizontally,
                ) {
                    Box(Modifier.padding(top = 10.dp, bottom = 6.dp).size(width = 36.dp, height = 4.dp).clip(RoundedCornerShape(2.dp)).background(colors.borderStrong))
                    if (title != null) {
                        Text(
                            title,
                            color = colors.text,
                            fontFamily = DisplayFamily,
                            letterSpacing = DisplayTracking,
                            fontWeight = FontWeight.Bold,
                            fontSize = 18.sp,
                            modifier = Modifier.fillMaxWidth().padding(start = 20.dp, end = 20.dp, top = 6.dp, bottom = 10.dp).semantics { heading() },
                        )
                    }
                }
                Column(
                    Modifier
                        .weight(1f, fill = false)
                        .fillMaxWidth()
                        .then(if (scroll) Modifier.verticalScroll(rememberScrollState()) else Modifier),
                    content = content,
                )
                Box(Modifier.fillMaxWidth().windowInsetsPadding(WindowInsets.navigationBars.only(WindowInsetsSides.Bottom)).padding(bottom = 8.dp))
            }
        }
    }
}
