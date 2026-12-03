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
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.discordia.app.core.Core
import com.discordia.app.i18n.LocalI18n
import com.discordia.app.i18n.t
import com.discordia.app.theme.Ember
import com.discordia.app.ui.components.DxTextField
import com.discordia.app.ui.components.ModalButton
import com.discordia.app.ui.components.ModalCard
import com.discordia.app.ui.components.ModalFooter
import com.discordia.app.ui.components.ModalHeading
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
    ModalCard(onDismiss = onClose, maxWidth = 352.dp) {
        ModalHeading(t("Add a server"), color = colors.text)
        Column(Modifier.padding(horizontal = 16.dp, vertical = 12.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
            DxTextField(
                draft,
                { if (!busy) draft = it },
                placeholder = t("purple-fox-42, a server name, or quic://…"),
                fontSize = 12.5f,
                keyboardOptions = KeyboardOptions(imeAction = ImeAction.Go),
                keyboardActions = KeyboardActions(onGo = { submit() }),
            )
            val shown = note
            if (shown != null) {
                Text(i18n.message(shown), color = colors.warn, fontSize = 11.sp, lineHeight = 17.sp)
            } else {
                Text(
                    t("It joins the list beside your guilds; click it there to go. A code is looked up on every rendezvous you have."),
                    color = colors.textDim,
                    fontSize = 11.sp,
                    lineHeight = 17.sp,
                )
            }
        }
        ModalFooter {
            ModalButton(t("Cancel"), colors.textMuted, outlined = false, onClick = onClose)
            ModalButton(if (busy) t("Looking up…") else t("Add"), if (canAdd) colors.accent else colors.textDim, outlined = true) { submit() }
        }
    }
}
