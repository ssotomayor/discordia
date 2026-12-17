package com.gromi.app.ui.components

import android.provider.Settings
import androidx.compose.animation.core.FastOutSlowInEasing
import androidx.compose.animation.core.RepeatMode
import androidx.compose.animation.core.StartOffset
import androidx.compose.animation.core.animateFloat
import androidx.compose.animation.core.infiniteRepeatable
import androidx.compose.animation.core.keyframes
import androidx.compose.animation.core.rememberInfiniteTransition
import androidx.compose.animation.core.tween
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.Icon
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.rotate
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import com.gromi.app.R
import com.gromi.app.theme.Gromi
import com.gromi.app.theme.colorMix

/** The system's "Remove animations": the hats then stand still, as `prefers-reduced-motion` does on desktop. */
@Composable
fun reduceMotion(): Boolean {
    val resolver = LocalContext.current.contentResolver
    return remember(resolver) { Settings.Global.getFloat(resolver, Settings.Global.ANIMATOR_DURATION_SCALE, 1f) == 0f }
}

@Composable
private fun Hat(tint: Color, size: Dp, modifier: Modifier = Modifier) {
    Icon(painterResource(R.drawable.gromi_hat), contentDescription = null, tint = tint, modifier = modifier.size(size))
}

/** `dxf-speaking-hat`: worn over the speaking ring, bobbing unless motion is reduced. */
@Composable
fun SpeakingHat(modifier: Modifier = Modifier) {
    val still = reduceMotion()
    val bob by rememberInfiniteTransition(label = "hat").animateFloat(
        0f, 1f, infiniteRepeatable(tween(900, easing = FastOutSlowInEasing), RepeatMode.Reverse), label = "bob",
    )
    val lift = if (still) 0f else bob
    Hat(
        Gromi.colors.accent,
        12.dp,
        modifier.graphicsLayer { translationY = -2.dp.toPx() * lift }.rotate(-12f + 6f * lift),
    )
}

/** `HopHats`: three hats hopping in turn where dots would say something is coming. */
@Composable
fun HopHats(modifier: Modifier = Modifier, size: Dp = 10.dp) {
    val colors = Gromi.colors
    val tints = listOf(colors.accent, colorMix(colors.accent, 0.62f, colors.bg, 0.38f), colorMix(colors.accent, 0.38f, colors.bg, 0.62f))
    val still = reduceMotion()
    val transition = rememberInfiniteTransition(label = "hats")
    Row(modifier, horizontalArrangement = Arrangement.spacedBy(2.dp), verticalAlignment = Alignment.Bottom) {
        tints.forEachIndexed { i, tint ->
            val hop by transition.animateFloat(
                0f,
                1f,
                infiniteRepeatable(
                    keyframes {
                        durationMillis = 1200
                        0f at 0
                        1f at 360
                        0f at 720
                        0f at 1200
                    },
                    initialStartOffset = StartOffset(150 * i),
                ),
                label = "hop$i",
            )
            Hat(tint, size, Modifier.graphicsLayer { if (!still) translationY = -4.dp.toPx() * hop })
        }
    }
}

/** `PeekingGnome`: the small mark over a toadstool, above an empty state's words. */
@Composable
fun PeekingGnome(modifier: Modifier = Modifier) {
    val colors = Gromi.colors
    Box(modifier.size(120.dp, 104.dp)) {
        GromiMark(MarkKind.Small, Modifier.offset(x = 24.dp).size(66.dp, 78.dp))
        Box(
            Modifier
                .align(Alignment.BottomStart)
                .size(120.dp, 42.dp)
                .background(colors.warn, RoundedCornerShape(topStart = 60.dp, topEnd = 60.dp, bottomStart = 10.dp, bottomEnd = 10.dp)),
        ) {
            Box(Modifier.offset(26.dp, 21.dp).size(9.dp).background(colors.onAccent, CircleShape))
            Box(Modifier.offset(76.dp, 12.dp).size(12.dp).background(colors.onAccent, CircleShape))
        }
    }
}
