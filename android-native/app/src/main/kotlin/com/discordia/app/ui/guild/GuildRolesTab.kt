package com.discordia.app.ui.guild

import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.gestures.Orientation
import androidx.compose.foundation.gestures.draggable
import androidx.compose.foundation.gestures.rememberDraggableState
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxScope
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.selection.toggleable
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.Icon
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.key
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.runtime.mutableStateMapOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.drawWithContent
import androidx.compose.ui.draw.shadow
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.layout.onSizeChanged
import androidx.compose.ui.semantics.CustomAccessibilityAction
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.customActions
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.compose.ui.zIndex
import com.discordia.app.i18n.t
import com.discordia.app.model.GuildSettings
import com.discordia.app.model.MemberSort
import com.discordia.app.model.PermissionChoice
import com.discordia.app.model.RoleRow
import com.discordia.app.model.TabInfo
import com.discordia.app.nav.BackEntry
import com.discordia.app.nav.BackPriority
import com.discordia.app.theme.Ember
import com.discordia.app.theme.parseHexColor
import com.discordia.app.ui.components.AppliesAtOnceTag
import com.discordia.app.ui.components.ButtonTone
import com.discordia.app.ui.components.DxIcons
import com.discordia.app.ui.components.DxSwitch
import com.discordia.app.ui.components.DxTextField
import com.discordia.app.ui.components.GroupedList
import com.discordia.app.ui.components.PrimaryButton
import com.discordia.app.ui.components.RadioList
import com.discordia.app.ui.components.RadioOption
import com.discordia.app.ui.components.RowChevron
import com.discordia.app.ui.components.SectionLabel
import com.discordia.app.ui.components.ToneButton
import com.discordia.app.ui.components.TouchTarget

/** Roles: the member-list order and the roles top first; everything here applies at once, not with Save. */
@Composable
internal fun RolesPage(vm: GuildSettingsViewModel, settings: GuildSettings, info: TabInfo, onBack: () -> Unit) {
    if (vm.roleOpen) {
        RoleDetailPage(vm, settings)
    } else {
        SectionPage(
            info.title,
            onBack,
            trailing = { AppliesAtOnceTag(Modifier.padding(end = 10.dp)) },
            floating = { NewRoleButton(vm::openNewRole) },
        ) {
            PageNote(info.blurb)
            MemberOrder(vm, settings)
            RoleList(vm, settings)
            Spacer(Modifier.height(64.dp))
        }
    }
}

@Composable
private fun MemberOrder(vm: GuildSettingsViewModel, settings: GuildSettings) {
    Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
        SectionLabel(t("Member list order"))
        if (settings.can.manage) {
            RadioList(
                listOf(
                    RadioOption(MemberSort.Name, t("By name")),
                    RadioOption(MemberSort.Level, t("By level — most experienced first")),
                    RadioOption(MemberSort.Role, t("By role — in the order below")),
                    RadioOption(MemberSort.Rank, t("By rank — highest first")),
                ),
                settings.memberSort,
                vm::setMemberSort,
            )
        } else {
            Text(sortName(settings.memberSort), color = Ember.colors.text, fontSize = 14.5.sp)
        }
        PageNote(t("Applies at once. Whoever is online or in voice still comes first; by role or by rank, each online member is listed under their highest role or their rank."))
    }
}

/**
 * The roles top first. The grip drags a role to another's slot; the same move is a TalkBack
 * action on each row and a pair of buttons on the role's own page, so it never needs the gesture.
 */
@Composable
private fun RoleList(vm: GuildSettingsViewModel, settings: GuildSettings) {
    val colors = Ember.colors
    val ids = settings.roles.map { it.id }
    val heights = remember { mutableStateMapOf<String, Int>() }
    var dragging by remember { mutableStateOf<String?>(null) }
    var offset by remember { mutableFloatStateOf(0f) }
    val from = ids.indexOf(dragging)
    val target = dropSlot(from, offset, heights[dragging] ?: 0, ids.size)
    val moveUp = t("Move up")
    val moveDown = t("Move down")
    val open = t("Edit role")
    val move = { role: String, to: String -> vm.core.moveRole(settings.guildId, role, to) }
    Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
        SectionLabel(t("Defined roles"))
        if (settings.roles.isEmpty()) PageNote(t("No roles yet. Create one with New role, then assign it from the member list."))
        if (settings.roles.isNotEmpty()) GroupedList(dividerInset = 44.dp) {
            settings.roles.forEachIndexed { index, role ->
                key(role.id) {
                    val lifted = dragging == role.id
                    val up = moveTarget(ids, role.id, up = true)
                    val down = moveTarget(ids, role.id, up = false)
                    Row(
                        Modifier
                            .fillMaxWidth()
                            .heightIn(min = 62.dp)
                            .zIndex(if (lifted) 1f else 0f)
                            .onSizeChanged { heights[role.id] = it.height }
                            .graphicsLayer { translationY = if (lifted) offset else 0f }
                            .background(if (lifted) colors.bg2 else Color.Transparent)
                            .drawWithContent {
                                drawContent()
                                if (!lifted && index == target && from >= 0) {
                                    val y = if (target < from) 0f else size.height
                                    drawLine(colors.accent, Offset(0f, y), Offset(size.width, y), strokeWidth = 2.dp.toPx())
                                }
                            }
                            .clickable(role = Role.Button, onClickLabel = open) { vm.editRole(role) }
                            .semantics {
                                customActions = listOfNotNull(
                                    up?.let { to -> CustomAccessibilityAction(moveUp) { move(role.id, to); true } },
                                    down?.let { to -> CustomAccessibilityAction(moveDown) { move(role.id, to); true } },
                                )
                            }
                            .padding(start = 2.dp, end = 10.dp, top = 6.dp, bottom = 6.dp),
                        verticalAlignment = Alignment.CenterVertically,
                        horizontalArrangement = Arrangement.spacedBy(8.dp),
                    ) {
                        Box(
                            Modifier
                                .size(width = 36.dp, height = TouchTarget)
                                .draggable(
                                    state = rememberDraggableState { delta -> offset += delta },
                                    orientation = Orientation.Vertical,
                                    onDragStarted = {
                                        offset = 0f
                                        dragging = role.id
                                    },
                                    onDragStopped = {
                                        val slot = dropSlot(ids.indexOf(role.id), offset, heights[role.id] ?: 0, ids.size)
                                        dragging = null
                                        offset = 0f
                                        ids.getOrNull(slot)?.takeIf { it != role.id }?.let { move(role.id, it) }
                                    },
                                ),
                            contentAlignment = Alignment.Center,
                        ) {
                            Icon(DxIcons.Grip, contentDescription = null, tint = colors.textDim, modifier = Modifier.size(20.dp))
                        }
                        RoleDot(role.color)
                        Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(2.dp)) {
                            Text(role.name, color = colors.text, fontSize = 14.sp, fontWeight = FontWeight.Medium, maxLines = 1, overflow = TextOverflow.Ellipsis)
                            Text(
                                settings.permissions.filter { it.permission in role.permissions }.joinToString(" · ") { it.label }.ifEmpty { t("No extra powers") },
                                color = colors.textDim,
                                fontSize = 11.5.sp,
                                lineHeight = 15.sp,
                                maxLines = 2,
                                overflow = TextOverflow.Ellipsis,
                            )
                        }
                        RowChevron()
                    }
                }
            }
        }
    }
}

@Composable
private fun RoleDot(color: String?) {
    val colors = Ember.colors
    Box(
        Modifier
            .size(10.dp)
            .clip(CircleShape)
            .background(color?.let(::parseHexColor) ?: Color.Transparent)
            .border(1.dp, if (color == null) colors.borderStrong else Color.Transparent, CircleShape),
    )
}

@Composable
private fun BoxScope.NewRoleButton(onClick: () -> Unit) {
    val colors = Ember.colors
    val shape = RoundedCornerShape(18.dp)
    Row(
        Modifier
            .align(Alignment.BottomEnd)
            .padding(end = 18.dp, bottom = 16.dp)
            .shadow(8.dp, shape)
            .clip(shape)
            .background(colors.accent)
            .clickable(role = Role.Button, onClick = onClick)
            .heightIn(min = 56.dp)
            .padding(horizontal = 20.dp),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(8.dp),
    ) {
        Icon(DxIcons.Plus, contentDescription = null, tint = colors.onAccent, modifier = Modifier.size(22.dp))
        Text(t("New role"), color = colors.onAccent, fontSize = 14.5.sp, fontWeight = FontWeight.SemiBold)
    }
}

/** A new role, or the one tapped: its name, colour, place and powers. Save role sends it alone. */
@Composable
private fun RoleDetailPage(vm: GuildSettingsViewModel, settings: GuildSettings) {
    // Composed after the Roles page's entry, so Back returns to the list first.
    BackEntry(BackPriority.SETTINGS, onBack = vm::closeRole)
    val role = settings.roles.firstOrNull { it.id == vm.editingRole }
    val editing = vm.editingRole != null
    val ids = settings.roles.map { it.id }
    SectionPage(
        if (editing) t("Edit role") else t("New role"),
        vm::closeRole,
        bottom = {
            PrimaryButton(
                if (editing) t("Save role") else t("Create role"),
                vm::saveRole,
                Modifier.padding(horizontal = 16.dp, vertical = 8.dp),
                enabled = vm.roleName.isNotBlank(),
            )
        },
    ) {
        Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(4.dp)) {
            DxTextField(
                value = vm.roleName,
                onValueChange = { if (it.length <= settings.limits.roleNameChars) vm.typeRoleName(it) },
                placeholder = t("Role name (e.g. Moderator)"),
                modifier = Modifier.weight(1f),
            )
            ColorSwatch(vm.roleColor, t("Color")) { vm.openPicker(SheetPicker.RoleColor) }
        }
        if (role != null) RolePlace(role, ids) { to -> vm.core.moveRole(settings.guildId, role.id, to) }
        Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
            SectionLabel(t("Permissions"))
            PageNote(t("Everyone can already read, post, react, upload, send stickers and join voice. A role adds the powers below."))
            GroupedList {
                for (choice in settings.permissions) {
                    key(choice.permission) {
                        PermissionSwitch(choice, choice.permission in vm.rolePermissions) { vm.toggleRolePermission(choice.permission) }
                    }
                }
            }
        }
        if (role != null) {
            ToneButton(
                t("Delete"),
                {
                    vm.core.deleteRole(settings.guildId, role.id)
                    vm.closeRole()
                },
                Modifier.fillMaxWidth(),
                tone = ButtonTone.Danger,
                icon = DxIcons.Trash,
            )
        }
    }
}

/** Where the role stands among the others, with the buttons that move it one place. */
@Composable
private fun RolePlace(role: RoleRow, ids: List<String>, onMove: (String) -> Unit) {
    val up = moveTarget(ids, role.id, up = true)
    val down = moveTarget(ids, role.id, up = false)
    Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
        SectionLabel(t("Position") + " · " + t("{0} of {1}", (ids.indexOf(role.id) + 1).toString(), ids.size.toString()))
        Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            ToneButton(t("Move up"), { up?.let(onMove) }, Modifier.weight(1f), enabled = up != null, icon = DxIcons.ChevronUp)
            ToneButton(t("Move down"), { down?.let(onMove) }, Modifier.weight(1f), enabled = down != null, icon = DxIcons.ChevronDown)
        }
    }
}

/** A grant's switch, its label, the owner-only mark, and what it allows; a locked one is off. */
@Composable
private fun PermissionSwitch(choice: PermissionChoice, checked: Boolean, onToggle: () -> Unit) {
    val colors = Ember.colors
    Row(
        Modifier
            .fillMaxWidth()
            .heightIn(min = 56.dp)
            .toggleable(value = checked, enabled = !choice.locked, role = Role.Switch, onValueChange = { onToggle() })
            .padding(horizontal = 14.dp, vertical = 10.dp),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(12.dp),
    ) {
        Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(3.dp)) {
            Text(choice.label, color = if (choice.locked) colors.textDim else colors.text, fontSize = 14.5.sp, lineHeight = 19.sp)
            if (choice.ownerOnly) AppliesAtOnceTag(text = t("Only the owner can grant"))
            Text(choice.description, color = colors.textDim, fontSize = 12.sp, lineHeight = 16.sp)
        }
        DxSwitch(checked, onCheckedChange = null, enabled = !choice.locked)
    }
}
