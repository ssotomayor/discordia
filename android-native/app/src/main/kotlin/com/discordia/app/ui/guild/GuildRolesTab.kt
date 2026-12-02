package com.discordia.app.ui.guild

import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.Checkbox
import androidx.compose.material3.CheckboxDefaults
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.key
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.alpha
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.semantics.toggleableState
import androidx.compose.ui.state.ToggleableState
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.em
import androidx.compose.ui.unit.sp
import com.discordia.app.i18n.t
import com.discordia.app.model.GuildSettings
import com.discordia.app.model.MemberSort
import com.discordia.app.model.PermissionChoice
import com.discordia.app.model.RoleRow
import com.discordia.app.theme.Ember
import com.discordia.app.theme.parseHexColor
import com.discordia.app.ui.components.DxTextField
import com.discordia.app.ui.components.TouchTarget
import com.discordia.app.ui.settings.SelectField

/** Roles: the member-list order and `RolesEditor`; everything here applies at once, not with Save. */
@Composable
internal fun RolesTab(vm: GuildSettingsViewModel, settings: GuildSettings) {
    MemberOrder(vm, settings)
    Section { RoleList(vm, settings) }
    RoleForm(vm, settings)
}

@Composable
private fun MemberOrder(vm: GuildSettingsViewModel, settings: GuildSettings) {
    val options = listOf(
        MemberSort.Name to t("By name"),
        MemberSort.Level to t("By level — most experienced first"),
        MemberSort.Role to t("By role — in the order below"),
        MemberSort.Rank to t("By rank — highest first"),
    )
    Column(verticalArrangement = Arrangement.spacedBy(6.dp)) {
        SectionLabel(t("Member list order"))
        if (settings.can.manage) {
            val current = options.firstOrNull { it.first == settings.memberSort }?.second.orEmpty()
            SelectField(t("Member list order"), current, options, vm::setMemberSort)
        } else {
            val short = when (settings.memberSort) {
                MemberSort.Name -> t("By name")
                MemberSort.Level -> t("By level")
                MemberSort.Role -> t("By role")
                MemberSort.Rank -> t("By rank")
            }
            Text(short, color = Ember.colors.text, fontSize = 12.sp)
        }
        Hint(t("Applies at once. Whoever is online or in voice still comes first; by role or by rank, each online member is listed under their highest role or their rank."))
    }
}

/** The roles top first; a phone has no pointer to drag them, so each moves by its buttons. */
@Composable
private fun RoleList(vm: GuildSettingsViewModel, settings: GuildSettings) {
    val ids = settings.roles.map { it.id }
    SectionLabel(t("Defined roles"))
    if (settings.roles.isEmpty()) {
        Hint(t("No roles yet. Create one below, then assign it from the member list (right-click a member)."))
    }
    for (role in settings.roles) {
        key(role.id) {
            RoleCard(
                role = role,
                labels = settings.permissions,
                editing = vm.editingRole == role.id,
                up = moveTarget(ids, role.id, up = true),
                down = moveTarget(ids, role.id, up = false),
                onEdit = { vm.editRole(role) },
                onMove = { target -> vm.core.moveRole(settings.guildId, role.id, target) },
                onDelete = { vm.core.deleteRole(settings.guildId, role.id) },
            )
        }
    }
}

@OptIn(ExperimentalLayoutApi::class)
@Composable
private fun RoleCard(
    role: RoleRow,
    labels: List<PermissionChoice>,
    editing: Boolean,
    up: String?,
    down: String?,
    onEdit: () -> Unit,
    onMove: (String) -> Unit,
    onDelete: () -> Unit,
) {
    val colors = Ember.colors
    val shape = RoundedCornerShape(6.dp)
    Column(
        Modifier
            .fillMaxWidth()
            .clip(shape)
            .border(1.dp, if (editing) colors.accent else colors.border, shape)
            .clickable(role = Role.Button, onClick = onEdit)
            .padding(10.dp),
        verticalArrangement = Arrangement.spacedBy(6.dp),
    ) {
        Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            Box(
                Modifier
                    .size(12.dp)
                    .clip(CircleShape)
                    .background(role.color?.let(::parseHexColor) ?: Color.Transparent)
                    .border(1.dp, colors.border, CircleShape),
            )
            Text(role.name, color = colors.text, fontSize = 14.sp, fontWeight = FontWeight.Medium, maxLines = 1, overflow = TextOverflow.Ellipsis, modifier = Modifier.weight(1f))
            SmallAction(t("Delete"), colors.danger, bordered = true, onClick = onDelete)
        }
        val held = labels.filter { it.permission in role.permissions }
        if (held.isNotEmpty()) {
            FlowRow(horizontalArrangement = Arrangement.spacedBy(4.dp), verticalArrangement = Arrangement.spacedBy(4.dp)) {
                for (grant in held) {
                    Text(
                        grant.label,
                        color = colors.textMuted,
                        fontSize = 9.sp,
                        modifier = Modifier.clip(RoundedCornerShape(4.dp)).background(colors.text.copy(alpha = 0.04f)).padding(horizontal = 6.dp, vertical = 1.dp),
                    )
                }
            }
        }
        if (up != null || down != null) {
            Row(horizontalArrangement = Arrangement.spacedBy(4.dp)) {
                up?.let { SmallAction(t("Move up"), colors.textMuted, bordered = false) { onMove(it) } }
                down?.let { SmallAction(t("Move down"), colors.textMuted, bordered = false) { onMove(it) } }
            }
        }
    }
}

/** New role, or the one picked above; Save role sends it alone. */
@Composable
private fun RoleForm(vm: GuildSettingsViewModel, settings: GuildSettings) {
    val colors = Ember.colors
    val shape = RoundedCornerShape(6.dp)
    val editing = vm.editingRole != null
    Column(
        Modifier.fillMaxWidth().border(1.dp, colors.border, shape).padding(12.dp),
        verticalArrangement = Arrangement.spacedBy(8.dp),
    ) {
        Row(verticalAlignment = Alignment.CenterVertically) {
            SectionLabel(if (editing) t("Edit role") else t("New role"), Modifier.weight(1f))
            if (editing) SmallAction(t("+ new instead"), colors.textDim, bordered = false, onClick = vm::newRole)
        }
        Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            DxTextField(
                value = vm.roleName,
                onValueChange = { if (it.length <= settings.limits.roleNameChars) vm.typeRoleName(it) },
                placeholder = t("Role name (e.g. Moderator)"),
                fontSize = 13f,
                modifier = Modifier.weight(1f),
            )
            ColorSwatch(vm.roleColor, t("Color")) { vm.openPicker(SheetPicker.RoleColor) }
        }
        Text(t("Permissions").uppercase(), color = colors.textDim, fontSize = 10.sp, letterSpacing = 0.05.em)
        Hint(t("Everyone can already read, post, react, upload, send stickers and join voice. A role adds the powers below."))
        for (choice in settings.permissions) {
            key(choice.permission) {
                PermissionRow(choice, choice.permission in vm.rolePermissions) { vm.toggleRolePermission(choice.permission) }
            }
        }
        SmallAction(if (editing) t("Save role") else t("Create role"), colors.accent, bordered = true, enabled = vm.roleName.isNotBlank(), onClick = vm::saveRole)
    }
}

/** A grant's box, its label, the owner-only mark, and what it allows; a locked one is off. */
@Composable
private fun PermissionRow(choice: PermissionChoice, checked: Boolean, onToggle: () -> Unit) {
    val colors = Ember.colors
    Row(
        Modifier
            .fillMaxWidth()
            .heightIn(min = TouchTarget)
            .alpha(if (choice.locked) 0.6f else 1f)
            .clickable(enabled = !choice.locked, role = Role.Checkbox, onClick = onToggle)
            .semantics(mergeDescendants = true) { toggleableState = ToggleableState(checked) },
        verticalAlignment = Alignment.Top,
    ) {
        Checkbox(
            checked = checked,
            onCheckedChange = null,
            enabled = !choice.locked,
            colors = CheckboxDefaults.colors(checkedColor = colors.accent, uncheckedColor = colors.border),
        )
        Column(Modifier.padding(top = 12.dp, start = 4.dp), verticalArrangement = Arrangement.spacedBy(2.dp)) {
            Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                Text(choice.label, color = if (choice.locked) colors.textDim else colors.text, fontSize = 12.sp)
                if (choice.ownerOnly) {
                    Text(
                        t("Only the owner can grant").uppercase(),
                        color = colors.warn,
                        fontSize = 8.sp,
                        fontWeight = FontWeight.SemiBold,
                        modifier = Modifier.clip(RoundedCornerShape(3.dp)).background(colors.warn.copy(alpha = 0.15f)).padding(horizontal = 4.dp, vertical = 1.dp),
                    )
                }
            }
            Text(choice.description, color = colors.textDim, fontSize = 11.sp)
        }
    }
}
