package com.discordia.app.ui.voice

import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.shadow
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.em
import androidx.compose.ui.unit.sp
import com.discordia.app.i18n.LocalI18n
import com.discordia.app.i18n.t
import com.discordia.app.model.VoiceOccupant
import com.discordia.app.theme.Ember
import com.discordia.app.theme.MonoFamily
import com.discordia.app.ui.chat.Anchored
import com.discordia.app.ui.components.Backdrop
import com.discordia.app.ui.components.PopupItem
import com.discordia.app.ui.components.PopupMenu
import com.discordia.app.ui.components.PopupNote
import com.discordia.app.ui.components.PopupSeparator
import com.discordia.app.ui.settings.SettingsSlider

/** What the voice menu does; the server re-checks the disconnect (trap 5). */
class VoiceMenuActions(
    val onVolume: (Int) -> Unit,
    val onLocalMute: (Boolean) -> Unit,
    val onProfile: () -> Unit,
    val onDisconnect: () -> Unit,
    val onClose: () -> Unit,
)

@Composable
fun voiceToneColor(tone: VoiceTone): Color {
    val colors = Ember.colors
    return when (tone) {
        VoiceTone.Dim -> colors.textDim
        VoiceTone.Warn -> colors.warn
        VoiceTone.Success -> colors.success
        VoiceTone.Danger -> colors.danger
    }
}

/** `VoiceMenuPopover` at the long press on someone in a call: their volume for me, a local mute, the moderator's disconnect. */
@Composable
fun VoiceMenu(occupant: VoiceOccupant, pingMs: Int?, at: Offset, actions: VoiceMenuActions) {
    val colors = Ember.colors
    val i18n = LocalI18n.current
    MenuCard(at, onDismiss = actions.onClose) {
        Row(
            Modifier.fillMaxWidth().padding(horizontal = 12.dp, vertical = 6.dp),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(4.dp),
        ) {
            Text(
                occupant.name,
                color = colors.textMuted,
                fontSize = 12.sp,
                fontWeight = FontWeight.Medium,
                maxLines = 1,
                overflow = TextOverflow.Ellipsis,
                modifier = Modifier.weight(1f),
            )
            healthLabel(occupant.signal)?.let { (label, tone) ->
                Text(t(label), color = voiceToneColor(tone), fontSize = 10.sp)
            }
        }
        PopupSeparator()
        val stats = menuStats(occupant.stats, pingMs)
        if (stats.isNotEmpty()) {
            Row(Modifier.fillMaxWidth().padding(horizontal = 12.dp, vertical = 4.dp), horizontalArrangement = Arrangement.SpaceBetween) {
                for (stat in stats) {
                    Text(
                        i18n.t(stat.line.key, *stat.line.args.toTypedArray()),
                        color = if (stat.warn) colors.warn else colors.textDim,
                        fontFamily = MonoFamily,
                        fontSize = 11.sp,
                    )
                }
            }
            PopupSeparator()
        }
        for (item in voiceMenuItems(occupant.canDisconnect)) {
            when (item) {
                VoiceMenuItem.Volume -> VolumeRow(occupant, actions.onVolume)
                VoiceMenuItem.LocalMute -> PopupItem(
                    if (occupant.locallyMuted) t("Unmute for you") else t("Mute for you"),
                    color = if (occupant.locallyMuted) colors.danger else colors.text,
                ) { actions.onLocalMute(!occupant.locallyMuted) }
                VoiceMenuItem.ViewProfile -> PopupItem(t("View profile"), onClick = actions.onProfile)
                VoiceMenuItem.Disconnect -> {
                    PopupSeparator()
                    PopupItem(t("Disconnect from voice"), color = colors.warn, onClick = actions.onDisconnect)
                    PopupNote(t("Drops their voice, screen share and camera for everyone. They can join again."), color = colors.textDim)
                }
            }
        }
    }
}

@Composable
private fun VolumeRow(occupant: VoiceOccupant, onVolume: (Int) -> Unit) {
    val colors = Ember.colors
    Column(Modifier.fillMaxWidth()) {
        Text(
            t("Volume for you").uppercase(),
            color = colors.textDim,
            fontSize = 10.sp,
            letterSpacing = 0.08.em,
            modifier = Modifier.padding(start = 12.dp, end = 12.dp, top = 4.dp),
        )
        Row(Modifier.padding(horizontal = 12.dp), verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            SettingsSlider(
                t("Volume for you"),
                occupant.volume,
                0..200,
                "${occupant.volume}%",
                onVolume,
                Modifier.weight(1f),
                enabled = !occupant.locallyMuted,
            )
            Text("${occupant.volume}%", color = colors.textDim, fontSize = 10.sp, textAlign = TextAlign.End, modifier = Modifier.width(36.dp))
        }
    }
}

/** `PopupMenu` at a fixed width: a slider cannot be measured for its intrinsic size. */
@Composable
private fun MenuCard(at: Offset, onDismiss: () -> Unit, content: @Composable ColumnScope.() -> Unit) {
    val colors = Ember.colors
    val shape = RoundedCornerShape(6.dp)
    Backdrop(dim = false, onDismiss = onDismiss)
    Anchored(at) {
        Column(
            Modifier
                .width(MENU_WIDTH)
                .shadow(10.dp, shape)
                .clip(shape)
                .background(colors.panelSolid)
                .border(1.dp, colors.border, shape)
                .verticalScroll(rememberScrollState())
                .padding(4.dp),
            content = content,
        )
    }
}

private val MENU_WIDTH = 232.dp

/** `VoiceSignal`'s tooltip, which a tap on the bars opens on a phone. */
@Composable
fun SignalInfo(occupant: VoiceOccupant, pingMs: Int?, at: Offset, onClose: () -> Unit) {
    val colors = Ember.colors
    val i18n = LocalI18n.current
    PopupMenu(at, onDismiss = onClose, minWidth = 160.dp) {
        Column(Modifier.widthIn(max = 320.dp).padding(horizontal = 10.dp, vertical = 6.dp)) {
            for (line in occupantDiagnostics(occupant.signal, occupant.stats, pingMs, occupant.isSelf)) {
                Text(
                    i18n.t(line.key, *line.args.toTypedArray()),
                    color = colors.text,
                    fontFamily = MonoFamily,
                    fontSize = 11.sp,
                    lineHeight = 17.sp,
                )
            }
        }
    }
}
