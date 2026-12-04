package com.discordia.app.ui.guild

import androidx.compose.runtime.remember
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.foundation.border
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.Icon
import androidx.compose.runtime.key
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.text.SpanStyle
import androidx.compose.ui.text.buildAnnotatedString
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.withStyle
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import com.discordia.app.model.AuditRow
import com.discordia.app.model.Channel
import com.discordia.app.ui.components.ToneButton
import com.discordia.app.ui.components.dashedBorder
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

/** Moderation: the bans for whoever may lift them, and the newest of the audit log as sentences. */
@Composable
internal fun ModerationPage(vm: GuildSettingsViewModel, settings: GuildSettings, info: TabInfo, onBack: () -> Unit) {
    val colors = Ember.colors
    val channels by vm.core.channels.collectAsStateWithLifecycle()
    // Names are resolved when drawn (trap 8): the roster as it is now, then the ban list for those who left.
    var names by remember { mutableStateOf(emptyMap<String, String>()) }
    LaunchedEffect(settings.guildId, settings.audit, settings.bans) {
        names = settings.bans.associate { it.pubkey to it.username } + vm.core.membersOf(settings.guildId).associate { it.pubkey to it.name }
    }
    SectionPage(info.title, onBack, subtitle = info.blurb) {
        if (settings.can.ban) {
            Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
                SectionLabel(t("Bans"))
                if (settings.bans.isEmpty()) {
                    Row(
                        Modifier.fillMaxWidth().heightIn(min = 60.dp).dashedBorder(colors.borderStrong, 16.dp).padding(horizontal = 14.dp, vertical = 10.dp),
                        verticalAlignment = Alignment.CenterVertically,
                        horizontalArrangement = Arrangement.spacedBy(12.dp),
                    ) {
                        Icon(DxIcons.Shield, contentDescription = null, tint = colors.success, modifier = Modifier.size(22.dp))
                        Text(t("Nobody is banned."), color = colors.textMuted, fontSize = 14.sp)
                    }
                } else {
                    GroupedList {
                        for (banned in settings.bans) {
                            key(banned.pubkey) {
                                GroupedRow(title = banned.username, subtitle = truncatePubkey(banned.pubkey), minHeight = 60.dp) {
                                    ToneButton(t("Unban"), { vm.core.unban(settings.guildId, banned.pubkey) })
                                }
                            }
                        }
                    }
                }
            }
        }
        Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
            SectionLabel(t("Audit log"))
            if (settings.audit.isEmpty()) {
                PageNote(t("No moderation actions yet."))
            } else {
                Column {
                    for (entry in settings.audit) AuditItem(entry, settings, names, channels)
                }
            }
        }
    }
}

/** One entry: an icon for what happened, who did what to whom, and the particulars in mono under it. */
@Composable
private fun AuditItem(entry: AuditRow, settings: GuildSettings, names: Map<String, String>, channels: List<Channel>) {
    val colors = Ember.colors
    val i18n = LocalI18n.current
    val kind = auditKind(entry.action, entry.detail, i18n::label)
    val target = when (kind?.target) {
        AuditTarget.Member -> names[entry.target] ?: t("someone")
        AuditTarget.Channel -> entry.target
        else -> ""
    }
    val strong = SpanStyle(fontWeight = FontWeight.SemiBold)
    val sentence = buildAnnotatedString {
        if (kind == null) {
            withStyle(strong) { append(entry.actorName) }
            append(" ")
            append(i18n.label(entry.action))
        } else {
            for (part in sentenceParts(i18n.t(kind.sentence))) {
                when (part) {
                    is SentencePart.Words -> append(part.text)
                    is SentencePart.Slot -> if (part.index == 0) withStyle(strong) { append(entry.actorName) } else append(target)
                }
            }
        }
    }
    val detail = when (kind) {
        null -> listOf(truncatePubkey(entry.target), entry.detail).filter { it.isNotEmpty() }.joinToString(" · ")
        AuditKind.MoveVoice -> {
            val to = moveDestination(entry.detail)?.let { id -> channels.firstOrNull { it.id == id }?.name }
            listOfNotNull(truncatePubkey(entry.target), to).joinToString(" → ")
        }
        AuditKind.ChannelAccess -> accessCounts(entry.detail)
            ?.let { (roles, people) -> i18n.plural("{0} role", "{0} roles", roles) + " · " + i18n.plural("{0} person", "{0} people", people) }
            ?: if (entry.detail == ACCESS_EVERYONE) t("Everyone") else entry.detail
        AuditKind.JoinGate -> settings.gates.firstOrNull { it.gate.name == entry.detail }?.label ?: entry.detail
        AuditKind.LockdownOn, AuditKind.LockdownOff -> ""
        AuditKind.AutoLockdown -> entry.detail
        AuditKind.Kick, AuditKind.Ban, AuditKind.Unban, AuditKind.DisconnectVoice -> truncatePubkey(entry.target)
    }
    Column {
        Row(Modifier.fillMaxWidth().padding(horizontal = 2.dp, vertical = 10.dp), horizontalArrangement = Arrangement.spacedBy(12.dp)) {
            Box(Modifier.size(32.dp).clip(RoundedCornerShape(10.dp)).background(colors.bg2), contentAlignment = Alignment.Center) {
                Icon(auditIcon(kind), contentDescription = null, tint = colors.textMuted, modifier = Modifier.size(18.dp))
            }
            Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(2.dp)) {
                Text(sentence, color = colors.text, fontSize = 13.5.sp, lineHeight = 19.sp)
                if (detail.isNotEmpty()) {
                    Text(detail, color = colors.textDim, fontFamily = MonoFamily, fontSize = 10.5.sp, maxLines = 1, overflow = TextOverflow.Ellipsis)
                }
            }
        }
        Box(Modifier.fillMaxWidth().height(1.dp).background(colors.edge))
    }
}

private fun auditIcon(kind: AuditKind?): ImageVector = when (kind) {
    AuditKind.Kick -> DxIcons.UserX
    AuditKind.Ban -> DxIcons.Ban
    AuditKind.Unban -> DxIcons.User
    AuditKind.DisconnectVoice -> DxIcons.PhoneHangup
    AuditKind.MoveVoice -> DxIcons.Swap
    AuditKind.ChannelAccess -> DxIcons.Lock
    AuditKind.JoinGate -> DxIcons.Shield
    AuditKind.LockdownOn, AuditKind.LockdownOff, AuditKind.AutoLockdown -> DxIcons.Alert
    null -> DxIcons.Info
}
