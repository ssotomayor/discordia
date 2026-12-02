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
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateListOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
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
import com.discordia.app.theme.Ember
import com.discordia.app.ui.components.DxIcons
import com.discordia.app.ui.components.ModalButton
import com.discordia.app.ui.components.ModalCard
import com.discordia.app.ui.components.ModalFooter
import com.discordia.app.ui.components.ModalHeading
import com.discordia.app.ui.components.TouchTarget
import com.discordia.app.ui.settings.SelectField
import kotlinx.coroutines.delay

/** `PollCard`: the question is the row's [question]; a vote shows at once, the server's count replaces it. */
@OptIn(ExperimentalLayoutApi::class)
@Composable
fun PollCard(question: String, poll: Poll, onVote: (List<Int>) -> Unit, onEnd: () -> Unit) {
    val colors = Ember.colors
    val i18n = LocalI18n.current
    var tick by remember(poll.closesAtMillis) { mutableIntStateOf(0) }
    LaunchedEffect(poll.closesAtMillis) {
        val at = poll.closesAtMillis ?: return@LaunchedEffect
        delay((at - System.currentTimeMillis()).coerceAtLeast(0) + 250)
        tick++
    }
    // Reading tick is what renders the card again once the end time passes.
    val now = tick.let { System.currentTimeMillis() }
    val open = poll.isOpen(now)
    val locked = pollLocked(poll, now)
    val total = poll.total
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
            poll.options.forEachIndexed { index, option ->
                val count = poll.counts.getOrNull(index) ?: 0
                PollOption(
                    option = option,
                    percent = pollPercent(count, total),
                    count = count,
                    chosen = index in poll.mine,
                    multiple = poll.multiple,
                    locked = locked,
                    who = poll.voters.getOrNull(index).orEmpty().joinToString(", "),
                ) {
                    if (!locked) onVote(nextChoices(poll, index))
                }
            }
        }
        FlowRow(
            horizontalArrangement = Arrangement.spacedBy(8.dp),
            verticalArrangement = Arrangement.spacedBy(4.dp),
            modifier = Modifier.fillMaxWidth(),
        ) {
            val dim = colors.textDim
            val (status, amount) = pollStatus(poll, now)
            val parts = buildList {
                add(i18n.plural("{0} vote", "{0} votes", total))
                add(if (amount != null) i18n.t(status, amount) else i18n.t(status))
                if (poll.anonymous) add(i18n.t("Anonymous"))
                if (open && !poll.changeable && poll.mine.isEmpty()) add(i18n.t("Votes are final"))
            }
            Text(
                parts.joinToString(" · "),
                color = dim,
                fontSize = 10.5.sp,
                modifier = Modifier.align(Alignment.CenterVertically).semantics { liveRegion = LiveRegionMode.Polite },
            )
            if (open && poll.canEnd) {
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
private fun PollOption(
    option: String,
    percent: Int,
    count: Int,
    chosen: Boolean,
    multiple: Boolean,
    locked: Boolean,
    who: String,
    onPress: () -> Unit,
) {
    val colors = Ember.colors
    val shape = RoundedCornerShape(6.dp)
    Box(
        Modifier
            .fillMaxWidth()
            .heightIn(min = 40.dp)
            .clip(shape)
            .border(1.dp, if (chosen) colors.accent else colors.border, shape)
            .clickable(enabled = !locked, role = if (multiple) Role.Checkbox else Role.RadioButton, onClick = onPress)
            .semantics(mergeDescendants = true) {
                toggleableState = ToggleableState(chosen)
                if (who.isNotEmpty()) stateDescription = who
            },
    ) {
        Box(Modifier.matchParentSize()) {
            Box(Modifier.fillMaxHeight().fillMaxWidth(percent / 100f).background(colors.accentSoft))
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
            Text(option, color = colors.text, fontSize = 12.5.sp, modifier = Modifier.weight(1f))
            Text("$percent% · $count", color = colors.textMuted, fontSize = 11.sp)
        }
    }
}

private val AnswerSaver = listSaver<SnapshotStateList<String>, String>(save = { it.toList() }, restore = { it.toMutableStateList() })

/** `PollForm`: two answers to start, up to ten; [onPost] gets what `validate_poll` stored. */
@Composable
fun PollDialog(onPost: (question: String, options: List<String>, anonymous: Boolean, multiple: Boolean, changeable: Boolean, durationSecs: Int?) -> Unit, onClose: () -> Unit) {
    val colors = Ember.colors
    val i18n = LocalI18n.current
    var question by rememberSaveable { mutableStateOf("") }
    val answers = rememberSaveable(saver = AnswerSaver) { mutableStateListOf("", "") }
    var anonymous by rememberSaveable { mutableStateOf(false) }
    var multiple by rememberSaveable { mutableStateOf(false) }
    var changeable by rememberSaveable { mutableStateOf(true) }
    var duration by rememberSaveable { mutableIntStateOf(DEFAULT_DURATION) }
    var error by rememberSaveable { mutableStateOf<String?>(null) }
    val submit = {
        pollToPost(question, answers.toList())
            .onSuccess { (q, options) -> onPost(q, options, anonymous, multiple, changeable, POLL_DURATIONS[duration].first) }
            .onFailure { error = it.message }
    }
    ModalCard(onDismiss = onClose, maxWidth = 416.dp) {
        ModalHeading(t("Create a poll"), color = colors.text)
        Column(
            Modifier
                .weight(1f, fill = false)
                .verticalScroll(rememberScrollState())
                .padding(horizontal = 16.dp, vertical = 12.dp),
            verticalArrangement = Arrangement.spacedBy(12.dp),
        ) {
            ToolField(question, { question = it; error = null }, t("Ask a question"), maxChars = POLL_QUESTION_CHARS)
            Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
                answers.forEachIndexed { index, answer ->
                    Row(verticalAlignment = Alignment.CenterVertically) {
                        ToolField(
                            answer,
                            { answers[index] = it; error = null },
                            t("Answer {0}", (index + 1).toString()),
                            modifier = Modifier.weight(1f),
                            maxChars = POLL_OPTION_CHARS,
                        )
                        if (answers.size > POLL_MIN_OPTIONS) {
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
                if (answers.size < POLL_MAX_OPTIONS) {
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
                    current = i18n.t(POLL_DURATIONS[duration].second),
                    options = POLL_DURATIONS.indices.map { it to i18n.t(POLL_DURATIONS[it].second) },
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
