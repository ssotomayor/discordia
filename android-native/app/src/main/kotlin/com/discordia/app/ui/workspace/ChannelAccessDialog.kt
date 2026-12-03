package com.discordia.app.ui.workspace

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.RowScope
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.selection.selectable
import androidx.compose.foundation.selection.toggleable
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Checkbox
import androidx.compose.material3.CheckboxDefaults
import androidx.compose.material3.RadioButton
import androidx.compose.material3.RadioButtonDefaults
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.MutableState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.Saver
import androidx.compose.runtime.saveable.listSaver
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.em
import androidx.compose.ui.unit.sp
import com.discordia.app.i18n.t
import com.discordia.app.model.Channel
import com.discordia.app.model.ChannelAccess
import com.discordia.app.model.Member
import com.discordia.app.model.Role as GuildRole
import com.discordia.app.theme.Ember
import com.discordia.app.theme.MonoFamily
import com.discordia.app.ui.components.PrimaryButton
import com.discordia.app.ui.components.DxTextField
import com.discordia.app.ui.components.IconAction
import com.discordia.app.ui.components.DxIcons
import com.discordia.app.ui.components.ModalButton
import com.discordia.app.ui.components.ModalCard
import com.discordia.app.ui.components.ModalFooter
import com.discordia.app.ui.components.ModalHeading
import com.discordia.app.ui.components.TouchTarget

/** `protocol::MAX_ACCESS_USERS`. */
const val MAX_ACCESS_USERS = 200

/** A draft list of ids that a recreated Activity gets back. */
val StringListSaver: Saver<MutableState<List<String>>, Any> =
    listSaver<MutableState<List<String>>, String>(save = { it.value }, restore = { mutableStateOf(it) })

/**
 * `ChannelAccessDialog` (trap 30): the whole guild, or only the roles and people ticked. Anyone who
 * can manage channels sees it regardless; the server enforces all of it.
 */
@Composable
fun ChannelAccessDialog(
    channel: Channel,
    roles: List<GuildRole>,
    members: List<Member>,
    canManage: Boolean,
    onSave: (ChannelAccess?) -> Unit,
    onClose: () -> Unit,
) {
    val colors = Ember.colors
    var restricted by rememberSaveable(channel.id) { mutableStateOf(channel.access != null) }
    var picked by rememberSaveable(channel.id, saver = StringListSaver) { mutableStateOf(channel.access?.roles.orEmpty()) }
    var users by rememberSaveable(channel.id, saver = StringListSaver) { mutableStateOf(channel.access?.users.orEmpty()) }
    var filter by rememberSaveable(channel.id) { mutableStateOf("") }

    ModalCard(onDismiss = onClose, maxWidth = 480.dp) {
        ModalHeading(t("Who can see {0}", channel.name)) {
            IconAction(DxIcons.Close, t("Close"), onClose, tint = colors.textDim)
        }
        Column(
            Modifier
                .weight(1f, fill = false)
                .verticalScroll(rememberScrollState())
                .padding(16.dp),
            verticalArrangement = Arrangement.spacedBy(8.dp),
        ) {
            Choice(t("Everyone in the guild"), !restricted) { restricted = false }
            Choice(t("Only the roles and people below"), restricted) { restricted = true }
            if (restricted) {
                Text(
                    t("Everyone else never sees the channel or who is in it. Anyone who can manage channels always sees it") +
                        if (canManage) t(", you included.") else ".",
                    color = colors.textDim,
                    fontSize = 10.sp,
                    lineHeight = 14.sp,
                )
                Section(t("Roles"))
                if (roles.isEmpty()) {
                    Text(t("This guild has no roles yet."), color = colors.textDim, fontSize = 12.sp)
                }
                for (role in roles) {
                    Tick(role.id in picked, enabled = true, onToggle = { picked = toggled(picked, role.id) }) {
                        Text(role.name, color = role.color?.let { Color(it) } ?: colors.text, fontSize = 12.sp)
                    }
                }
                People(members, users, filter, onFilter = { filter = it }, onToggle = { users = toggled(users, it) })
            }
        }
        ModalFooter {
            ModalButton(t("Cancel"), colors.textMuted, outlined = true, onClick = onClose)
            PrimaryButton(
                t("Save").uppercase(),
                enabled = true,
                onClick = { onSave(if (restricted) ChannelAccess(picked, users) else null) },
                modifier = Modifier.size(width = 96.dp, height = TouchTarget),
            )
        }
    }
}

@Composable
private fun People(
    members: List<Member>,
    chosen: List<String>,
    filter: String,
    onFilter: (String) -> Unit,
    onToggle: (String) -> Unit,
) {
    val colors = Ember.colors
    val people = remember(members, chosen, filter) { accessCandidates(members, chosen, filter) }
    Row(verticalAlignment = Alignment.CenterVertically) {
        Section(t("People"), Modifier.weight(1f))
        Text(t("{0} chosen", chosen.size.toString()), color = colors.textDim, fontSize = 10.sp)
    }
    DxTextField(value = filter, onValueChange = onFilter, placeholder = t("Find a member by name or key…"), fontSize = 12f)
    for (person in people) {
        val on = person.pubkey in chosen
        Tick(on, enabled = on || chosen.size < MAX_ACCESS_USERS, onToggle = { onToggle(person.pubkey) }) {
            Text(person.name, color = colors.text, fontSize = 12.sp, maxLines = 1, overflow = TextOverflow.Ellipsis, modifier = Modifier.weight(1f))
            Text(truncatePubkey(person.pubkey), color = colors.textDim, fontFamily = MonoFamily, fontSize = 10.sp)
        }
    }
}

/** Who may be ticked: people, not bots; the chosen first, so a long list never hides who is in. */
fun accessCandidates(members: List<Member>, chosen: List<String>, filter: String): List<Member> {
    val needle = filter.trim().lowercase()
    return members
        .filter { !it.bot }
        .filter { needle.isEmpty() || it.name.lowercase().contains(needle) || it.pubkey.startsWith(needle) }
        .sortedWith(compareByDescending<Member> { it.pubkey in chosen }.thenBy { it.name.lowercase() })
}

private fun toggled(list: List<String>, item: String): List<String> = if (item in list) list - item else list + item

@Composable
private fun Section(text: String, modifier: Modifier = Modifier) {
    Text(
        text.uppercase(),
        color = Ember.colors.textMuted,
        fontSize = 10.sp,
        fontWeight = FontWeight.SemiBold,
        letterSpacing = 0.08.em,
        modifier = modifier.padding(top = 4.dp),
    )
}

@Composable
private fun Choice(label: String, selected: Boolean, onSelect: () -> Unit) {
    val colors = Ember.colors
    Row(
        Modifier
            .fillMaxWidth()
            .heightIn(min = TouchTarget)
            .selectable(selected = selected, role = Role.RadioButton, onClick = onSelect),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(8.dp),
    ) {
        RadioButton(
            selected = selected,
            onClick = null,
            colors = RadioButtonDefaults.colors(selectedColor = colors.accent, unselectedColor = colors.textMuted),
        )
        Text(label, color = colors.text, fontSize = 12.sp)
    }
}

@Composable
private fun Tick(checked: Boolean, enabled: Boolean, onToggle: () -> Unit, content: @Composable RowScope.() -> Unit) {
    val colors = Ember.colors
    Row(
        Modifier
            .fillMaxWidth()
            .heightIn(min = TouchTarget)
            .toggleable(value = checked, enabled = enabled, role = Role.Checkbox, onValueChange = { onToggle() }),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(8.dp),
    ) {
        Checkbox(
            checked = checked,
            onCheckedChange = null,
            enabled = enabled,
            colors = CheckboxDefaults.colors(checkedColor = colors.accent, uncheckedColor = colors.textMuted),
        )
        content()
    }
}
