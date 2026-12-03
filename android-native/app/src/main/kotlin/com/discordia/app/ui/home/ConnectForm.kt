package com.discordia.app.ui.home

import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.sizeIn
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.KeyboardActions
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.foundation.text.selection.SelectionContainer
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Checkbox
import androidx.compose.material3.CheckboxDefaults
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.key
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.focus.onFocusChanged
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.semantics.LiveRegionMode
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.liveRegion
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.semantics.toggleableState
import androidx.compose.ui.state.ToggleableState
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.em
import androidx.compose.ui.unit.sp
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import com.discordia.app.i18n.LocalI18n
import com.discordia.app.i18n.t
import com.discordia.app.model.LastSession
import com.discordia.app.theme.Ember
import com.discordia.app.theme.MonoFamily
import com.discordia.app.theme.colorMix
import com.discordia.app.ui.components.PrimaryButton
import com.discordia.app.ui.components.Disclosure
import com.discordia.app.ui.components.DxTextField
import com.discordia.app.ui.components.TouchTarget

/** `ConnectForm`'s Join panel. Create a server is desktop-only, so the tab row holds Join alone. */
@Composable
fun ConnectForm(vm: HomeViewModel, modifier: Modifier = Modifier) {
    val core = vm.core
    val last by core.lastSession.collectAsStateWithLifecycle()
    val sessionError by core.connectError.collectAsStateWithLifecycle()
    val rendezvous by core.rendezvousServers.collectAsStateWithLifecycle()
    val disabled = vm.lookingUp || joinBy(vm.address, vm.code, rendezvous) == JoinBy.Nothing

    Column(modifier, verticalArrangement = Arrangement.spacedBy(16.dp)) {
        last?.let { LastSessionCard(it, onReconnect = vm::reconnect) }
        Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
            RendezvousList(rendezvous, onAdd = core::addRendezvous, onRemove = core::removeRendezvous)
            Text(
                t("The public list gathers every one of these, and a code is looked up in all of them. A server of your own is published on one."),
                color = Ember.colors.textDim,
                fontSize = 12.sp,
                lineHeight = 19.sp,
            )
        }
        JoinTab()
        (vm.formError ?: sessionError)?.let { key(it) { ConnectionErrorPanel(it, vm::copy) } }
        Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
            ConnectLabel(t("Code"))
            DxTextField(
                vm.code,
                vm::editCode,
                placeholder = t("purple-fox-42 or a server name"),
                keyboardOptions = KeyboardOptions(imeAction = ImeAction.Go),
                keyboardActions = KeyboardActions(onGo = { if (!disabled) vm.submit() }),
            )
        }
        AddressFold(vm.address, vm::editAddress)
        BrowseServers(vm, rendezvous)
        Column(Modifier.padding(top = 8.dp)) {
            PrimaryButton(
                if (vm.lookingUp) t("Looking up the code…") else t("Connect →"),
                enabled = !disabled,
                onClick = vm::submit,
            )
            if (disabled && !vm.lookingUp) {
                val hint = last?.let { t("Enter a code above, or reconnect to {0}.", it.label) } ?: t("Enter a code above to connect.")
                Text(
                    hint,
                    color = Ember.colors.textDim,
                    fontSize = 12.sp,
                    textAlign = TextAlign.Center,
                    modifier = Modifier.fillMaxWidth().padding(top = 8.dp),
                )
            }
        }
    }
}

/** `LABEL`: 11 px, uppercase, wide tracking, dim. */
@Composable
fun ConnectLabel(text: String, modifier: Modifier = Modifier) {
    Text(text.uppercase(), color = Ember.colors.textDim, fontSize = 11.sp, letterSpacing = 0.09.em, modifier = modifier)
}

@Composable
private fun LastSessionCard(session: LastSession, onReconnect: () -> Unit) {
    val colors = Ember.colors
    val shape = RoundedCornerShape(12.dp)
    Row(
        Modifier
            .fillMaxWidth()
            .clip(shape)
            .background(colors.panel2)
            .border(1.dp, colors.border, shape)
            .clickable(role = Role.Button, onClick = onReconnect)
            .padding(horizontal = 16.dp, vertical = 14.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Box(
            Modifier
                .size(34.dp)
                .clip(RoundedCornerShape(9.dp))
                .background(colorMix(colors.accent, 0.08f, colors.bg, 0.92f)),
            contentAlignment = Alignment.Center,
        ) {
            Box(Modifier.size(8.dp).clip(CircleShape).background(colors.up))
        }
        Column(Modifier.weight(1f).padding(horizontal = 12.dp)) {
            ConnectLabel(t("Last session"))
            Text(
                session.label,
                color = colors.text,
                fontSize = 15.sp,
                fontWeight = FontWeight.SemiBold,
                maxLines = 1,
                overflow = TextOverflow.Ellipsis,
                modifier = Modifier.padding(top = 2.dp),
            )
        }
        val pill = RoundedCornerShape(9.dp)
        Text(
            t("Reconnect →"),
            color = colors.accentStrong,
            fontSize = 13.sp,
            fontWeight = FontWeight.SemiBold,
            modifier = Modifier
                .clip(pill)
                .background(colorMix(colors.accent, 0.14f, Color.Transparent, 0f))
                .border(1.dp, colorMix(colors.accent, 0.35f, Color.Transparent, 0f), pill)
                .padding(horizontal = 16.dp, vertical = 10.dp),
        )
    }
}

@Composable
private fun JoinTab() {
    val colors = Ember.colors
    val tabs = RoundedCornerShape(11.dp)
    Box(
        Modifier
            .fillMaxWidth()
            .clip(tabs)
            .background(colors.panel2)
            .border(1.dp, colors.edge, tabs)
            .padding(4.dp),
    ) {
        Text(
            t("Join a server"),
            color = colors.accentStrong,
            fontSize = 13.5.sp,
            fontWeight = FontWeight.SemiBold,
            textAlign = TextAlign.Center,
            modifier = Modifier
                .fillMaxWidth()
                .clip(RoundedCornerShape(8.dp))
                .background(colors.accentSoft)
                .padding(vertical = 10.dp),
        )
    }
}

/** `ConnectionErrorPanel`: the explanation, the diagnostics folded under it, and a way to copy both. */
@Composable
fun ConnectionErrorPanel(message: String, onCopy: (String) -> Boolean) {
    val colors = Ember.colors
    val (explanation, details) = remember(message) { splitDiagnostics(message) }
    var copied by remember(message) { mutableStateOf<Boolean?>(null) }
    val i18n = LocalI18n.current
    val shape = RoundedCornerShape(11.dp)
    Column(
        Modifier
            .fillMaxWidth()
            .border(1.dp, colors.border, shape)
            .padding(horizontal = 16.dp, vertical = 12.dp)
            .semantics { liveRegion = LiveRegionMode.Assertive },
    ) {
        SelectionContainer { Text(i18n.message(explanation), color = colors.danger, fontSize = 12.5.sp) }
        if (details.isNotEmpty()) {
            Disclosure(
                Modifier.padding(top = 8.dp),
                summary = { Text(t("Diagnostic details"), color = colors.textMuted, fontSize = 12.5.sp) },
            ) {
                SelectionContainer {
                    Text(details, color = colors.textMuted, fontSize = 12.5.sp, modifier = Modifier.heightIn(max = 320.dp).verticalScroll(rememberScrollState()))
                }
            }
        }
        val pill = RoundedCornerShape(8.dp)
        Box(
            Modifier
                .padding(top = 12.dp)
                .sizeIn(minHeight = TouchTarget)
                .clickable(role = Role.Button) { copied = onCopy(message) },
            contentAlignment = Alignment.Center,
        ) {
            Text(
                if (copied == true) t("Copied") else t("Copy diagnostics"),
                color = colors.text,
                fontSize = 12.sp,
                modifier = Modifier.border(1.dp, colors.border, pill).padding(horizontal = 12.dp, vertical = 8.dp),
            )
        }
        if (copied == false) {
            Text(t("Couldn't copy. Select the text above and copy it manually."), color = colors.danger, fontSize = 12.sp, modifier = Modifier.padding(top = 8.dp))
        }
    }
}

@Composable
private fun AddressFold(address: String, onEdit: (String) -> Unit) {
    val colors = Ember.colors
    val shape = RoundedCornerShape(11.dp)
    Disclosure(
        initiallyOpen = address.isNotEmpty(),
        summary = { Text(t("Connect by address").uppercase(), color = colors.textMuted, fontSize = 12.sp, letterSpacing = 0.06.em) },
    ) {
        Column(
            Modifier
                .padding(top = 4.dp)
                .fillMaxWidth()
                .clip(shape)
                .background(colors.panel)
                .border(1.dp, colors.edge, shape)
                .padding(horizontal = 16.dp, vertical = 14.dp),
            verticalArrangement = Arrangement.spacedBy(8.dp),
        ) {
            ConnectLabel(t("Server address"))
            DxTextField(
                address,
                onEdit,
                placeholder = t("quic://… from the host, or wss://…"),
                fontSize = 12.5f,
                keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Uri),
            )
            Text(
                t("Connects straight to a gateway, ignoring the code and the directory. A quic:// address is what a host copies from their banner; wss:// is a server behind a TLS proxy. Plain ws:// works only on this machine."),
                color = colors.textDim,
                fontSize = 12.sp,
                lineHeight = 19.sp,
            )
        }
    }
}

/** `RendezvousList`: where codes are looked up and the public list comes from. */
@Composable
private fun RendezvousList(servers: List<String>, onAdd: (String) -> Unit, onRemove: (String) -> Unit) {
    val colors = Ember.colors
    var adding by rememberSaveable { mutableStateOf(false) }
    val removable = servers.size > 1
    Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
        Row(verticalAlignment = Alignment.CenterVertically) {
            ConnectLabel(t("Rendezvous servers"), Modifier.weight(1f))
            LinkButton(if (adding) t("Cancel") else t("+ Add")) { adding = !adding }
        }
        Column(verticalArrangement = Arrangement.spacedBy(6.dp)) {
            for (url in servers) {
                key(url) {
                    val shape = RoundedCornerShape(10.dp)
                    Row(
                        Modifier
                            .fillMaxWidth()
                            .clip(shape)
                            .background(colors.panel2)
                            .border(1.dp, colors.edgeStrong, shape)
                            .heightIn(min = TouchTarget)
                            .padding(start = 14.dp),
                        verticalAlignment = Alignment.CenterVertically,
                    ) {
                        Text(
                            rendezvousLabel(url),
                            color = colors.text,
                            fontFamily = MonoFamily,
                            fontSize = 12.5.sp,
                            maxLines = 1,
                            overflow = TextOverflow.Ellipsis,
                            modifier = Modifier.weight(1f),
                        )
                        // The last one stays: without a rendezvous there is no list and no code.
                        if (removable) {
                            val forget = t("Forget this rendezvous")
                            Box(
                                Modifier
                                    .size(TouchTarget)
                                    .clickable(role = Role.Button, onClickLabel = forget) { onRemove(url) }
                                    .semantics { contentDescription = forget },
                                contentAlignment = Alignment.Center,
                            ) {
                                Text("✕", color = colors.textDim, fontSize = 12.sp)
                            }
                        }
                    }
                }
            }
        }
        if (adding) {
            AddRendezvous(servers) { url ->
                onAdd(url)
                adding = false
            }
        }
    }
}

@Composable
private fun AddRendezvous(servers: List<String>, onAdd: (String) -> Unit) {
    val colors = Ember.colors
    var host by rememberSaveable { mutableStateOf("") }
    var port by rememberSaveable { mutableStateOf(RENDEZVOUS_PORT.toString()) }
    var secure by rememberSaveable { mutableStateOf(false) }
    var hostFocused by remember { mutableStateOf(false) }
    val candidate = composeRendezvous(host, secure, port)
    val known = candidate != null && candidate in servers
    val addable = candidate?.takeIf { !known }
    val commit = { addable?.let(onAdd) }
    val shape = RoundedCornerShape(11.dp)
    Column(
        Modifier
            .fillMaxWidth()
            .clip(shape)
            .background(colors.panel)
            .border(1.dp, colors.edge, shape)
            .padding(horizontal = 16.dp, vertical = 14.dp),
        verticalArrangement = Arrangement.spacedBy(8.dp),
    ) {
        Row(horizontalArrangement = Arrangement.spacedBy(6.dp)) {
            Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(4.dp)) {
                ConnectLabel(t("Address"))
                DxTextField(
                    host,
                    { host = it },
                    // A pasted full address fills the other fields once typing is done, as `onchange` does.
                    modifier = Modifier.onFocusChanged { state ->
                        if (hostFocused && !state.isFocused) {
                            splitRendezvous(host)?.let { parts ->
                                parts.secure?.let { secure = it }
                                parts.port?.let { port = it.toString() }
                                host = parts.host
                            }
                        }
                        hostFocused = state.isFocused
                    },
                    placeholder = t("rendezvous.example.com"),
                    fontFamily = MonoFamily,
                    fontSize = 12.5f,
                    keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Uri, imeAction = ImeAction.Done),
                    keyboardActions = KeyboardActions(onDone = { commit() }),
                )
            }
            Column(Modifier.width(88.dp), verticalArrangement = Arrangement.spacedBy(4.dp)) {
                ConnectLabel(t("Port"))
                DxTextField(
                    port,
                    { typed -> port = typed.filter { it in '0'..'9' }.take(5) },
                    placeholder = defaultRendezvousPort(secure).toString(),
                    fontFamily = MonoFamily,
                    fontSize = 12.5f,
                    keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Number, imeAction = ImeAction.Done),
                    keyboardActions = KeyboardActions(onDone = { commit() }),
                )
            }
        }
        Row(verticalAlignment = Alignment.CenterVertically) {
            val tip = t("Only for a rendezvous behind a TLS proxy. Most are not, so leave this off unless its owner says otherwise.")
            val toggle = { on: Boolean ->
                val was = defaultRendezvousPort(secure).toString()
                if (port.isEmpty() || port == was) port = defaultRendezvousPort(on).toString()
                secure = on
            }
            Row(
                Modifier
                    .weight(1f)
                    .heightIn(min = TouchTarget)
                    .clickable(role = Role.Checkbox) { toggle(!secure) }
                    .semantics(mergeDescendants = true) {
                        contentDescription = tip
                        toggleableState = ToggleableState(secure)
                    },
                verticalAlignment = Alignment.CenterVertically,
            ) {
                Checkbox(
                    checked = secure,
                    onCheckedChange = null,
                    colors = CheckboxDefaults.colors(checkedColor = colors.accent, uncheckedColor = colors.border),
                )
                Text(t("Secure connection (wss://)"), color = colors.text, fontSize = 12.sp)
            }
            val pill = RoundedCornerShape(10.dp)
            Box(
                Modifier
                    .sizeIn(minHeight = TouchTarget)
                    .clickable(enabled = addable != null, role = Role.Button) { commit() },
                contentAlignment = Alignment.Center,
            ) {
                Text(
                    t("Add"),
                    color = colors.accent.copy(alpha = if (addable != null) 1f else 0.5f),
                    fontSize = 12.5.sp,
                    fontWeight = FontWeight.Medium,
                    modifier = Modifier.border(1.dp, colors.border, pill).padding(horizontal = 12.dp, vertical = 6.dp),
                )
            }
        }
        val preview = when {
            candidate != null && known -> t("{0} is already in the list", candidate)
            candidate != null -> t("Adds {0}", candidate)
            host.isBlank() -> t("Just the name or IP is enough; the port is filled in.")
            else -> t("That isn't an address")
        }
        Text(preview, color = colors.textDim, fontFamily = MonoFamily, fontSize = 11.sp, maxLines = 1, overflow = TextOverflow.Ellipsis)
    }
}

/** A text button in accent, 48 dp tall to touch. */
@Composable
fun LinkButton(label: String, color: Color = Ember.colors.accent, onClick: () -> Unit) {
    Box(
        Modifier
            .sizeIn(minHeight = TouchTarget, minWidth = TouchTarget)
            .clickable(role = Role.Button, onClick = onClick),
        contentAlignment = Alignment.Center,
    ) {
        Text(label, color = color, fontSize = 12.5.sp, fontWeight = FontWeight.Medium)
    }
}
