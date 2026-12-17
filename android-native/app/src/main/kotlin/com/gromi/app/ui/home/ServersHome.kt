package com.gromi.app.ui.home

import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.imePadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.safeDrawing
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.sizeIn
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.layout.windowInsetsPadding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.KeyboardActions
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.foundation.text.selection.SelectionContainer
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Icon
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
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
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.liveRegion
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import com.gromi.app.i18n.LocalI18n
import com.gromi.app.i18n.t
import com.gromi.app.model.LastSession
import com.gromi.app.theme.DisplayFamily
import com.gromi.app.theme.DisplayTracking
import com.gromi.app.theme.Ember
import com.gromi.app.theme.MonoFamily
import com.gromi.app.theme.colorMix
import com.gromi.app.ui.components.BottomSheet
import com.gromi.app.ui.components.ButtonTone
import com.gromi.app.ui.components.CodeField
import com.gromi.app.ui.components.DxIcons
import com.gromi.app.ui.components.DxTextField
import com.gromi.app.ui.components.FieldAction
import com.gromi.app.ui.components.FieldShape
import com.gromi.app.ui.components.GromiMark
import com.gromi.app.ui.components.GroupedRow
import com.gromi.app.ui.components.IconAction
import com.gromi.app.ui.components.MarkKind
import com.gromi.app.ui.components.PrimaryButton
import com.gromi.app.ui.components.RowChevron
import com.gromi.app.ui.components.ScreenTitle
import com.gromi.app.ui.components.SectionLabel
import com.gromi.app.ui.components.SwitchRow
import com.gromi.app.ui.components.ToneButton
import com.gromi.app.ui.components.TouchTarget

/**
 * The Servers tab with no session: the last server first, then a code from a friend, then the
 * public ones. Rendezvous servers and a typed address wait in the Advanced sheet.
 */
@Composable
fun ServersHome(vm: HomeViewModel, modifier: Modifier = Modifier) {
    val colors = Ember.colors
    val core = vm.core
    val last by core.lastSession.collectAsStateWithLifecycle()
    val sessionError by core.connectError.collectAsStateWithLifecycle()
    val rendezvous by core.rendezvousServers.collectAsStateWithLifecycle()
    var advanced by rememberSaveable { mutableStateOf(false) }
    val error = vm.formError ?: sessionError
    val firstVisit = last == null && directoryState(vm.directory, rendezvous.size) == DirectoryState.Empty

    Box(modifier.fillMaxSize()) {
        Column(Modifier.fillMaxSize().windowInsetsPadding(WindowInsets.safeDrawing).imePadding()) {
            if (firstVisit) GromiMark(MarkKind.Full, Modifier.padding(start = 20.dp, top = 16.dp).size(72.dp))
            ScreenTitle(t("Servers"))
            val scroll = rememberScrollState()
            // The failure is drawn near the top; an Enter far down the list must not fail out of sight.
            LaunchedEffect(error) { if (error != null) scroll.animateScrollTo(0) }
            Column(
                Modifier.weight(1f).fillMaxWidth().verticalScroll(scroll),
                horizontalAlignment = Alignment.CenterHorizontally,
            ) {
                Column(
                    Modifier.widthIn(max = 706.dp).fillMaxWidth().padding(start = 16.dp, end = 16.dp, bottom = 20.dp),
                    verticalArrangement = Arrangement.spacedBy(18.dp),
                ) {
                    if (firstVisit) {
                        Text(
                            t("Servers are run by people, often on their own computer. Join with the code a friend gives you."),
                            color = colors.textMuted,
                            fontSize = 14.sp,
                            lineHeight = 21.sp,
                            modifier = Modifier.padding(horizontal = 4.dp),
                        )
                    }
                    last?.let { LastSessionCard(it, onReconnect = vm::reconnect) }
                    JoinWithCode(vm, rendezvous, last, failed = vm.codeRefused && vm.formError != null)
                    error?.let { key(it) { ConnectionErrorPanel(it, vm::copy) } }
                    BrowseServers(vm, rendezvous)
                    GroupedRow(
                        t("Advanced connection"),
                        icon = DxIcons.Sliders,
                        subtitle = t("Signposts · connect by address"),
                        onClick = { advanced = true },
                        modifier = Modifier.clip(FieldShape),
                    ) { RowChevron() }
                }
            }
        }
        if (advanced) {
            AdvancedSheet(
                vm,
                rendezvous,
                onConnect = {
                    advanced = false
                    vm.submitAddress()
                },
                onClose = { advanced = false },
            )
        }
    }
}

@Composable
private fun JoinWithCode(vm: HomeViewModel, rendezvous: List<String>, last: LastSession?, failed: Boolean) {
    val colors = Ember.colors
    val ready = !vm.lookingUp && joinBy("", vm.code, rendezvous) == JoinBy.Code
    Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
        SectionLabel(t("Join with a code"))
        CodeField(
            vm.code,
            vm::editCode,
            modifier = if (failed) Modifier.border(1.dp, colors.danger, FieldShape) else Modifier,
            placeholder = t("purple-fox-42 or a server name"),
            label = t("Join with a code"),
            keyboardOptions = KeyboardOptions(imeAction = ImeAction.Go),
            keyboardActions = KeyboardActions(onGo = { if (ready) vm.submitCode() }),
        ) {
            FieldAction(DxIcons.ArrowRight, t("Connect"), vm::submitCode, enabled = ready || vm.lookingUp, filled = true, busy = vm.lookingUp)
        }
        val hint = when {
            vm.lookingUp -> t("Looking up the code…")
            ready -> null
            last != null -> t("Enter a code above, or reconnect to {0}.", last.label)
            else -> t("Enter a code above to connect.")
        }
        if (hint != null) {
            Text(
                hint,
                color = if (vm.lookingUp) colors.textMuted else colors.textDim,
                fontSize = 12.sp,
                lineHeight = 17.sp,
                modifier = Modifier.semantics { liveRegion = LiveRegionMode.Polite },
            )
        }
    }
}

@Composable
private fun LastSessionCard(session: LastSession, onReconnect: () -> Unit) {
    val colors = Ember.colors
    val shape = RoundedCornerShape(18.dp)
    Row(
        Modifier
            .fillMaxWidth()
            .clip(shape)
            .background(colors.panel2)
            .border(1.dp, colors.edgeStrong, shape)
            .padding(start = 14.dp, top = 12.dp, end = 12.dp, bottom = 12.dp),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(12.dp),
    ) {
        val tile = RoundedCornerShape(12.dp)
        Box(
            Modifier.size(44.dp).clip(tile).background(colors.bg2).border(1.dp, colors.edgeStrong, tile),
            contentAlignment = Alignment.Center,
        ) {
            Text(initials(session.label), color = colors.textMuted, fontFamily = MonoFamily, fontSize = 13.sp, fontWeight = FontWeight.SemiBold)
        }
        Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(2.dp)) {
            SectionLabel(t("Last session"))
            Text(session.label, color = colors.text, fontSize = 15.sp, fontWeight = FontWeight.SemiBold, maxLines = 1, overflow = TextOverflow.Ellipsis)
        }
        ToneButton(t("Reconnect"), onReconnect, tone = ButtonTone.Soft)
    }
}

/** `ConnectionErrorPanel`: the explanation, the diagnostics folded under it, and a way to copy both. */
@Composable
fun ConnectionErrorPanel(message: String, onCopy: (String) -> Boolean) {
    val colors = Ember.colors
    val (explanation, details) = remember(message) { splitDiagnostics(message) }
    var copied by remember(message) { mutableStateOf<Boolean?>(null) }
    var open by rememberSaveable(message) { mutableStateOf(false) }
    val i18n = LocalI18n.current
    Column(
        Modifier
            .fillMaxWidth()
            .clip(FieldShape)
            .background(colorMix(colors.danger, 0.07f, Color.Transparent, 0f))
            .border(1.dp, colorMix(colors.danger, 0.4f, Color.Transparent, 0f), FieldShape)
            .padding(start = 14.dp, top = 12.dp, end = 10.dp, bottom = 6.dp)
            .semantics { liveRegion = LiveRegionMode.Assertive },
        verticalArrangement = Arrangement.spacedBy(4.dp),
    ) {
        Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            Icon(DxIcons.UpdateError, contentDescription = null, tint = colors.danger, modifier = Modifier.padding(top = 1.dp).size(18.dp))
            SelectionContainer(Modifier.weight(1f)) {
                Text(i18n.message(explanation), color = colors.danger, fontSize = 13.sp, lineHeight = 19.sp)
            }
        }
        Row(verticalAlignment = Alignment.CenterVertically) {
            if (details.isNotEmpty()) {
                Row(
                    Modifier
                        .heightIn(min = TouchTarget)
                        .clip(RoundedCornerShape(9.dp))
                        .clickable(role = Role.Button) { open = !open }
                        .padding(end = 8.dp),
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.spacedBy(4.dp),
                ) {
                    Icon(if (open) DxIcons.ChevronDown else DxIcons.ChevronRight, contentDescription = null, tint = colors.textMuted, modifier = Modifier.size(18.dp))
                    Text(t("Diagnostic details"), color = colors.textMuted, fontSize = 12.5.sp, fontWeight = FontWeight.Medium)
                }
            }
            Box(Modifier.weight(1f))
            ToneButton(
                if (copied == true) t("Copied") else t("Copy"),
                onClick = { copied = onCopy(message) },
                modifier = Modifier.semantics { contentDescription = if (copied == true) i18n.t("Copied") else i18n.t("Copy diagnostics") },
            )
        }
        if (open && details.isNotEmpty()) {
            SelectionContainer {
                Text(
                    details,
                    color = colors.textMuted,
                    fontFamily = MonoFamily,
                    fontSize = 11.5.sp,
                    lineHeight = 17.sp,
                    modifier = Modifier.heightIn(max = 320.dp).verticalScroll(rememberScrollState()).padding(bottom = 6.dp),
                )
            }
        }
        if (copied == false) {
            Text(t("Couldn't copy. Select the text above and copy it manually."), color = colors.danger, fontSize = 12.sp, modifier = Modifier.padding(bottom = 6.dp))
        }
    }
}

/** Where codes are looked up, and the way straight to a gateway: what most people never open. */
@Composable
private fun AdvancedSheet(vm: HomeViewModel, rendezvous: List<String>, onConnect: () -> Unit, onClose: () -> Unit) {
    val colors = Ember.colors
    val core = vm.core
    BottomSheet(onDismiss = onClose) {
        Row(Modifier.fillMaxWidth().padding(start = 20.dp, end = 8.dp), verticalAlignment = Alignment.CenterVertically) {
            Text(
                t("Advanced connection"),
                color = colors.text,
                fontFamily = DisplayFamily,
                letterSpacing = DisplayTracking,
                fontWeight = FontWeight.Bold,
                fontSize = 20.sp,
                modifier = Modifier.weight(1f).semantics { heading() },
            )
            IconAction(DxIcons.Close, t("Close"), onClose, iconSize = 22.dp)
        }
        Column(Modifier.padding(start = 18.dp, end = 18.dp, top = 6.dp, bottom = 12.dp), verticalArrangement = Arrangement.spacedBy(22.dp)) {
            RendezvousList(rendezvous, onAdd = core::addRendezvous, onRemove = core::removeRendezvous)
            Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
                SectionLabel(t("Connect by address"))
                CodeField(
                    vm.address,
                    vm::editAddress,
                    placeholder = t("quic://… from the host, or wss://…"),
                    label = t("Server address"),
                    mono = true,
                    keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Uri, imeAction = ImeAction.Go),
                    keyboardActions = KeyboardActions(onGo = { if (vm.address.isNotBlank()) onConnect() }),
                ) {
                    FieldAction(DxIcons.ArrowRight, t("Connect"), onConnect, enabled = vm.address.isNotBlank() && !vm.lookingUp, filled = true)
                }
                Text(
                    t("Connects straight to a gateway, ignoring the code and the directory. A quic:// address is what a host copies from their banner; wss:// is a server behind a TLS proxy. Plain ws:// works only on this machine."),
                    color = colors.textDim,
                    fontSize = 12.sp,
                    lineHeight = 18.sp,
                )
            }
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
            SectionLabel(t("Signposts"), Modifier.weight(1f))
            LinkButton(if (adding) t("Cancel") else t("+ Add")) { adding = !adding }
        }
        Text(
            t("The public list gathers every one of these, and a code is looked up in all of them. A server of your own is published on one."),
            color = colors.textMuted,
            fontSize = 12.5.sp,
            lineHeight = 19.sp,
        )
        for (url in servers) {
            key(url) {
                val shape = RoundedCornerShape(12.dp)
                Row(
                    Modifier
                        .fillMaxWidth()
                        .clip(shape)
                        .background(colors.panel2)
                        .border(1.dp, colors.edgeStrong, shape)
                        .heightIn(min = 50.dp)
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
                    if (removable) IconAction(DxIcons.Close, t("Forget this Signpost"), { onRemove(url) }, tint = colors.textDim, iconSize = 16.dp)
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
    Column(
        Modifier
            .fillMaxWidth()
            .clip(FieldShape)
            .background(colors.bgSolid)
            .border(1.dp, colors.border, FieldShape)
            .padding(12.dp),
        verticalArrangement = Arrangement.spacedBy(8.dp),
    ) {
        Column(verticalArrangement = Arrangement.spacedBy(4.dp)) {
            SectionLabel(t("Address"))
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
        Column(verticalArrangement = Arrangement.spacedBy(4.dp)) {
            SectionLabel(t("Port"))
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
        SwitchRow(
            t("Secure connection (wss://)"),
            checked = secure,
            onCheckedChange = { on ->
                val was = defaultRendezvousPort(secure).toString()
                if (port.isEmpty() || port == was) port = defaultRendezvousPort(on).toString()
                secure = on
            },
            subtitle = t("Only for a Signpost behind a TLS proxy. Most are not, so leave this off unless its owner says otherwise."),
            modifier = Modifier.clip(RoundedCornerShape(10.dp)),
        )
        val preview = when {
            candidate != null && known -> t("{0} is already in the list", candidate)
            candidate != null -> t("Adds {0}", candidate)
            host.isBlank() -> t("Just the name or IP is enough; the port is filled in.")
            else -> t("That isn't an address")
        }
        Text(preview, color = colors.textDim, fontFamily = MonoFamily, fontSize = 11.sp, lineHeight = 16.sp)
        PrimaryButton(t("Add"), onClick = { commit() }, enabled = addable != null)
    }
}

/** A text button in accent, 48 dp tall to touch. */
@Composable
fun LinkButton(label: String, color: Color = Ember.colors.accent, onClick: () -> Unit) {
    Box(
        Modifier
            .sizeIn(minHeight = TouchTarget, minWidth = TouchTarget)
            .clip(RoundedCornerShape(10.dp))
            .clickable(role = Role.Button, onClick = onClick)
            .padding(horizontal = 8.dp),
        contentAlignment = Alignment.Center,
    ) {
        Text(label, color = color, fontSize = 12.5.sp, fontWeight = FontWeight.SemiBold)
    }
}
