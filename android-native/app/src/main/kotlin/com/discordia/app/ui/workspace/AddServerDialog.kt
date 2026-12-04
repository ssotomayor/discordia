package com.discordia.app.ui.workspace

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.text.KeyboardActions
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.semantics.LiveRegionMode
import androidx.compose.ui.semantics.liveRegion
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.discordia.app.core.Core
import com.discordia.app.i18n.LocalI18n
import com.discordia.app.i18n.t
import com.discordia.app.theme.Ember
import com.discordia.app.ui.components.BottomSheet
import com.discordia.app.ui.components.CodeField
import com.discordia.app.ui.components.DxIcons
import com.discordia.app.ui.components.FieldAction
import kotlinx.coroutines.launch

/** `AddServerDialog`: an address or a code joins the rail beside the guilds; the core looks a code up. */
@Composable
fun AddServerDialog(core: Core, onClose: () -> Unit) {
    val colors = Ember.colors
    val i18n = LocalI18n.current
    val scope = rememberCoroutineScope()
    var draft by rememberSaveable { mutableStateOf("") }
    var busy by rememberSaveable { mutableStateOf(false) }
    var note by rememberSaveable { mutableStateOf<String?>(null) }
    val canAdd = !busy && draft.isNotBlank()
    val submit: () -> Unit = {
        if (canAdd) {
            busy = true
            note = null
            scope.launch {
                core.addServer(draft)
                    .onSuccess { onClose() }
                    .onFailure {
                        busy = false
                        note = it.message
                    }
            }
        }
    }
    BottomSheet(onDismiss = onClose, title = t("Add a server")) {
        Column(Modifier.padding(start = 16.dp, end = 16.dp, bottom = 6.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
            CodeField(
                draft,
                { if (!busy) draft = it },
                placeholder = t("purple-fox-42, a server name, or quic://…"),
                label = t("Add a server"),
                keyboardOptions = KeyboardOptions(imeAction = ImeAction.Go),
                keyboardActions = KeyboardActions(onGo = { submit() }),
            ) {
                FieldAction(DxIcons.ArrowRight, t("Add"), submit, enabled = canAdd || busy, filled = true, busy = busy)
            }
            val shown = note
            if (shown != null) {
                Text(
                    i18n.message(shown),
                    color = colors.warn,
                    fontSize = 12.sp,
                    lineHeight = 18.sp,
                    modifier = Modifier.semantics { liveRegion = LiveRegionMode.Polite },
                )
            } else {
                Text(
                    if (busy) t("Looking up…") else t("It joins the list beside your guilds; click it there to go. A code is looked up on every rendezvous you have."),
                    color = colors.textDim,
                    fontSize = 12.sp,
                    lineHeight = 18.sp,
                )
            }
        }
    }
}
