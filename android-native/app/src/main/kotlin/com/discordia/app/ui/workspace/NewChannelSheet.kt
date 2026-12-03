package com.discordia.app.ui.workspace

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.text.KeyboardActions
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.unit.dp
import com.discordia.app.i18n.t
import com.discordia.app.model.ChannelKind
import com.discordia.app.model.DividerStyle
import com.discordia.app.ui.components.BottomSheet
import com.discordia.app.ui.components.CodeField
import com.discordia.app.ui.components.PrimaryButton
import com.discordia.app.ui.components.SegmentedControl

/** `CreateChannelForm`: a name, its kind, and a divider's style; Create needs a name. */
@Composable
fun NewChannelSheet(onCreate: (String, ChannelKind, DividerStyle) -> Unit, onClose: () -> Unit) {
    var name by rememberSaveable { mutableStateOf("") }
    var kind by rememberSaveable { mutableStateOf(ChannelKind.Text.name) }
    var style by rememberSaveable { mutableStateOf(DividerStyle.Title.name) }
    val picked = ChannelKind.valueOf(kind)
    val dividing = picked == ChannelKind.Divider
    val ready = name.isNotBlank()
    val submit = { if (ready) onCreate(name.trim(), picked, DividerStyle.valueOf(style)) }
    val focus = remember { FocusRequester() }
    LaunchedEffect(Unit) { focus.requestFocus() }
    BottomSheet(onDismiss = onClose, title = t("New channel")) {
        Column(Modifier.padding(start = 16.dp, end = 16.dp, bottom = 6.dp), verticalArrangement = Arrangement.spacedBy(14.dp)) {
            CodeField(
                name,
                { name = it.take(CHANNEL_NAME_MAX) },
                modifier = Modifier.focusRequester(focus),
                placeholder = if (dividing) t("Divider text or emoji…") else t("Channel name…"),
                label = t("Channel name…"),
                prefix = when (picked) {
                    ChannelKind.Voice -> "♪"
                    ChannelKind.Divider -> "—"
                    else -> "#"
                },
                keyboardOptions = KeyboardOptions(imeAction = ImeAction.Done),
                keyboardActions = KeyboardActions(onDone = { submit() }),
            )
            SegmentedControl(
                listOf(ChannelKind.Text to t("Text"), ChannelKind.Voice to t("Voice"), ChannelKind.Divider to t("Divider")),
                selected = picked,
                onSelect = { kind = it.name },
                modifier = Modifier.fillMaxWidth(),
                fill = true,
            )
            if (dividing) {
                SegmentedControl(
                    listOf(DividerStyle.Title to t("Title ——"), DividerStyle.Centered to t("—— Line ——")),
                    selected = DividerStyle.valueOf(style),
                    onSelect = { style = it.name },
                    modifier = Modifier.fillMaxWidth(),
                    fill = true,
                )
            }
            PrimaryButton(t("Create channel"), onClick = submit, enabled = ready)
        }
    }
}
