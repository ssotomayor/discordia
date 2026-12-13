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
import com.discordia.app.model.ChannelKind
import com.discordia.app.model.Leveling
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

/** Who sees the channel, and who may join it. */
enum class AccessMode { Everyone, Hidden, Locked }

/**
 * `ChannelAccessDialog` (trap 30): the whole guild; only the roles and people ticked; or, for voice,
 * everyone sees it and only those, or the rank picked, may join. Anyone who can manage channels sees
 * and joins it regardless; the server enforces all of it.
 */
@Composable
fun ChannelAccessDialog(
    channel: Channel,
    roles: List<GuildRole>,
    members: List<Member>,
    leveling: Leveling,
    canManage: Boolean,
    onSave: (ChannelAccess?) -> Unit,
    onClose: () -> Unit,
) {
    val colors = Ember.colors
    var mode by rememberSaveable(channel.id) {
        mutableStateOf(
            when {
                channel.access == null -> AccessMode.Everyone
                channel.access.visible -> AccessMode.Locked
                else -> AccessMode.Hidden
            },
        )
    }
    var minLevel by rememberSaveable(channel.id) { mutableStateOf(channel.access?.minLevel) }
    val restricted = mode != AccessMode.Everyone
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
            Choice(t("Everyone in the guild"), mode == AccessMode.Everyone) { mode = AccessMode.Everyone }
            Choice(t("Only the roles and people below"), mode == AccessMode.Hidden) { mode = AccessMode.Hidden }
            if (channel.kind == ChannelKind.Voice) {
                Choice(
                    t("Everyone sees it; only the roles, people or rank below can join"),
                    mode == AccessMode.Locked,
                ) { mode = AccessMode.Locked }
            }
            if (mode == AccessMode.Hidden) {
                Text(
                    t("Everyone else never sees the channel or who is in it. Anyone who can manage channels always sees it") +
                        if (canManage) t(", you included.") else ".",
                    color = colors.textDim,
                    fontSize = 10.sp,
                    lineHeight = 14.sp,
                )
            }
            if (mode == AccessMode.Locked) {
                Text(
                    t("Everyone sees the channel and who is in it. Anyone else who tries to join is told what it asks for. Anyone who can manage channels can always join") +
                        if (canManage) t(", you included.") else ".",
                    color = colors.textDim,
                    fontSize = 10.sp,
                    lineHeight = 14.sp,
                )
                RankPicker(leveling, minLevel) { minLevel = it }
            }
            if (restricted) {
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
                onClick = {
                    val visible = mode == AccessMode.Locked
                    onSave(if (restricted) ChannelAccess(picked, users, visible, minLevel.takeIf { visible }) else null)
                },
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

/** `RankPicker`: a guild with ranks picks one by name; one without asks for a level. */
@Composable
private fun RankPicker(leveling: Leveling, minLevel: Int?, onPick: (Int?) -> Unit) {
    val colors = Ember.colors
    val ranked = leveling.tiers.isNotEmpty()
    Section(if (ranked) t("Rank") else t("Level"))
    if (!leveling.enabled) {
        Text(t("Leveling is off in this guild, so nobody is earning toward this."), color = colors.textDim, fontSize = 10.sp)
    }
    if (ranked) {
        Choice(t("No rank needed"), minLevel == null) { onPick(null) }
        leveling.tiers.forEachIndexed { i, tier ->
            Choice(tier.name, minLevel == i + 1) { onPick(i + 1) }
        }
    } else {
        DxTextField(
            value = minLevel?.toString().orEmpty(),
            onValueChange = { typed -> onPick(typed.filter(Char::isDigit).take(6).toIntOrNull()?.takeIf { it > 0 }) },
            placeholder = t("None"),
            fontSize = 12f,
        )
    }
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
