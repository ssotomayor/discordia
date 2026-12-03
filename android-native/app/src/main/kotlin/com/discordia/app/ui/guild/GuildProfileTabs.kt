package com.discordia.app.ui.guild

import androidx.compose.foundation.border
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.discordia.app.i18n.LocalI18n
import com.discordia.app.i18n.t
import com.discordia.app.model.CropShape
import com.discordia.app.model.GuildSettings
import com.discordia.app.model.GuildSettingsDraft
import com.discordia.app.model.JoinGate
import com.discordia.app.model.TabInfo
import com.discordia.app.theme.colorMix
import com.discordia.app.ui.components.AppliesAtOnceTag
import com.discordia.app.ui.components.CodeField
import com.discordia.app.ui.components.FieldAction
import com.discordia.app.ui.components.RadioList
import com.discordia.app.ui.components.RadioOption
import com.discordia.app.ui.components.SwitchRow
import com.discordia.app.ui.components.DxIcons
import com.discordia.app.ui.components.GroupedList
import com.discordia.app.ui.components.GroupedRow
import com.discordia.app.ui.components.IconAction
import com.discordia.app.ui.components.RowChevron
import com.discordia.app.ui.components.SectionLabel
import com.discordia.app.theme.Ember
import com.discordia.app.theme.MonoFamily
import com.discordia.app.ui.components.DxTextField
import com.discordia.app.ui.workspace.truncatePubkey

/** Overview: the name, the description, the icon and the banner. */
@Composable
internal fun OverviewPage(vm: GuildSettingsViewModel, settings: GuildSettings, draft: GuildSettingsDraft, info: TabInfo, onBack: () -> Unit) {
    val colors = Ember.colors
    val limits = settings.limits
    SectionPage(info.title, onBack, subtitle = info.blurb, bottom = { DraftSaveBar(vm) }) {
        GuildPreview(draft)
        Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
            SectionLabel(t("Identity"))
            DxTextField(
                value = draft.name,
                onValueChange = { typed -> if (typed.length <= limits.nameChars) vm.edit { it.copy(name = typed) } },
                placeholder = t("Guild name"),
            )
            if (vm.changes.nameEmpty) PageNote(t("A guild needs a name."), color = colors.danger)
            DxTextField(
                value = draft.description,
                onValueChange = { typed -> if (typed.length <= limits.descriptionChars) vm.edit { it.copy(description = typed) } },
                placeholder = t("Describe this guild…"),
                singleLine = false,
                minLines = 2,
            )
        }
        Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
            SectionLabel(t("Pictures"))
            GroupedList(dividerInset = 47.dp) {
                GroupedRow(title = t("Icon"), icon = DxIcons.Photo, onClick = { vm.pickPicture(CropShape.Square) }, onClickLabel = t("Icon…")) {
                    if (draft.icon != null) IconAction(DxIcons.Trash, t("Clear icon"), { vm.edit { it.copy(icon = null) } })
                    RowChevron()
                }
                GroupedRow(
                    title = t("Banner"),
                    icon = DxIcons.Image,
                    subtitle = t("Shown above the channel list"),
                    onClick = { vm.pickPicture(CropShape.Banner) },
                    onClickLabel = t("Banner…"),
                ) {
                    if (draft.banner != null) IconAction(DxIcons.Trash, t("Clear banner"), { vm.edit { it.copy(banner = null) } })
                    RowChevron()
                }
            }
            PageNote(settings.imageHelp)
            vm.pictureNote?.let { PageNote(LocalI18n.current.message(it), color = colors.warn) }
        }
    }
}

/** Access: Explore's visibility, the standing code, and what new members must do. */
@Composable
internal fun AccessPage(vm: GuildSettingsViewModel, settings: GuildSettings, draft: GuildSettingsDraft, info: TabInfo, onBack: () -> Unit) {
    val colors = Ember.colors
    var copied by rememberSaveable(settings.invite) { mutableStateOf(false) }
    SectionPage(info.title, onBack, subtitle = info.blurb, bottom = { DraftSaveBar(vm) }) {
        GroupedList {
            SwitchRow(
                title = t("Private (invite-only)"),
                checked = draft.`private`,
                onCheckedChange = { on -> vm.edit { it.copy(`private` = on) } },
                subtitle = t("Private guilds are hidden from the browse directory; people join with the invite code below."),
                minHeight = 64.dp,
            )
        }
        Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
            Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                SectionLabel(t("Invite code"), Modifier.weight(1f))
                AppliesAtOnceTag(text = t("Rotate applies at once"))
            }
            CodeField(value = settings.invite ?: "…", onValueChange = {}, readOnly = true, mono = true, label = t("Invite code")) {
                FieldAction(
                    if (copied) DxIcons.Check else DxIcons.Copy,
                    if (copied) t("Copied!") else t("Copy"),
                    { settings.invite?.let { copied = vm.copy(it) } },
                    enabled = settings.invite != null,
                    tint = colors.accent,
                )
                FieldAction(DxIcons.Rotate, t("Rotate"), {
                    copied = false
                    vm.core.rotateInvite(settings.guildId)
                })
            }
        }
        Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
            SectionLabel(t("New members must…"))
            RadioList(
                settings.gates.map { RadioOption(it.gate, it.label.replaceFirstChar(Char::titlecase), it.hint) },
                draft.gate,
                { gate -> vm.edit { it.copy(gate = gate) } },
            )
            if (draft.gate == JoinGate.Rules) {
                DxTextField(
                    value = draft.rules,
                    onValueChange = { typed -> if (typed.length <= settings.limits.rulesChars) vm.edit { it.copy(rules = typed) } },
                    placeholder = t("Rules new members must accept…"),
                    singleLine = false,
                    minLines = 3,
                )
            }
        }
        GroupedList(border = colorMix(colors.danger, 0.35f, Color.Transparent, 0f), fill = Color.Transparent) {
            SwitchRow(
                title = t("Lockdown"),
                checked = draft.panicMode,
                onCheckedChange = { on -> vm.edit { it.copy(panicMode = on) } },
                icon = DxIcons.Alert,
                subtitle = t("Reject all new joins"),
                danger = true,
                minHeight = 60.dp,
            )
        }
    }
}

/** Moderation: retention, the bans for whoever may lift them, and the newest of the audit log. */
@Composable
internal fun ModerationTab(vm: GuildSettingsViewModel, settings: GuildSettings, draft: GuildSettingsDraft) {
    val colors = Ember.colors
    Section {
        SectionLabel(t("Message retention"))
        Row(horizontalArrangement = Arrangement.spacedBy(8.dp), verticalAlignment = Alignment.CenterVertically) {
            DxTextField(
                value = draft.retention,
                onValueChange = { typed -> vm.edit { it.copy(retention = typed.filter(Char::isDigit).take(4)) } },
                placeholder = settings.limits.retentionCap?.toString() ?: t("forever"),
                fontSize = 13f,
                keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Number),
                modifier = Modifier.width(96.dp),
            )
            Text(t("days"), color = colors.textMuted, fontSize = 12.sp)
        }
        Hint(settings.retentionHint)
    }
    if (settings.can.ban) {
        Section {
            SectionLabel(t("Bans"))
            if (settings.bans.isEmpty()) Hint(t("Nobody is banned."))
            for (banned in settings.bans) {
                Row(Modifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                    Text(banned.username, color = colors.text, fontSize = 12.sp, maxLines = 1, overflow = TextOverflow.Ellipsis, modifier = Modifier.weight(1f, fill = false))
                    Text(truncatePubkey(banned.pubkey), color = colors.textDim, fontFamily = MonoFamily, fontSize = 10.sp, modifier = Modifier.weight(1f))
                    SmallAction(t("Unban"), colors.accent, bordered = true) { vm.core.unban(settings.guildId, banned.pubkey) }
                }
            }
        }
    }
    Section {
        SectionLabel(t("Audit log"))
        if (settings.audit.isEmpty()) Hint(t("No moderation actions yet."))
        for (entry in settings.audit) {
            Row(Modifier.fillMaxWidth().heightIn(min = 20.dp), horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                AuditText(entry.actorName, colors.textMuted)
                AuditText(LocalI18n.current.label(entry.action), colors.accent)
                AuditText(truncatePubkey(entry.target), colors.textDim, Modifier.weight(1f, fill = false))
                if (entry.detail.isNotEmpty()) AuditText(entry.detail, colors.textMuted, Modifier.weight(1f, fill = false))
            }
        }
    }
}

@Composable
private fun AuditText(text: String, color: Color, modifier: Modifier = Modifier) {
    Text(text, color = color, fontFamily = MonoFamily, fontSize = 10.sp, maxLines = 1, overflow = TextOverflow.Ellipsis, modifier = modifier)
}
