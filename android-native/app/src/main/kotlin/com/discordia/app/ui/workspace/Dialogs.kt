package com.discordia.app.ui.workspace

import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.shadow
import androidx.compose.ui.semantics.LiveRegionMode
import androidx.compose.ui.semantics.liveRegion
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontStyle
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.discordia.app.i18n.LocalI18n
import com.discordia.app.i18n.t
import com.discordia.app.model.RulesPrompt
import com.discordia.app.model.SwitchPrompt
import com.discordia.app.theme.Ember
import com.discordia.app.ui.components.DxIcons
import com.discordia.app.ui.components.IconAction
import com.discordia.app.ui.components.ModalButton
import com.discordia.app.ui.components.ModalCard
import com.discordia.app.ui.components.ModalFooter
import com.discordia.app.ui.components.ModalHeading
import kotlinx.coroutines.delay

/** `RulesPromptDialog`: declining sends nothing, since the server re-challenges and answering would loop. */
@Composable
fun RulesPromptDialog(prompt: RulesPrompt, onAccept: () -> Unit, onDecline: () -> Unit) {
    val colors = Ember.colors
    ModalCard(onDismiss = onDecline, maxWidth = 416.dp) {
        ModalHeading(prompt.guildName?.let { t("Rules for {0}", it) } ?: t("Rules for this server"))
        Column(Modifier.weight(1f, fill = false).verticalScroll(rememberScrollState()).padding(horizontal = 16.dp, vertical = 12.dp)) {
            if (prompt.rules.isNotBlank()) {
                Text(prompt.rules, color = colors.textMuted, fontSize = 14.sp, lineHeight = 20.sp)
            } else {
                Text(
                    t("This server asks you to accept its rules, but the owner has not written any."),
                    color = colors.textDim,
                    fontSize = 14.sp,
                    fontStyle = FontStyle.Italic,
                )
            }
        }
        ModalFooter {
            ModalButton(t("Cancel"), colors.textMuted, outlined = false, onClick = onDecline)
            ModalButton(t("Accept and join"), colors.accent, outlined = true, onClick = onAccept)
        }
    }
}

/** `SwitchHost`'s confirm: what leaving here would end, said before it does. */
@Composable
fun SwitchConfirmDialog(prompt: SwitchPrompt, onSwitch: () -> Unit, onStay: () -> Unit) {
    val colors = Ember.colors
    ModalCard(onDismiss = onStay, maxWidth = 416.dp) {
        ModalHeading(t("Switch to {0}?", prompt.label), color = colors.warn)
        Column(
            Modifier.weight(1f, fill = false).verticalScroll(rememberScrollState()).padding(horizontal = 16.dp, vertical = 12.dp),
            verticalArrangement = Arrangement.spacedBy(8.dp),
        ) {
            prompt.callChannel?.let {
                Body(t("You'll leave the voice call in {0}, along with any screen share or camera.", it))
            }
            prompt.hostingOthers?.let { others ->
                val tail = when (others) {
                    0 -> t("; nobody else is connected right now.")
                    1 -> t(", and the one other person connected is dropped.")
                    else -> t(", and the {0} other people connected are dropped.", others.toString())
                }
                Body(t("This machine is the server you're on. Switching shuts it down") + tail)
            }
            Text(
                t("If {0} doesn't let you in, you come back here. Calls in DMs carry on either way.", prompt.label),
                color = colors.textDim,
                fontSize = 14.sp,
            )
        }
        ModalFooter {
            ModalButton(t("Stay"), colors.textMuted, outlined = false, onClick = onStay)
            ModalButton(t("Switch"), colors.warn, outlined = true, onClick = onSwitch)
        }
    }
}

@Composable
private fun Body(text: String) {
    Text(text, color = Ember.colors.textMuted, fontSize = 14.sp, lineHeight = 20.sp)
}

/** `ErrorToast`: above the bottom bar for six seconds, or until closed. */
@Composable
fun ErrorToast(message: String, onDismiss: () -> Unit, modifier: Modifier = Modifier) {
    val colors = Ember.colors
    val shape = RoundedCornerShape(8.dp)
    LaunchedEffect(message) {
        delay(6_000)
        onDismiss()
    }
    Row(
        modifier
            .widthIn(max = 448.dp)
            .shadow(12.dp, shape)
            .clip(shape)
            .background(colors.panelSolid)
            .border(1.dp, colors.danger.copy(alpha = 0.5f), shape)
            .padding(start = 12.dp)
            .semantics { liveRegion = LiveRegionMode.Polite },
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(8.dp),
    ) {
        Box(Modifier.size(8.dp).clip(CircleShape).background(colors.danger))
        Text(LocalI18n.current.message(message), color = colors.text, fontSize = 12.sp, modifier = Modifier.weight(1f, fill = false))
        IconAction(DxIcons.Close, t("Close"), onDismiss, tint = colors.textDim, iconSize = 14.dp)
    }
}
