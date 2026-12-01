package com.discordia.app.ui.workspace

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.selection.toggleable
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.KeyboardActions
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.material3.Checkbox
import androidx.compose.material3.CheckboxDefaults
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.em
import androidx.compose.ui.unit.sp
import com.discordia.app.i18n.t
import com.discordia.app.model.Member
import com.discordia.app.model.Role as GuildRole
import com.discordia.app.model.levelProgress
import com.discordia.app.theme.Ember
import com.discordia.app.ui.components.DxTextField
import com.discordia.app.ui.components.PopupButton
import com.discordia.app.ui.components.PopupButtons
import com.discordia.app.ui.components.PopupItem
import com.discordia.app.ui.components.PopupMenu
import com.discordia.app.ui.components.PopupNote
import com.discordia.app.ui.components.TouchTarget

class MemberMenuActions(
    val onMode: (Overlay.MemberMenu.Mode) -> Unit,
    val onRole: (roleId: String, assigned: Boolean) -> Unit,
    val onDisconnect: () -> Unit,
    val onKick: () -> Unit,
    val onBan: () -> Unit,
    val onAddXp: (Long) -> Unit,
    val onSetXp: (Long) -> Unit,
    val onClose: () -> Unit,
)

/** `MemberMenuPopover`: the name, then the roles and actions, a confirm, or the XP form. */
@Composable
fun MemberMenu(member: Member, at: Offset, mode: Overlay.MemberMenu.Mode, roles: List<GuildRole>, actions: MemberMenuActions) {
    val colors = Ember.colors
    PopupMenu(at, onDismiss = actions.onClose) {
        Text(
            member.name,
            color = colors.textMuted,
            fontSize = 12.sp,
            maxLines = 1,
            overflow = TextOverflow.Ellipsis,
            modifier = Modifier.padding(horizontal = 12.dp, vertical = 6.dp),
        )
        Box(Modifier.fillMaxWidth().height(1.dp).background(colors.border))
        Box(Modifier.height(4.dp))
        when (mode) {
            Overlay.MemberMenu.Mode.Menu -> MenuItems(member, roles, actions)
            // The verdict and its warning are English in `members.rs` too: format!, not text().
            Overlay.MemberMenu.Mode.Kick -> Confirm(t("Kick"), "${member.name}? They can rejoin later.", actions.onKick, actions.onClose)
            Overlay.MemberMenu.Mode.Ban -> Confirm(
                t("Ban"),
                "${member.name}? They won't be able to rejoin, even by invite.",
                actions.onBan,
                actions.onClose,
            )
            Overlay.MemberMenu.Mode.AdjustXp -> XpAdjust(member, actions)
        }
    }
}

@Composable
private fun MenuItems(member: Member, roles: List<GuildRole>, actions: MemberMenuActions) {
    val colors = Ember.colors
    for (item in memberMenuItems(member, roles.isNotEmpty())) {
        when (item) {
            MemberMenuItem.Roles -> RoleTicks(member, roles, actions.onRole)
            MemberMenuItem.AdjustXp -> PopupItem(t("Adjust XP…")) { actions.onMode(Overlay.MemberMenu.Mode.AdjustXp) }
            MemberMenuItem.Disconnect -> PopupItem(t("Disconnect from voice"), colors.warn, actions.onDisconnect)
            MemberMenuItem.Kick -> PopupItem(t("Kick"), colors.danger) { actions.onMode(Overlay.MemberMenu.Mode.Kick) }
            MemberMenuItem.Ban -> PopupItem(t("Ban"), colors.danger) { actions.onMode(Overlay.MemberMenu.Mode.Ban) }
        }
    }
}

/** Each tick sends its own assign or unassign at once, as the checkbox's `onchange` does. */
@Composable
private fun RoleTicks(member: Member, roles: List<GuildRole>, onRole: (String, Boolean) -> Unit) {
    val colors = Ember.colors
    Text(
        t("Roles").uppercase(),
        color = colors.textDim,
        fontSize = 10.sp,
        letterSpacing = 0.08.em,
        modifier = Modifier.padding(horizontal = 12.dp, vertical = 4.dp),
    )
    for (role in roles) {
        val has = role.id in member.roles
        Row(
            Modifier
                .fillMaxWidth()
                .heightIn(min = TouchTarget)
                .clip(RoundedCornerShape(4.dp))
                .toggleable(value = has, role = Role.Checkbox, onValueChange = { onRole(role.id, it) })
                .padding(horizontal = 8.dp),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            Checkbox(
                checked = has,
                onCheckedChange = null,
                colors = CheckboxDefaults.colors(checkedColor = colors.accent, uncheckedColor = colors.textMuted),
            )
            Text(
                role.name,
                color = role.color?.let { Color(it) } ?: colors.text,
                fontSize = 12.sp,
                maxLines = 1,
                overflow = TextOverflow.Ellipsis,
                modifier = Modifier.padding(start = 8.dp),
            )
        }
    }
}

@Composable
private fun Confirm(verb: String, rest: String, onYes: () -> Unit, onNo: () -> Unit) {
    val colors = Ember.colors
    PopupNote("$verb $rest")
    PopupButtons {
        PopupButton(verb, colors.danger, bordered = true, onClick = onYes)
        PopupButton(t("Cancel"), colors.textDim, bordered = false, onClick = onNo)
    }
}

/** `XpAdjust`: Add a whole number, negative to take away, or Set a total; Enter adds. */
@Composable
private fun XpAdjust(member: Member, actions: MemberMenuActions) {
    val colors = Ember.colors
    var amount by rememberSaveable(member.pubkey) { mutableStateOf("") }
    val entry = xpEntry(amount)
    val focus = remember { FocusRequester() }
    LaunchedEffect(focus) { focus.requestFocus() }
    PopupNote(t("{0} XP", member.xp.toString()) + " · Lv" + levelProgress(member.xp).level)
    Column(Modifier.width(240.dp).padding(horizontal = 4.dp)) {
        DxTextField(
            value = amount,
            onValueChange = { amount = it },
            modifier = Modifier.focusRequester(focus),
            placeholder = t("Amount"),
            fontSize = 12f,
            keyboardOptions = KeyboardOptions(imeAction = ImeAction.Done),
            keyboardActions = KeyboardActions(onDone = { entry.add?.let(actions.onAddXp) }),
        )
        Text(
            t("Add a negative number to take XP away."),
            color = colors.textDim,
            fontSize = 10.sp,
            modifier = Modifier.padding(horizontal = 4.dp, vertical = 4.dp),
        )
    }
    PopupButtons {
        PopupButton(t("Add"), colors.accent, bordered = true, enabled = entry.add != null) { entry.add?.let(actions.onAddXp) }
        PopupButton(t("Set"), colors.accent, bordered = true, enabled = entry.set != null) { entry.set?.let(actions.onSetXp) }
        PopupButton(t("Cancel"), colors.textDim, bordered = false, onClick = actions.onClose)
    }
}
