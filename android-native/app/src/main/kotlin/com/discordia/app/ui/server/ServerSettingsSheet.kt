package com.discordia.app.ui.server

import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.selection.selectable
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.RadioButton
import androidx.compose.material3.RadioButtonDefaults
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.alpha
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.selected
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.discordia.app.i18n.LocalI18n
import com.discordia.app.i18n.t
import com.discordia.app.model.AppsPolicy
import com.discordia.app.model.ServerSettingsForm
import com.discordia.app.model.ServerSettingsSnapshot
import com.discordia.app.nav.BackEntry
import com.discordia.app.nav.BackPriority
import com.discordia.app.theme.Ember
import com.discordia.app.theme.MonoFamily
import com.discordia.app.ui.components.PrimaryButton
import com.discordia.app.ui.components.DxTextField
import com.discordia.app.ui.components.FullSheet
import com.discordia.app.ui.components.TouchTarget
import com.discordia.app.ui.guild.Hint
import com.discordia.app.ui.guild.SectionLabel
import com.discordia.app.ui.guild.SmallAction
import com.discordia.app.ui.settings.CheckRow
import com.discordia.app.ui.settings.SelectField

/**
 * `ServerSettingsDialog` on a phone: the sections a strip across the top. A field the launch
 * configuration set is shown and cannot be edited here. Operator of a live session only.
 */
@Composable
fun ServerSettingsSheet(vm: ServerSettingsViewModel) {
    LaunchedEffect(Unit) { vm.attach() }
    BackEntry(BackPriority.SETTINGS, onBack = vm::close)
    val snapshot = vm.snapshot
    var loaded by remember { mutableStateOf(false) }
    LaunchedEffect(snapshot == null) {
        if (snapshot != null) loaded = true else if (loaded) vm.close()
    }
    FullSheet(t("Server Settings"), vm::close) {
        Sections(vm.section, vm::showSection)
        Column(
            Modifier.weight(1f).fillMaxWidth().verticalScroll(rememberScrollState()).padding(16.dp),
            verticalArrangement = Arrangement.spacedBy(16.dp),
        ) {
            val form = vm.form
            when {
                snapshot == null -> Unit
                vm.section == ServerSection.Apps -> AppsSection(vm, snapshot)
                form == null -> Hint(t("Loading…"))
                else -> {
                    when (vm.section) {
                        ServerSection.Identity -> IdentitySection(vm, snapshot, form)
                        ServerSection.Storage -> StorageSection(vm, snapshot, form)
                        ServerSection.Guilds -> GuildsSection(vm, snapshot, form)
                        ServerSection.Apps -> Unit
                    }
                    Footer(vm)
                }
            }
        }
    }
}

@Composable
private fun Sections(current: ServerSection, onSelect: (ServerSection) -> Unit) {
    val colors = Ember.colors
    val labels = listOf(
        ServerSection.Identity to t("Identity"),
        ServerSection.Storage to t("Storage and limits"),
        ServerSection.Guilds to t("Guilds"),
        ServerSection.Apps to t("Apps"),
    )
    Column(Modifier.fillMaxWidth()) {
        Row(Modifier.fillMaxWidth().horizontalScroll(rememberScrollState()).padding(8.dp), horizontalArrangement = Arrangement.spacedBy(4.dp)) {
            for ((section, label) in labels) {
                val active = section == current
                Text(
                    label,
                    color = colors.text,
                    fontSize = 12.sp,
                    maxLines = 1,
                    modifier = Modifier
                        .heightIn(min = 44.dp)
                        .clip(RoundedCornerShape(4.dp))
                        .background(if (active) colors.accentSoft else Color.Transparent)
                        .clickable(role = Role.Tab) { onSelect(section) }
                        .semantics { selected = active }
                        .padding(horizontal = 10.dp, vertical = 13.dp),
                )
            }
        }
        Box(Modifier.fillMaxWidth().height(1.dp).background(colors.border))
    }
}

@Composable
private fun Field(label: String, content: @Composable () -> Unit) {
    Column(verticalArrangement = Arrangement.spacedBy(4.dp)) {
        SectionLabel(label)
        content()
    }
}

/** An input the launch configuration may pin: drawn, not editable. */
@Composable
private fun Input(value: String, onType: (String) -> Unit, enabled: Boolean = true, placeholder: String? = null, number: Boolean = false, modifier: Modifier = Modifier) {
    Box(modifier.alpha(if (enabled) 1f else 0.6f)) {
        DxTextField(
            value,
            { if (enabled) onType(it) },
            placeholder = placeholder,
            fontSize = 12f,
            keyboardOptions = if (number) KeyboardOptions(keyboardType = KeyboardType.Number) else KeyboardOptions.Default,
        )
    }
}

@Composable
private fun IdentitySection(vm: ServerSettingsViewModel, snapshot: ServerSettingsSnapshot, form: ServerSettingsForm) {
    val pinned = snapshot.pinned
    if (!snapshot.publishes) Hint(t("This server is not published on a rendezvous, so the name only labels it in members' server list."))
    Field(t("Server name")) {
        Input(form.name, { typed -> vm.edit { it.copy(name = typed) } }, enabled = !pinned.name)
        Hint(if (pinned.name) snapshot.pinHint else t("What friends type to find it, and what the server list calls it. Blank asks the rendezvous for a random code."))
    }
    Field(t("Description")) {
        Input(form.description, { typed -> vm.edit { it.copy(description = typed) } }, enabled = !pinned.description)
        Hint(if (pinned.description) snapshot.pinHint else t("One line shown beside the name."))
    }
    Column {
        CheckRow(t("List it in the public directory"), form.listedPublic, { on -> vm.edit { it.copy(listedPublic = on) } }, enabled = !pinned.listedPublic, size = 12f)
        Hint(if (pinned.listedPublic) snapshot.pinHint else t("Otherwise only someone who knows the name or code finds it."))
    }
    Field(t("Location on the globe")) {
        Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            Input(form.lat, { typed -> vm.edit { it.copy(lat = typed) } }, enabled = !pinned.location, placeholder = t("Latitude"), modifier = Modifier.weight(1f))
            Input(form.lon, { typed -> vm.edit { it.copy(lon = typed) } }, enabled = !pinned.location, placeholder = t("Longitude"), modifier = Modifier.weight(1f))
        }
        Hint(if (pinned.location) snapshot.pinHint else t("Self-declared and kept to a tenth of a degree. Leave both blank to stay off the globe."))
    }
}

@Composable
private fun StorageSection(vm: ServerSettingsViewModel, snapshot: ServerSettingsSnapshot, form: ServerSettingsForm) {
    val pinned = snapshot.pinned.mediaMaxBytes
    Field(t("Media storage (MB)")) {
        Input(form.mediaMb, { typed -> vm.edit { it.copy(mediaMb = typed) } }, enabled = !pinned, number = true)
        val used = t("{0} MB in use. Past the cap, uploads are refused; nothing is deleted.", snapshot.mediaUsedMb)
        Hint(if (pinned) used + " " + snapshot.pinHint else used)
    }
    Field(t("Largest upload any guild may allow (KB)")) {
        Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(4.dp)) {
                Caption(t("Chat files"))
                Input(form.uploadKb, { typed -> vm.edit { it.copy(uploadKb = typed) } }, number = true)
            }
            Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(4.dp)) {
                Caption(t("Avatars and banners"))
                Input(form.avatarKb, { typed -> vm.edit { it.copy(avatarKb = typed) } }, number = true)
            }
            Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(4.dp)) {
                Caption(t("Emojis and stickers"))
                Input(form.stickerKb, { typed -> vm.edit { it.copy(stickerKb = typed) } }, number = true)
            }
        }
        Hint(t("Up to 10000 KB. A guild keeps its own lower limit; one set higher is held to this."))
    }
    Field(t("Longest a chat file is kept (days)")) {
        Input(form.fileDays, { typed -> vm.edit { it.copy(fileDays = typed) } }, number = true)
        Hint(t("Applies to files uploaded from now on."))
    }
    Field(t("Longest message history any guild keeps (days)")) {
        Input(form.messageDays, { typed -> vm.edit { it.copy(messageDays = typed) } }, placeholder = t("forever"), number = true)
        Hint(t("Blank lets each guild decide. Older messages are deleted by the hourly sweep, in every guild."))
    }
}

@Composable
private fun Caption(text: String) {
    Text(text, color = Ember.colors.textDim, fontSize = 10.sp, maxLines = 2, overflow = TextOverflow.Ellipsis)
}

@Composable
private fun GuildsSection(vm: ServerSettingsViewModel, snapshot: ServerSettingsSnapshot, form: ServerSettingsForm) {
    val colors = Ember.colors
    Field(t("Who may create guilds")) {
        Radio(t("Anyone on this server"), !form.operatorsOnly) { vm.edit { it.copy(operatorsOnly = false) } }
        Radio(t("Only operators"), form.operatorsOnly) { vm.edit { it.copy(operatorsOnly = true) } }
        Hint(t("Guilds that already exist stay."))
    }
    Field(t("Guilds one person may own")) {
        Input(form.maxGuilds, { typed -> vm.edit { it.copy(maxGuilds = typed) } }, number = true)
    }
    Field(t("Guilds this server may hold")) {
        Input(form.maxTotalGuilds, { typed -> vm.edit { it.copy(maxTotalGuilds = typed) } }, placeholder = t("no limit"), number = true)
        Hint(t("Counts every guild, the Lobby too. Past it nobody can create one; guilds that already exist stay."))
    }
    Field(t("Where newcomers land")) {
        val system = t("The system guilds")
        val options = buildList<Pair<String?, String>> {
            add(null to system)
            snapshot.defaultChoices.forEach { add(it.guildId to it.name) }
            val unlisted = snapshot.unlistedDefault
            val current = snapshot.defaultGuild
            if (unlisted != null && current != null) add(current to unlisted)
        }
        SelectField(
            description = t("Where newcomers land"),
            current = options.firstOrNull { it.first == snapshot.defaultGuild }?.second ?: system,
            options = options,
            onPick = vm::setDefaultGuild,
        )
        Hint(t("Only public guilds you belong to are listed. Applies at once."))
        if (snapshot.privateDefault) {
            Hint(t("This guild is private, so newcomers join no guild. They can still browse public guilds, or create one if this server lets them."), colors.warn)
        }
    }
}

@Composable
private fun Radio(label: String, selected: Boolean, onSelect: () -> Unit) {
    val colors = Ember.colors
    Row(
        Modifier.fillMaxWidth().heightIn(min = TouchTarget).selectable(selected = selected, role = Role.RadioButton, onClick = onSelect),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(8.dp),
    ) {
        RadioButton(selected = selected, onClick = null, colors = RadioButtonDefaults.colors(selectedColor = colors.accent, unselectedColor = colors.textMuted))
        Text(label, color = colors.text, fontSize = 12.sp)
    }
}

/** The confirm step for a shorter history, then Save; the error is the core's, translated. */
@Composable
private fun Footer(vm: ServerSettingsViewModel) {
    val colors = Ember.colors
    val i18n = LocalI18n.current
    vm.confirm?.let { days ->
        val shape = RoundedCornerShape(4.dp)
        Column(
            Modifier.fillMaxWidth().clip(shape).border(1.dp, colors.danger, shape).padding(8.dp),
            verticalArrangement = Arrangement.spacedBy(8.dp),
        ) {
            Text(t("Messages older than {0} days will be deleted in every guild within the hour. This cannot be undone.", days.toString()), color = colors.text, fontSize = 12.sp)
            Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(8.dp, Alignment.End)) {
                SmallAction(t("Cancel"), colors.textDim, bordered = true, onClick = vm::cancelConfirm)
                SmallAction(t("Delete and save"), colors.danger, bordered = true, onClick = vm::deleteAndSave)
            }
        }
    }
    if (saveShown(vm.section, vm.changes.dirty)) {
        vm.error?.let { Text(i18n.message(it), color = colors.danger, fontSize = 12.sp) }
        PrimaryButton(t("Save"), enabled = vm.changes.dirty && vm.confirm == null, onClick = vm::save)
    }
}

/** `ServerAppsPanel`: who may install apps, the operator's lists, and every guild's installs. */
@Composable
private fun AppsSection(vm: ServerSettingsViewModel, snapshot: ServerSettingsSnapshot) {
    val colors = Ember.colors
    val apps = snapshot.apps
    if (apps == null) {
        Hint(t("Loading…"))
        return
    }
    Field(t("Who may install apps")) {
        Radio(t("Guild admins install any app"), apps.policy == AppsPolicy.Open) { vm.choosePolicy(AppsPolicy.Open) }
        Radio(t("Only apps I approve"), apps.policy == AppsPolicy.Approved) { vm.choosePolicy(AppsPolicy.Approved) }
        Radio(t("No apps"), apps.policy == AppsPolicy.Off) { vm.choosePolicy(AppsPolicy.Off) }
        Hint(t("Your own installs and the agents you offer are never blocked. Changing this removes nothing already installed."))
    }
    Field(t("Approved apps")) {
        for (key in apps.approved) KeyRow(key, t("Remove"), colors.textDim) { vm.approve(key, false) }
        KeyInput(vm.approveInput, vm::typeApprove, t("Approve"), colors.accent) { vm.approve(vm.approveInput, true) }
    }
    Field(t("Banned apps")) {
        for (key in apps.banned) KeyRow(key, t("Lift ban"), colors.textDim) { vm.ban(key, false) }
        KeyInput(vm.banInput, vm::typeBan, t("Ban"), colors.danger) { vm.ban(vm.banInput, true) }
        Hint(t("A ban removes the app from every guild on this server and stops it being installed again."))
    }
    Field(t("Installed in every guild")) {
        if (apps.installs.isEmpty()) Hint(t("No guild has installed an app."))
        for (install in apps.installs) {
            Row(Modifier.fillMaxWidth().heightIn(min = TouchTarget), verticalAlignment = Alignment.CenterVertically) {
                Column(Modifier.weight(1f)) {
                    Row(verticalAlignment = Alignment.CenterVertically) {
                        Text(install.name, color = colors.text, fontSize = 12.sp, maxLines = 1, overflow = TextOverflow.Ellipsis, modifier = Modifier.weight(1f, fill = false))
                        if (install.agent) {
                            Text(t("AI"), color = colors.warn, fontSize = 9.sp, fontWeight = FontWeight.Bold, modifier = Modifier.padding(start = 6.dp))
                        }
                    }
                    Text(install.guildName, color = colors.textDim, fontSize = 10.sp, maxLines = 1, overflow = TextOverflow.Ellipsis)
                }
                SmallAction(t("Ban"), colors.textDim, bordered = false) { vm.ban(install.botPubkey, true) }
            }
        }
    }
}

@Composable
private fun KeyRow(key: String, action: String, color: Color, onClick: () -> Unit) {
    Row(Modifier.fillMaxWidth().heightIn(min = TouchTarget), verticalAlignment = Alignment.CenterVertically) {
        Text(key, color = Ember.colors.text, fontSize = 10.sp, fontFamily = MonoFamily, maxLines = 1, overflow = TextOverflow.Ellipsis, modifier = Modifier.weight(1f))
        SmallAction(action, color, bordered = false, onClick = onClick)
    }
}

@Composable
private fun KeyInput(value: String, onType: (String) -> Unit, action: String, color: Color, onSubmit: () -> Unit) {
    Row(horizontalArrangement = Arrangement.spacedBy(6.dp), verticalAlignment = Alignment.CenterVertically) {
        DxTextField(value, onType, Modifier.weight(1f), placeholder = t("App key (npub or hex)"), fontFamily = MonoFamily, fontSize = 12f)
        SmallAction(action, color, bordered = true, onClick = onSubmit)
    }
}
