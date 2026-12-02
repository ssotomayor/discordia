package com.discordia.app.ui.tools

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
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.alpha
import androidx.compose.ui.draw.clip
import androidx.compose.ui.semantics.LiveRegionMode
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.liveRegion
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.em
import androidx.compose.ui.unit.sp
import com.discordia.app.i18n.LocalI18n
import com.discordia.app.i18n.t
import com.discordia.app.model.BotCommand
import com.discordia.app.model.BotCommandSet
import com.discordia.app.model.CommandNote
import com.discordia.app.model.CommandOption
import com.discordia.app.model.OptionKind
import com.discordia.app.theme.Ember
import com.discordia.app.theme.MonoFamily
import com.discordia.app.ui.components.DxIcons
import com.discordia.app.ui.components.IconAction
import com.discordia.app.ui.components.ModalButton
import com.discordia.app.ui.components.ModalCard
import com.discordia.app.ui.components.ModalFooter
import com.discordia.app.ui.components.TouchTarget
import com.discordia.app.ui.settings.SelectField
import com.discordia.app.ui.workspace.truncatePubkey

@Composable
private fun Heading(text: String, modifier: Modifier = Modifier) {
    Text(text.uppercase(), color = Ember.colors.textMuted, fontSize = 10.sp, fontWeight = FontWeight.SemiBold, letterSpacing = 0.05.em, modifier = modifier)
}

@Composable
private fun WhereItRuns(online: Boolean, channelName: String?) {
    val (key, name) = whereItRuns(online, channelName)
    Text(if (name != null) t(key, name) else t(key), color = Ember.colors.textDim, fontSize = 10.sp)
}

/**
 * `BotCommandsSection`: a bot's buttons on its profile card, run in the selected text channel. One
 * with fields opens the form instead of running.
 */
@OptIn(ExperimentalLayoutApi::class)
@Composable
fun BotCommandsSection(set: BotCommandSet, channelName: String?, onPress: (BotCommand) -> Unit) {
    if (set.commands.isEmpty()) return
    val colors = Ember.colors
    val usable = set.online && channelName != null
    Column(Modifier.padding(top = 12.dp)) {
        Row(Modifier.fillMaxWidth().padding(bottom = 6.dp), verticalAlignment = Alignment.CenterVertically) {
            Heading(t("Commands"), Modifier.weight(1f))
            WhereItRuns(set.online, channelName)
        }
        FlowRow(horizontalArrangement = Arrangement.spacedBy(6.dp), verticalArrangement = Arrangement.spacedBy(6.dp)) {
            for (command in set.commands) {
                val shape = RoundedCornerShape(8.dp)
                Box(
                    Modifier
                        .heightIn(min = TouchTarget)
                        .alpha(if (usable) 1f else 0.4f)
                        .clickable(enabled = usable, role = Role.Button, onClickLabel = command.description.ifEmpty { null }) { onPress(command) },
                    contentAlignment = Alignment.Center,
                ) {
                    Text(
                        if (command.options.isEmpty()) command.label else command.label + " …",
                        color = colors.text,
                        fontSize = 12.sp,
                        modifier = Modifier.clip(shape).border(1.dp, colors.border, shape).padding(horizontal = 10.dp, vertical = 4.dp),
                    )
                }
            }
        }
    }
}

/** What the command form asks of the page. */
class CommandActions(
    val onValue: (optionId: String, value: String) -> Unit,
    val onPicked: (optionId: String, pubkeys: List<String>) -> Unit,
    val onRun: () -> Unit,
    val onClose: () -> Unit,
)

/** `CommandDialog`: the fields the choices so far call for; Run checks them as the server will. */
@Composable
fun CommandDialog(
    set: BotCommandSet,
    command: BotCommand,
    channelName: String?,
    people: List<Person>,
    values: Map<String, String>,
    picked: Map<String, List<String>>,
    error: String?,
    actions: CommandActions,
) {
    val colors = Ember.colors
    val i18n = LocalI18n.current
    val runnable = set.online && channelName != null
    ModalCard(onDismiss = actions.onClose, maxWidth = 416.dp) {
        Row(Modifier.fillMaxWidth().padding(start = 16.dp, end = 4.dp, top = 8.dp, bottom = 8.dp), verticalAlignment = Alignment.CenterVertically) {
            Column(Modifier.weight(1f)) {
                Text(command.label, color = colors.accent, fontSize = 14.sp, fontWeight = FontWeight.Medium, maxLines = 1, overflow = TextOverflow.Ellipsis)
                Text(set.botName, color = colors.textDim, fontSize = 11.sp, maxLines = 1, overflow = TextOverflow.Ellipsis)
            }
            WhereItRuns(set.online, channelName)
            IconAction(DxIcons.Close, t("Close"), onClick = actions.onClose, tint = colors.textDim, iconSize = 16.dp)
        }
        Box(Modifier.fillMaxWidth().heightIn(min = 1.dp, max = 1.dp).background(colors.border))
        Column(
            Modifier
                .weight(1f, fill = false)
                .verticalScroll(rememberScrollState())
                .padding(16.dp),
            verticalArrangement = Arrangement.spacedBy(12.dp),
        ) {
            if (command.description.isNotEmpty()) Text(command.description, color = colors.textMuted, fontSize = 12.sp)
            for (option in shownOptions(command, values)) {
                Column(verticalArrangement = Arrangement.spacedBy(4.dp)) {
                    Row(verticalAlignment = Alignment.CenterVertically) {
                        Heading(option.label)
                        if (!option.required) Text(" " + t("(optional)"), color = colors.textMuted, fontSize = 10.sp)
                    }
                    if (option.description.isNotEmpty()) Text(option.description, color = colors.textDim, fontSize = 11.sp)
                    Field(option, values[option.id].orEmpty(), picked[option.id].orEmpty(), people, actions)
                }
            }
            error?.let {
                Text(i18n.message(it), color = colors.danger, fontSize = 12.sp, modifier = Modifier.semantics { liveRegion = LiveRegionMode.Assertive })
            }
        }
        ModalFooter {
            ModalButton(t("Cancel"), colors.textMuted, outlined = false, onClick = actions.onClose)
            Box(Modifier.alpha(if (runnable) 1f else 0.4f)) {
                ModalButton(t("Run"), colors.accent, outlined = true, uppercase = false) { if (runnable) actions.onRun() }
            }
        }
    }
}

@Composable
private fun Field(option: CommandOption, current: String, chosen: List<String>, people: List<Person>, actions: CommandActions) {
    when (val kind = option.kind) {
        is OptionKind.Text -> ToolField(current, { actions.onValue(option.id, it) }, null, maxChars = kind.maxLen, label = option.label)
        is OptionKind.Integer -> ToolField(
            current,
            { actions.onValue(option.id, it) },
            "${kind.min} – ${kind.max}",
            label = option.label,
            keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Number),
        )
        is OptionKind.Choice -> {
            val choices = kind.choices.map { it.value to it.label }
            val options = if (option.required) choices else listOf("" to "—") + choices
            SelectField(
                description = option.label,
                current = options.firstOrNull { it.first == current }?.second ?: "—",
                options = options,
                onPick = { actions.onValue(option.id, it) },
            )
        }
        is OptionKind.Members -> MemberPicker(option, kind.max, chosen, people, actions)
    }
}

/** `member_picker`: chips for who is picked, and a list that narrows by name or key as you type. */
@OptIn(ExperimentalLayoutApi::class)
@Composable
private fun MemberPicker(option: CommandOption, max: Int, chosen: List<String>, people: List<Person>, actions: CommandActions) {
    val colors = Ember.colors
    var needle by rememberSaveable(option.id) { mutableStateOf("") }
    var open by rememberSaveable(option.id) { mutableStateOf(false) }
    val full = chosen.size >= max && max > 1
    Column(verticalArrangement = Arrangement.spacedBy(4.dp)) {
        val chips = chosen.mapNotNull { key -> people.firstOrNull { it.pubkey == key } }
        if (chips.isNotEmpty()) {
            FlowRow(horizontalArrangement = Arrangement.spacedBy(4.dp), verticalArrangement = Arrangement.spacedBy(4.dp)) {
                for (person in chips) {
                    val shape = RoundedCornerShape(6.dp)
                    Row(
                        Modifier.clip(shape).background(colors.accentSoft).border(1.dp, colors.accent, shape).padding(start = 8.dp),
                        verticalAlignment = Alignment.CenterVertically,
                    ) {
                        Text(person.name, color = colors.accent, fontSize = 12.sp)
                        val remove = t("Remove")
                        Box(
                            Modifier
                                .heightIn(min = 32.dp)
                                .clickable(role = Role.Button, onClickLabel = remove) { actions.onPicked(option.id, chosen - person.pubkey) }
                                .padding(horizontal = 8.dp),
                            contentAlignment = Alignment.Center,
                        ) {
                            Text("×", color = colors.accent, fontSize = 14.sp)
                        }
                    }
                }
            }
        }
        Box(Modifier.alpha(if (full) 0.5f else 1f)) {
            ToolField(
                needle,
                {
                    if (!full) {
                        needle = it
                        open = true
                    }
                },
                t("Search by name or npub"),
                label = option.label,
                onFocused = { if (!full) open = true },
            )
        }
        if (open && !full) {
            val matches = pickerMatches(people, chosen, needle)
            val shape = RoundedCornerShape(4.dp)
            Column(
                Modifier
                    .fillMaxWidth()
                    .heightIn(max = 192.dp)
                    .clip(shape)
                    .background(colors.panelSolid)
                    .border(1.dp, colors.border, shape)
                    .verticalScroll(rememberScrollState())
                    .padding(vertical = 4.dp),
            ) {
                if (matches.isEmpty()) Text(t("No one matches"), color = colors.textDim, fontSize = 12.sp, modifier = Modifier.padding(8.dp))
                for (person in matches) {
                    Row(
                        Modifier
                            .fillMaxWidth()
                            .heightIn(min = TouchTarget)
                            .clickable(role = Role.Button) {
                                val next = pickMember(chosen, person.pubkey, max)
                                actions.onPicked(option.id, next)
                                needle = ""
                                if (next.size >= max) open = false
                            }
                            .padding(horizontal = 8.dp),
                        verticalAlignment = Alignment.CenterVertically,
                        horizontalArrangement = Arrangement.spacedBy(8.dp),
                    ) {
                        Text(person.name, color = colors.text, fontSize = 12.sp, maxLines = 1, overflow = TextOverflow.Ellipsis, modifier = Modifier.weight(1f))
                        Text(truncatePubkey(person.npub), color = colors.textDim, fontFamily = MonoFamily, fontSize = 10.sp)
                    }
                }
            }
        }
    }
}

/** `CommandNotes`: a bot's private answers in this channel, under the messages; only this session has them. */
@Composable
fun CommandNoteCard(note: CommandNote, onDismiss: () -> Unit) {
    val colors = Ember.colors
    val shape = RoundedCornerShape(8.dp)
    Column(
        Modifier
            .padding(horizontal = 16.dp, vertical = 4.dp)
            .fillMaxWidth()
            .clip(shape)
            .border(1.dp, colors.border, shape)
            .padding(start = 12.dp, top = 4.dp, bottom = 8.dp),
    ) {
        Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            Text(note.botName, color = colors.accent, fontSize = 12.sp, fontWeight = FontWeight.SemiBold)
            Text(t("only you can see this").uppercase(), color = colors.textDim, fontSize = 10.sp, letterSpacing = 0.05.em, modifier = Modifier.weight(1f))
            Box(
                Modifier
                    .heightIn(min = TouchTarget)
                    .clickable(role = Role.Button, onClick = onDismiss)
                    .padding(horizontal = 12.dp),
                contentAlignment = Alignment.Center,
            ) {
                Text(t("Dismiss").uppercase(), color = colors.textDim, fontSize = 10.sp, letterSpacing = 0.05.em)
            }
        }
        Text(note.content, color = colors.text, fontSize = 14.sp, modifier = Modifier.padding(end = 12.dp))
    }
}
