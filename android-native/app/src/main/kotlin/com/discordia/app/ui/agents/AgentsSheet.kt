package com.discordia.app.ui.agents

import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.key
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.selected
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.discordia.app.i18n.t
import com.discordia.app.model.AgentEditor
import com.discordia.app.model.AgentForm
import com.discordia.app.model.AgentLight
import com.discordia.app.model.ServerAgentEditor
import com.discordia.app.nav.BackEntry
import com.discordia.app.nav.BackPriority
import com.discordia.app.theme.Ember
import com.discordia.app.theme.MonoFamily
import com.discordia.app.ui.components.DxTextField
import com.discordia.app.ui.components.FullSheet
import com.discordia.app.ui.components.TouchTarget
import com.discordia.app.ui.guild.Hint
import com.discordia.app.ui.guild.SectionLabel
import com.discordia.app.ui.guild.SmallAction
import com.discordia.app.ui.profile.CropEditorFor
import com.discordia.app.ui.settings.CheckRow

/**
 * `AgentsDialog` on a phone: the list above, at most 38% of the sheet, and the chosen agent's editor
 * below. Mounted over Home and a server alike; the server half is the operator's.
 */
@Composable
fun AgentsSheet(vm: AgentsViewModel) {
    LaunchedEffect(Unit) { vm.attach() }
    BackEntry(BackPriority.SETTINGS, onBack = vm::close)
    BackEntry(BackPriority.SETTINGS, enabled = vm.crop != null, onBack = vm::closeCrop)
    val colors = Ember.colors
    Box(Modifier.fillMaxSize()) {
        FullSheet(t("Agents"), vm::close) {
            BoxWithConstraints(Modifier.weight(1f).fillMaxWidth()) {
                val listHeight = maxHeight * 0.38f
                Column(Modifier.fillMaxSize()) {
                    AgentList(vm, Modifier.heightIn(max = listHeight))
                    Box(Modifier.fillMaxWidth().height(1.dp).background(colors.border))
                    Column(
                        Modifier.weight(1f).fillMaxWidth().verticalScroll(rememberScrollState()).padding(16.dp),
                        verticalArrangement = Arrangement.spacedBy(12.dp),
                    ) {
                        val pick = vm.pick
                        val form = vm.form
                        when {
                            pick == null -> Intro(vm.panel.operator)
                            form == null -> Unit
                            pick is AgentPick.Mine -> vm.editor?.let { editor -> key(pick) { MineEditor(vm, pick, editor, form) } }
                            pick is AgentPick.OnServer -> vm.serverEditor?.let { editor -> key(pick) { ServerEditor(vm, pick, editor, form) } }
                            else -> Unit
                        }
                    }
                }
            }
        }
        vm.crop?.let { (path, shape) ->
            key(path) {
                CropEditorFor(
                    vm.core,
                    path,
                    shape,
                    crop = { rect -> vm.core.profilePicture(path, shape, rect) },
                    onCancel = vm::closeCrop,
                    onApply = { value: String -> vm.cropped(shape, value) },
                )
            }
        }
    }
}

@Composable
private fun AgentList(vm: AgentsViewModel, modifier: Modifier) {
    val colors = Ember.colors
    val panel = vm.panel
    Column(modifier.fillMaxWidth()) {
        Column(Modifier.weight(1f, fill = false).verticalScroll(rememberScrollState()).padding(8.dp), verticalArrangement = Arrangement.spacedBy(4.dp)) {
            if (panel.operator) SectionLabel(t("On this device"), Modifier.padding(horizontal = 8.dp, vertical = 4.dp))
            for (agent in panel.mine) {
                ListRow(agent.name, agent.light, vm.pick == AgentPick.Mine(agent.pubkey)) { vm.choose(AgentPick.Mine(agent.pubkey)) }
            }
            if (panel.operator) {
                SectionLabel(t("On this server"), Modifier.padding(horizontal = 8.dp, vertical = 4.dp))
                for (agent in panel.server) {
                    ListRow(agent.name, serverLight(agent.online), vm.pick == AgentPick.OnServer(agent.pubkey)) { vm.choose(AgentPick.OnServer(agent.pubkey)) }
                }
            }
        }
        Box(Modifier.fillMaxWidth().height(1.dp).background(colors.border))
        Column(Modifier.fillMaxWidth().padding(8.dp), verticalArrangement = Arrangement.spacedBy(4.dp)) {
            SmallAction(t("New agent"), colors.accent, bordered = true) { vm.choose(AgentPick.Mine(null)) }
            if (panel.operator) SmallAction(t("New server agent"), colors.accent, bordered = true) { vm.choose(AgentPick.OnServer(null)) }
        }
    }
}

@Composable
private fun ListRow(name: String, light: AgentLight, chosen: Boolean, onClick: () -> Unit) {
    val colors = Ember.colors
    Row(
        Modifier
            .fillMaxWidth()
            .heightIn(min = TouchTarget)
            .clip(RoundedCornerShape(4.dp))
            .background(if (chosen) colors.accentSoft else Color.Transparent)
            .clickable(role = Role.Button, onClick = onClick)
            .semantics { selected = chosen }
            .padding(horizontal = 8.dp),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(8.dp),
    ) {
        Light(light)
        Text(name, color = colors.text, fontSize = 12.sp, maxLines = 1, overflow = TextOverflow.Ellipsis)
    }
}

@Composable
private fun Intro(operator: Boolean) {
    Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
        Hint(t("An agent is an app whose replies come from an AI model you choose. It answers when someone mentions it, replies to it, or uses /ask."))
        Hint(t("It runs on this device while Discordia is open, with your API key, which never leaves this device. A guild admin adds it from that guild's Integrations."))
        if (operator) Hint(t("As this server's operator you can also run agents inside the server, so they stay online when your app is closed."))
    }
}

/** What members are told, while the form still names the provider it was saved with. */
private fun disclosedFor(form: AgentForm, saved: AgentForm, disclosed: String): String? =
    disclosed.takeIf { form.preset == saved.preset && form.baseUrl.trim() == saved.baseUrl.trim() }

/** `AgentEditor`: one of mine. A stored key is never shown, only that one is set. */
@Composable
private fun MineEditor(vm: AgentsViewModel, pick: AgentPick.Mine, editor: AgentEditor, form: AgentForm) {
    val colors = Ember.colors
    val isNew = pick.pubkey == null
    val row = vm.panel.mine.firstOrNull { it.pubkey == pick.pubkey }
    AgentFields(vm, form, vm.panel.presets, editor.keyPlaceholder, disclosedFor(form, editor.form, editor.disclosed))
    LookFields(vm, form)
    CheckRow(t("Answer my direct messages"), form.answerDms, { on -> vm.edit { it.copy(answerDms = on) } }, size = 12f)
    if (form.answerDms) {
        Labelled(t("Others it answers, one key per line")) {
            DxTextField(
                form.dmAllow,
                { typed -> vm.edit { it.copy(dmAllow = typed) } },
                placeholder = "npub1…",
                singleLine = false,
                minLines = 2,
                fontFamily = MonoFamily,
                fontSize = 12f,
            )
            Hint(t("It ignores everyone else. It reads and answers over your DM relays while this app is open."))
        }
    }
    Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(6.dp)) {
        SmallAction(if (isNew) t("Create") else t("Save"), colors.accent, bordered = true, enabled = !vm.busy, onClick = vm::save)
        if (!isNew && row != null) {
            if (row.answerDms) SmallAction(t("Message it"), colors.accent, bordered = true, onClick = vm::message)
            if (row.enabled) {
                SmallAction(t("Pause"), colors.accent, bordered = true) { vm.setEnabled(false) }
            } else {
                SmallAction(t("Resume"), colors.accent, bordered = true) { vm.setEnabled(true) }
            }
        }
        Box(Modifier.weight(1f))
        if (!isNew) DeleteButton(vm)
    }
    if (vm.confirmDelete) Hint(t("Its keys are erased from this device. Guilds that installed it keep it until an admin uninstalls it."))
    TryIt(vm)
    if (!isNew) {
        Column(verticalArrangement = Arrangement.spacedBy(4.dp)) {
            Box(Modifier.fillMaxWidth().height(1.dp).background(colors.border))
            SectionLabel(t("Where it runs"))
            val runs = row?.runs ?: editor.runs
            if (runs.isEmpty()) Hint(t("Nowhere yet. Open a guild's Integrations to add it there."))
            for (run in runs) {
                Row(Modifier.fillMaxWidth().heightIn(min = TouchTarget), verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                    Light(run.light)
                    Column(Modifier.weight(1f)) {
                        Text(run.label, color = colors.text, fontSize = 12.sp, maxLines = 1, overflow = TextOverflow.Ellipsis)
                        Text(run.status, color = colors.textDim, fontSize = 10.sp, maxLines = 1, overflow = TextOverflow.Ellipsis)
                    }
                    if (stoppable(run.place)) SmallAction(t("Stop here"), colors.textDim, bordered = false) { vm.stopOn(run.place) }
                }
            }
        }
    }
}

/** `ServerAgentEditor`: the operator's, run inside the server; its key goes up once and never comes back. */
@Composable
private fun ServerEditor(vm: AgentsViewModel, pick: AgentPick.OnServer, editor: ServerAgentEditor, form: AgentForm) {
    val colors = Ember.colors
    val isNew = pick.pubkey == null
    Hint(t("Runs inside this server, so it stays online when your app is closed. The server keeps its key and never sends it back."))
    editor.status?.let { status ->
        Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            Light(serverLight(editor.online))
            Text(status, color = colors.text, fontSize = 11.sp)
        }
    }
    AgentFields(vm, form, vm.panel.serverPresets, editor.keyPlaceholder, disclosedFor(form, editor.form, editor.disclosed))
    LookFields(vm, form)
    Labelled(t("Guilds")) {
        if (editor.manageable.isEmpty()) Hint(t("Only guilds you manage are listed."))
        for (guild in editor.manageable) {
            CheckRow(guild.name, guild.guildId in vm.guilds, { on -> vm.toggleGuild(guild.guildId, on) }, size = 12f)
        }
    }
    CheckRow(t("Offer it to other guilds' admins"), vm.offered, vm::offerToOthers, size = 12f)
    if (vm.offered) {
        Labelled(t("Tokens per guild per day (0 for no limit)")) {
            CountField(vm.guildDailyTokens, min = 0L, onValue = vm::typeGuildTokens)
        }
    }
    Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(6.dp)) {
        SmallAction(if (isNew) t("Create") else t("Save"), colors.accent, bordered = true, enabled = !vm.busy, onClick = vm::save)
        Box(Modifier.weight(1f))
        if (!isNew) DeleteButton(vm)
    }
    TryIt(vm)
}

@Composable
private fun DeleteButton(vm: AgentsViewModel) {
    val colors = Ember.colors
    if (vm.confirmDelete) {
        SmallAction(t("Delete for good"), colors.danger, bordered = true, onClick = vm::delete)
    } else {
        SmallAction(t("Delete"), colors.accent, bordered = true, onClick = vm::askDelete)
    }
}
