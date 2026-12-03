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
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Checkbox
import androidx.compose.material3.CheckboxDefaults
import androidx.compose.material3.Icon
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateListOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.saveable.listSaver
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.runtime.snapshots.SnapshotStateList
import androidx.compose.runtime.toMutableStateList
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.semantics.LiveRegionMode
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.liveRegion
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.semantics.stateDescription
import androidx.compose.ui.semantics.toggleableState
import androidx.compose.ui.state.ToggleableState
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.em
import androidx.compose.ui.unit.sp
import com.discordia.app.i18n.LocalI18n
import com.discordia.app.i18n.t
import com.discordia.app.model.Poll
import com.discordia.app.model.PollAnswer
import com.discordia.app.model.PollRules
import com.discordia.app.theme.Ember
import com.discordia.app.ui.components.DxIcons
import com.discordia.app.ui.components.ModalButton
import com.discordia.app.ui.components.ModalCard
import com.discordia.app.ui.components.ModalFooter
import com.discordia.app.ui.components.ModalHeading
import com.discordia.app.ui.components.TouchTarget
import com.discordia.app.ui.settings.SelectField
import kotlinx.coroutines.launch

/** `PollCard`: the question is the row's [question]; a vote shows at once, the server's count replaces it. */
@OptIn(ExperimentalLayoutApi::class)
@Composable
fun PollCard(question: String, poll: Poll, onVote: (Int) -> Unit, onEnd: () -> Unit) {
    val colors = Ember.colors
    val i18n = LocalI18n.current
    val shape = RoundedCornerShape(8.dp)
    Column(
        Modifier
            .padding(top = 4.dp)
            .widthIn(max = 448.dp)
            .fillMaxWidth()
            .clip(shape)
            .background(colors.panel2)
            .border(1.dp, colors.border, shape)
            .padding(horizontal = 12.dp, vertical = 10.dp),
        verticalArrangement = Arrangement.spacedBy(8.dp),
    ) {
        Text(question, color = colors.text, fontSize = 14.sp, fontWeight = FontWeight.SemiBold)
        Text(if (poll.multiple) t("Pick one or more") else t("Pick one"), color = colors.textDim, fontSize = 10.5.sp)
        Column(verticalArrangement = Arrangement.spacedBy(6.dp)) {
            poll.answers.forEachIndexed { index, answer ->
                PollOption(answer, multiple = poll.multiple, locked = poll.locked) {
                    if (!poll.locked) onVote(index)
                }
            }
        }
        FlowRow(
            horizontalArrangement = Arrangement.spacedBy(8.dp),
            verticalArrangement = Arrangement.spacedBy(4.dp),
            modifier = Modifier.fillMaxWidth(),
        ) {
            val dim = colors.textDim
            val parts = buildList {
                add(i18n.plural("{0} vote", "{0} votes", poll.total))
                add(poll.status)
                if (poll.anonymous) add(i18n.t("Anonymous"))
                if (poll.finalNote) add(i18n.t("Votes are final"))
            }
            Text(
                parts.joinToString(" · "),
                color = dim,
                fontSize = 10.5.sp,
                modifier = Modifier.align(Alignment.CenterVertically).semantics { liveRegion = LiveRegionMode.Polite },
            )
            if (poll.open && poll.canEnd) {
                Box(Modifier.weight(1f))
                Box(
                    Modifier
                        .heightIn(min = TouchTarget)
                        .clip(RoundedCornerShape(4.dp))
                        .clickable(role = Role.Button, onClick = onEnd)
                        .padding(horizontal = 8.dp),
                    contentAlignment = Alignment.Center,
                ) {
                    Text(t("End poll").uppercase(), color = dim, fontSize = 10.sp, letterSpacing = 0.05.em)
                }
            }
        }
    }
}

@Composable
private fun PollOption(answer: PollAnswer, multiple: Boolean, locked: Boolean, onPress: () -> Unit) {
    val colors = Ember.colors
    val shape = RoundedCornerShape(6.dp)
    val chosen = answer.chosen
    Box(
        Modifier
            .fillMaxWidth()
            .heightIn(min = 40.dp)
            .clip(shape)
            .border(1.dp, if (chosen) colors.accent else colors.border, shape)
            .clickable(enabled = !locked, role = if (multiple) Role.Checkbox else Role.RadioButton, onClick = onPress)
            .semantics(mergeDescendants = true) {
                toggleableState = ToggleableState(chosen)
                if (answer.voters.isNotEmpty()) stateDescription = answer.voters
            },
    ) {
        Box(Modifier.matchParentSize()) {
            Box(Modifier.fillMaxHeight().fillMaxWidth(answer.percent.coerceIn(0, 100) / 100f).background(colors.accentSoft))
        }
        Row(
            Modifier.fillMaxWidth().padding(horizontal = 10.dp, vertical = 6.dp),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(8.dp),
        ) {
            Box(
                Modifier
                    .size(16.dp)
                    .clip(CircleShape)
                    .background(if (chosen) colors.accent else Color.Transparent)
                    .then(if (chosen) Modifier else Modifier.border(1.dp, colors.edgeStrong, CircleShape)),
                contentAlignment = Alignment.Center,
            ) {
                if (chosen) Icon(DxIcons.Check, contentDescription = null, tint = Color(0xFF1A1206), modifier = Modifier.size(12.dp))
            }
            Text(answer.text, color = colors.text, fontSize = 12.5.sp, modifier = Modifier.weight(1f))
            Text("${answer.percent}% · ${answer.count}", color = colors.textMuted, fontSize = 11.sp)
        }
    }
}

private val AnswerSaver = listSaver<SnapshotStateList<String>, String>(save = { it.toList() }, restore = { it.toMutableStateList() })

/** `PollForm`: two answers to start, up to the rules' most; [onPost] is the core's check and send. */
@Composable
fun PollDialog(
    rules: PollRules,
    onPost: suspend (question: String, answers: List<String>, anonymous: Boolean, multiple: Boolean, changeable: Boolean, duration: Int) -> Result<Unit>,
    onPosted: () -> Unit,
    onClose: () -> Unit,
) {
    val colors = Ember.colors
    val i18n = LocalI18n.current
    val scope = rememberCoroutineScope()
    var question by rememberSaveable { mutableStateOf("") }
    val answers = rememberSaveable(saver = AnswerSaver) { mutableStateListOf("", "") }
    var anonymous by rememberSaveable { mutableStateOf(false) }
    var multiple by rememberSaveable { mutableStateOf(false) }
    var changeable by rememberSaveable { mutableStateOf(true) }
    var duration by rememberSaveable { mutableIntStateOf(defaultDuration(rules)) }
    var error by rememberSaveable { mutableStateOf<String?>(null) }
    var posting by remember { mutableStateOf(false) }
    val submit = submit@{
        if (posting) return@submit
        posting = true
        scope.launch {
            // Blank rows are spare answers the form offered, not answers.
            onPost(question, answers.filter { it.isNotBlank() }, anonymous, multiple, changeable, duration)
                .onSuccess { onPosted() }
                .onFailure { error = it.message ?: it.toString() }
            posting = false
        }
        Unit
    }
    val durationLabel = rules.durations.firstOrNull { it.index == duration }?.label ?: ""
    ModalCard(onDismiss = onClose, maxWidth = 416.dp) {
        ModalHeading(t("Create a poll"), color = colors.text)
        Column(
            Modifier
                .weight(1f, fill = false)
                .verticalScroll(rememberScrollState())
                .padding(horizontal = 16.dp, vertical = 12.dp),
            verticalArrangement = Arrangement.spacedBy(12.dp),
        ) {
            ToolField(question, { question = it; error = null }, t("Ask a question"), maxChars = rules.questionChars)
            Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
                answers.forEachIndexed { index, answer ->
                    Row(verticalAlignment = Alignment.CenterVertically) {
                        ToolField(
                            answer,
                            { answers[index] = it; error = null },
                            t("Answer {0}", (index + 1).toString()),
                            modifier = Modifier.weight(1f),
                            maxChars = rules.answerChars,
                        )
                        if (answers.size > rules.minAnswers) {
                            val remove = t("Remove answer")
                            Box(
                                Modifier
                                    .size(TouchTarget)
                                    .clickable(role = Role.Button, onClickLabel = remove) { answers.removeAt(index) }
                                    .semantics { contentDescription = remove },
                                contentAlignment = Alignment.Center,
                            ) {
                                Icon(DxIcons.Close, contentDescription = null, tint = colors.textDim, modifier = Modifier.size(14.dp))
                            }
                        }
                    }
                }
                if (answers.size < rules.maxAnswers) {
                    Row(
                        Modifier
                            .heightIn(min = TouchTarget)
                            .clip(RoundedCornerShape(6.dp))
                            .clickable(role = Role.Button) { answers.add("") }
                            .padding(horizontal = 8.dp),
                        verticalAlignment = Alignment.CenterVertically,
                        horizontalArrangement = Arrangement.spacedBy(6.dp),
                    ) {
                        Icon(DxIcons.Plus, contentDescription = null, tint = colors.textMuted, modifier = Modifier.size(14.dp))
                        Text(t("Add answer"), color = colors.textMuted, fontSize = 11.5.sp)
                    }
                }
            }
            Column {
                HintCheck(anonymous, { anonymous = it }, t("Anonymous"), t("Nobody sees who voted for what."))
                HintCheck(multiple, { multiple = it }, t("Multiple choice"), t("Voters may pick more than one answer."))
                HintCheck(changeable, { changeable = it }, t("Allow changing votes"), t("Voters may change or take back their vote while the poll is open."))
            }
            Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                Text(t("Ends after"), color = colors.text, fontSize = 12.sp, modifier = Modifier.weight(1f))
                SelectField(
                    description = t("Ends after"),
                    current = durationLabel,
                    options = rules.durations.map { it.index to it.label },
                    onPick = { duration = it },
                    modifier = Modifier.weight(1f),
                )
            }
            error?.let {
                Text(i18n.message(it), color = colors.danger, fontSize = 11.sp, modifier = Modifier.semantics { liveRegion = LiveRegionMode.Assertive })
            }
        }
        ModalFooter {
            ModalButton(t("Cancel"), colors.textMuted, outlined = false, onClick = onClose)
            ModalButton(t("Post poll"), colors.accent, outlined = true, uppercase = false) { submit() }
        }
    }
}

/** `Check`: a box with its label and, under it, what it means. */
@Composable
fun HintCheck(checked: Boolean, onChange: (Boolean) -> Unit, label: String, hint: String) {
    val colors = Ember.colors
    Row(
        Modifier
            .fillMaxWidth()
            .heightIn(min = TouchTarget)
            .clickable(role = Role.Checkbox) { onChange(!checked) }
            .semantics(mergeDescendants = true) { toggleableState = ToggleableState(checked) },
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Checkbox(
            checked = checked,
            onCheckedChange = null,
            colors = CheckboxDefaults.colors(checkedColor = colors.accent, uncheckedColor = colors.border),
        )
        Column(Modifier.padding(start = 4.dp)) {
            Text(label, color = colors.text, fontSize = 12.sp)
            Text(hint, color = colors.textDim, fontSize = 10.5.sp)
        }
    }
}
