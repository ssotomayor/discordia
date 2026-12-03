package com.discordia.app.ui.workspace

import androidx.compose.animation.core.Animatable
import androidx.compose.animation.core.tween
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Icon
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.shadow
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.discordia.app.i18n.t
import com.discordia.app.theme.Ember
import com.discordia.app.ui.components.DxIcons
import kotlinx.coroutines.delay

enum class MoreAction { Disconnect, Appearance, Agents, ServerSettings, Settings, Connection }

/**
 * `workspace.rs` `MobileMenu`: what the desktop header holds, as floating actions over a scrim
 * that stops at the bottom bar ([navReach]), stacked up from the More tab.
 */
@Composable
fun MoreMenu(operator: Boolean, navReach: Dp, onDismiss: () -> Unit, onAction: (MoreAction) -> Unit) {
    BoxWithConstraints(Modifier.fillMaxSize()) {
        Box(
            Modifier
                .fillMaxSize()
                .padding(bottom = navReach)
                .background(Color.Black.copy(alpha = 0.5f))
                .clickable(
                    interactionSource = remember { MutableInteractionSource() },
                    indication = null,
                    onClickLabel = t("Close"),
                    onClick = onDismiss,
                ),
        )
        Column(
            Modifier
                .align(Alignment.BottomEnd)
                .padding(end = (maxWidth * 0.125f - 18.dp).coerceAtLeast(0.dp), bottom = navReach)
                .heightIn(max = maxHeight - navReach - 12.dp)
                .verticalScroll(rememberScrollState())
                .padding(bottom = 12.dp),
            horizontalAlignment = Alignment.End,
            verticalArrangement = Arrangement.spacedBy(10.dp),
        ) {
            MenuItem(DxIcons.Unplug, t("Disconnect"), order = 5, danger = true) { onAction(MoreAction.Disconnect) }
            MenuItem(DxIcons.Palette, t("Appearance"), order = 4) { onAction(MoreAction.Appearance) }
            MenuItem(DxIcons.Bot, t("Agents"), order = 3) { onAction(MoreAction.Agents) }
            if (operator) {
                MenuItem(DxIcons.Server, t("Server Settings"), order = 2) { onAction(MoreAction.ServerSettings) }
            }
            MenuItem(DxIcons.Gear, t("Settings"), order = 1) { onAction(MoreAction.Settings) }
            MenuItem(DxIcons.SignalGood, t("Your connection"), order = 0) { onAction(MoreAction.Connection) }
        }
    }
}

@Composable
private fun MenuItem(icon: ImageVector, label: String, order: Int, danger: Boolean = false, onClick: () -> Unit) {
    val colors = Ember.colors
    val entrance = remember { Animatable(0f) }
    LaunchedEffect(Unit) {
        delay(order * 25L)
        entrance.animateTo(1f, tween(160))
    }
    Row(
        Modifier
            .graphicsLayer {
                val progress = entrance.value
                alpha = progress
                translationY = (1f - progress) * 12.dp.toPx()
                val scale = 0.92f + 0.08f * progress
                scaleX = scale
                scaleY = scale
            }
            .heightIn(min = 48.dp)
            .clickable(role = Role.Button, onClick = onClick),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(12.dp),
    ) {
        val pill = RoundedCornerShape(10.dp)
        Text(
            label,
            color = colors.text,
            fontSize = 14.sp,
            lineHeight = 20.sp,
            modifier = Modifier
                .shadow(6.dp, pill)
                .background(colors.panelSolid, pill)
                .border(1.dp, colors.border, pill)
                .padding(horizontal = 12.dp, vertical = 6.dp),
        )
        val fab = RoundedCornerShape(16.dp)
        Box(
            Modifier
                .size(48.dp)
                .shadow(6.dp, fab)
                .background(colors.panelSolid, fab)
                .border(1.dp, colors.border, fab)
                .clip(fab),
            contentAlignment = Alignment.Center,
        ) {
            Icon(icon, contentDescription = null, tint = if (danger) colors.danger else colors.accent, modifier = Modifier.size(20.dp))
        }
    }
}
