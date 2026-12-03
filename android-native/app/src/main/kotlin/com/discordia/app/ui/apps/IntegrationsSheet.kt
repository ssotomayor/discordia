package com.discordia.app.ui.apps

import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.KeyboardActions
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.key
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.text.style.TextDecoration
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.discordia.app.i18n.LocalI18n
import com.discordia.app.i18n.t
import com.discordia.app.model.AppConsent
import com.discordia.app.model.AppInstall
import com.discordia.app.nav.BackEntry
import com.discordia.app.nav.BackPriority
import com.discordia.app.theme.Ember
import com.discordia.app.theme.MonoFamily
import com.discordia.app.ui.components.DxTextField
import com.discordia.app.ui.components.FullSheet
import com.discordia.app.ui.components.TouchTarget
import com.discordia.app.ui.guild.Hint
import com.discordia.app.ui.guild.Section
import com.discordia.app.ui.guild.SectionLabel
import com.discordia.app.ui.guild.SmallAction
import com.discordia.app.ui.settings.CheckRow
import com.discordia.app.ui.workspace.npubOf
import com.discordia.app.ui.workspace.truncatePubkey

/**
 * `IntegrationsDialog` as `.dxf-sheet` draws it on a phone: what is installed, my agents, and an
 * install by key with its consent. App looks, app-to-app calls, blocklists, activity bundles, the
 * access row and the server's offered agents are not exported, so not here.
 */
@Composable
fun IntegrationsSheet(vm: IntegrationsViewModel, guildId: String, onManageAgents: () -> Unit, onClose: () -> Unit) {
    LaunchedEffect(guildId) { vm.attach(guildId) }
    BackEntry(BackPriority.SETTINGS, onBack = onClose)
    val integrations = vm.integrations
    var loaded by remember(guildId) { mutableStateOf(false) }
    LaunchedEffect(integrations == null) {
        if (integrations != null) loaded = true else if (loaded) onClose()
    }
    FullSheet(t("Integrations"), onClose) {
        if (integrations != null) {
            Column(
                Modifier.weight(1f).fillMaxWidth().verticalScroll(rememberScrollState()).padding(12.dp),
                verticalArrangement = Arrangement.spacedBy(16.dp),
            ) {
                Column(verticalArrangement = Arrangement.spacedBy(6.dp)) {
                    SectionLabel(t("Installed"))
                    if (integrations.installs.isEmpty()) Hint(t("Nothing installed. Add an app below by its key."))
                    for (install in integrations.installs) {
                        key(install.botPubkey) {
                            InstalledRow(install, onRemove = { vm.uninstall(install.botPubkey) }, onApprove = { vm.approveUpdate(install.botPubkey) })
                        }
                    }
                }
                MyAgents(vm, onManageAgents)
                InstallForm(vm)
            }
        }
    }
}

@OptIn(ExperimentalLayoutApi::class)
@Composable
private fun InstalledRow(install: AppInstall, onRemove: () -> Unit, onApprove: () -> Unit) {
    val colors = Ember.colors
    val i18n = LocalI18n.current
    Card {
        Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            if (install.icon.isNotEmpty()) Text(install.icon, fontSize = 14.sp)
            Text(install.name, color = colors.text, fontSize = 14.sp, fontWeight = FontWeight.Medium, maxLines = 1, overflow = TextOverflow.Ellipsis, modifier = Modifier.weight(1f))
            install.version?.let { Text(t("v{0}", it.toString()), color = colors.textDim, fontSize = 9.sp, fontFamily = MonoFamily) }
            SmallAction(t("Remove"), colors.danger, bordered = true, onClick = onRemove)
        }
        Text(truncatePubkey(install.botPubkey), color = colors.textDim, fontSize = 10.sp, fontFamily = MonoFamily, maxLines = 1)
        FlowRow(horizontalArrangement = Arrangement.spacedBy(4.dp), verticalArrangement = Arrangement.spacedBy(4.dp)) {
            for (grant in install.permissions) Chip(i18n.label(grant.label), colors.textMuted, Color.White.copy(alpha = 0.04f))
            for (grant in install.intents) {
                if (grant.privileged) Chip(i18n.label(grant.label), colors.warn, colors.warn.copy(alpha = 0.15f)) else Chip(i18n.label(grant.label), colors.accent, colors.accentSoft)
            }
        }
        install.blockedBy?.let { curator ->
            Text(t("On a blocklist this guild follows ({0}). Consider removing it.", truncatePubkey(npubOf(curator))), color = colors.danger, fontSize = 11.sp)
        }
        install.update?.let { update ->
            val shape = RoundedCornerShape(4.dp)
            Column(
                Modifier.fillMaxWidth().clip(shape).background(colors.warn.copy(alpha = 0.15f)).border(1.dp, colors.warn.copy(alpha = 0.4f), shape).padding(8.dp),
                verticalArrangement = Arrangement.spacedBy(4.dp),
            ) {
                Text(t("Version {0} asks for more:", update.version.toString()), color = colors.warn, fontSize = 11.sp, fontWeight = FontWeight.SemiBold)
                for (line in update.asksMore) Text("• $line", color = colors.text, fontSize = 11.sp)
                SmallAction(t("Approve update"), colors.warn, bordered = true, onClick = onApprove)
            }
        }
    }
}

/** `MyAgentsSection`: my agents, each added through the same consent as any app. */
@Composable
private fun MyAgents(vm: IntegrationsViewModel, onManage: () -> Unit) {
    val colors = Ember.colors
    val i18n = LocalI18n.current
    val agents = vm.agents
    Column(verticalArrangement = Arrangement.spacedBy(4.dp)) {
        Row(verticalAlignment = Alignment.CenterVertically) {
            SectionLabel(t("Your agents"), Modifier.weight(1f))
            SmallAction(t("Manage"), colors.accent, bordered = false, onClick = onManage)
        }
        if (agents.mine.isEmpty()) Hint(t("You have no agents yet."))
        for (agent in agents.mine) {
            Row(Modifier.fillMaxWidth().heightIn(min = TouchTarget), verticalAlignment = Alignment.CenterVertically) {
                Column(Modifier.weight(1f)) {
                    Text(agent.name, color = colors.text, fontSize = 12.sp, maxLines = 1, overflow = TextOverflow.Ellipsis)
                    Text(agent.model, color = colors.textDim, fontSize = 10.sp, maxLines = 1, overflow = TextOverflow.Ellipsis)
                }
                if (agent.installed) {
                    Text(t("Installed"), color = colors.textDim, fontSize = 10.sp)
                } else {
                    SmallAction(t("Add here"), colors.accent, bordered = true, enabled = agents.canAddHere) { vm.addAgent(agent.pubkey) }
                }
            }
        }
        vm.agentError?.let { Hint(i18n.message(it), colors.danger) }
        vm.agentConsent?.let { ConsentCard(it) { vm.installAgent(it) } }
    }
}

/** `InstallForm`: look up a key on the host and the relays, then its consent; or the manual install. */
@Composable
private fun InstallForm(vm: IntegrationsViewModel) {
    val colors = Ember.colors
    val i18n = LocalI18n.current
    Section {
        SectionLabel(t("Install an app"))
        Row(horizontalArrangement = Arrangement.spacedBy(8.dp), verticalAlignment = Alignment.CenterVertically) {
            DxTextField(
                value = vm.key,
                onValueChange = vm::typeKey,
                modifier = Modifier.weight(1f),
                placeholder = t("npub1… or hex key"),
                fontFamily = MonoFamily,
                fontSize = 12f,
                keyboardOptions = KeyboardOptions(imeAction = ImeAction.Search),
                keyboardActions = KeyboardActions(onSearch = { vm.lookUp() }),
            )
            SmallAction(t("Look up"), colors.accent, bordered = true, onClick = vm::lookUp)
        }
        vm.keyError?.let { Hint(i18n.message(it), colors.danger) }
        when (val view = lookupView(vm.integrations?.lookup)) {
            null -> Unit
            is LookupView.Note -> Hint(if (view.argument != null) t(view.text, view.argument) else t(view.text))
            is LookupView.Consent -> ConsentCard(view.consent) { vm.install(view.consent) }
        }
        Text(
            if (vm.manualOpen) t("Hide manual install") else t("Install a bot without a manifest"),
            color = colors.textDim,
            fontSize = 10.sp,
            textDecoration = TextDecoration.Underline,
            modifier = Modifier.heightIn(min = TouchTarget).clickable(role = Role.Button, onClick = vm::toggleManual).padding(vertical = 14.dp),
        )
        if (vm.manualOpen) ManualInstall(vm)
    }
}

/** `ManualInstall`: a key, a name, the boxes; a privileged event says what it reads before it is granted. */
@Composable
private fun ManualInstall(vm: IntegrationsViewModel) {
    val colors = Ember.colors
    val i18n = LocalI18n.current
    val integrations = vm.integrations ?: return
    Section {
        SectionLabel(t("Install without a manifest"))
        DxTextField(vm.manualKey, vm::typeManualKey, placeholder = t("Bot public key (64 hex chars)"), fontFamily = MonoFamily, fontSize = 12f)
        DxTextField(
            vm.manualName,
            { if (it.length <= MANUAL_NAME_CHARS) vm.typeManualName(it) },
            placeholder = t("Display name (e.g. PingBot)"),
            fontSize = 12f,
        )
        SectionLabel(t("Permissions"), Modifier.padding(top = 4.dp))
        for (grant in integrations.installable) {
            Column {
                CheckRow(i18n.label(grant.label), grant.permission in vm.manualPermissions, { vm.togglePermission(grant.permission) }, size = 12f)
                Text(i18n.label(grant.description), color = colors.textDim, fontSize = 11.sp, modifier = Modifier.padding(start = 52.dp))
            }
        }
        SectionLabel(t("Events (intents)"), Modifier.padding(top = 4.dp))
        for (grant in integrations.intents) {
            Row(verticalAlignment = Alignment.CenterVertically) {
                CheckRow(i18n.label(grant.label), grant.intent in vm.manualIntents, { vm.toggleIntent(grant.intent) }, Modifier.weight(1f), size = 12f)
                if (grant.privileged) Chip(t("Privileged").uppercase(), colors.warn, colors.warn.copy(alpha = 0.15f))
            }
        }
        vm.manualError?.let { Hint(i18n.message(it), colors.danger) }
        if (vm.confirming) {
            val shape = RoundedCornerShape(4.dp)
            Column(
                Modifier.fillMaxWidth().clip(shape).background(colors.warn.copy(alpha = 0.15f)).border(1.dp, colors.warn.copy(alpha = 0.4f), shape).padding(8.dp),
                verticalArrangement = Arrangement.spacedBy(4.dp),
            ) {
                Text(t("This bot will be able to read:"), color = colors.warn, fontSize = 11.sp, fontWeight = FontWeight.SemiBold)
                for (grant in integrations.intents.filter { it.privileged && it.intent in vm.manualIntents }) {
                    Text(readsLine(grant.intent)?.let { t(it) } ?: "• —", color = colors.text, fontSize = 11.sp)
                }
                Text(t("Uninstalling later stops the delivery, not what was already read."), color = colors.textMuted, fontSize = 10.sp)
            }
        }
        SmallAction(
            if (vm.confirming) t("Grant and install") else t("Install"),
            if (vm.confirming) colors.warn else colors.accent,
            bordered = true,
            onClick = vm::submitManual,
        )
        if (vm.confirming) SmallAction(t("Cancel"), colors.textDim, bordered = false, onClick = vm::cancelConfirm)
    }
}

/** `AppConsent`: exactly what Approve and install grants, and what to know first. */
@Composable
internal fun ConsentCard(consent: AppConsent, onApprove: () -> Unit) {
    val colors = Ember.colors
    val i18n = LocalI18n.current
    Card {
        Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            Text(consent.icon, fontSize = 18.sp)
            Column(Modifier.weight(1f)) {
                Text(consent.name, color = colors.text, fontSize = 14.sp, fontWeight = FontWeight.Medium, maxLines = 1, overflow = TextOverflow.Ellipsis)
                Text(
                    t("{0} · v{1}", truncatePubkey(consent.npub), consent.version.toString()),
                    color = colors.textDim,
                    fontSize = 10.sp,
                    fontFamily = MonoFamily,
                    maxLines = 1,
                )
            }
        }
        if (consent.description.isNotEmpty()) Text(consent.description, color = colors.textMuted, fontSize = 11.sp)
        SectionLabel(t("It asks to"))
        for (line in consentLines(consent)) {
            when (line) {
                is ConsentLine.Grant -> Text("• " + i18n.label(line.label), color = colors.text, fontSize = 11.sp)
                is ConsentLine.Receive -> Text(t("• Receive: {0}", line.label), color = if (line.privileged) colors.warn else colors.text, fontSize = 11.sp)
                is ConsentLine.Activity -> Text(t("• Activity: {0}", line.label), color = colors.text, fontSize = 11.sp)
                is ConsentLine.Players -> Text(t("• Activity for up to {0} players", line.count.toString()), color = colors.text, fontSize = 11.sp)
                ConsentLine.Nothing -> Text(t("Nothing beyond appearing in the member list"), color = colors.textDim, fontSize = 11.sp)
            }
        }
        if (consent.commands.isNotEmpty()) Text(t("Buttons: ") + consent.commands.joinToString(", "), color = colors.textDim, fontSize = 10.sp)
        if (consent.unreachable) Text(t("This app connects by itself, but this server has no address it could dial."), color = colors.warn, fontSize = 11.sp)
        consent.agent?.let { Text(t("An AI agent: what it reads is sent to {0} ({1}) by whoever runs it.", it.provider, it.model), color = colors.warn, fontSize = 11.sp) }
        if (consent.privileged) {
            Text(
                t("Highlighted items let it read what members write or who comes and goes. Uninstalling later stops the delivery, not what was already read."),
                color = colors.warn,
                fontSize = 10.sp,
            )
        }
        Text(t("A later version that asks for more waits for your approval."), color = colors.textDim, fontSize = 10.sp)
        consent.blockedBy?.let { curator ->
            Text(t("This app is on a blocklist this guild follows ({0}), so it can't be installed.", truncatePubkey(npubOf(curator))), color = colors.danger, fontSize = 11.sp)
        }
        SmallAction(
            t("Approve and install"),
            if (consent.privileged) colors.warn else colors.accent,
            bordered = true,
            enabled = consent.blockedBy == null,
            onClick = onApprove,
        )
    }
}

@Composable
private fun Card(content: @Composable ColumnScope.() -> Unit) {
    val shape = RoundedCornerShape(6.dp)
    Column(
        Modifier.fillMaxWidth().clip(shape).border(1.dp, Ember.colors.border, shape).padding(10.dp),
        verticalArrangement = Arrangement.spacedBy(6.dp),
        content = content,
    )
}

@Composable
private fun Chip(text: String, color: Color, fill: Color) {
    Text(
        text,
        color = color,
        fontSize = 9.sp,
        modifier = Modifier.clip(RoundedCornerShape(4.dp)).background(fill).padding(horizontal = 6.dp, vertical = 1.dp),
    )
}

/** `maxlength: 32` on the display name. */
private const val MANUAL_NAME_CHARS = 32
