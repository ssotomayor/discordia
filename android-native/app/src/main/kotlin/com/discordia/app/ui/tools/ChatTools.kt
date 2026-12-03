package com.discordia.app.ui.tools

import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.gestures.detectTapGestures
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.KeyboardActions
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.shadow
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Rect
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.hapticfeedback.HapticFeedbackType
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.layout.LayoutCoordinates
import androidx.compose.ui.layout.boundsInRoot
import androidx.compose.ui.layout.onGloballyPositioned
import androidx.compose.ui.platform.LocalHapticFeedback
import androidx.compose.ui.semantics.LiveRegionMode
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.liveRegion
import androidx.compose.ui.semantics.paneTitle
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.text.style.TextDecoration
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.em
import androidx.compose.ui.unit.sp
import com.discordia.app.i18n.LocalI18n
import com.discordia.app.i18n.t
import com.discordia.app.model.FileLimits
import com.discordia.app.model.Member
import com.discordia.app.model.MessageRow
import com.discordia.app.theme.Ember
import com.discordia.app.ui.chat.MessageContent
import com.discordia.app.ui.chat.clockTime
import com.discordia.app.ui.chat.discriminator
import com.discordia.app.ui.components.Avatar
import com.discordia.app.ui.components.DxIcons
import com.discordia.app.ui.components.IconAction
import com.discordia.app.ui.components.TouchTarget
import com.discordia.app.ui.settings.CheckRow
import com.discordia.app.ui.settings.SelectField
import java.time.ZoneId
import kotlinx.coroutines.launch

/** `ChatTools`' buttons: Search, Pinned, and File limits for whoever may manage the guild. */
@Composable
fun ChatToolButtons(open: ToolPanel?, editFiles: Boolean, onToggle: (ToolPanel) -> Unit) {
    HeaderTool(DxIcons.Search, t("Search messages"), open == ToolPanel.Search) { onToggle(ToolPanel.Search) }
    HeaderTool(DxIcons.Pin, t("Pinned messages"), open == ToolPanel.Pins) { onToggle(ToolPanel.Pins) }
    if (editFiles) HeaderTool(DxIcons.Sliders, t("File limits"), open == ToolPanel.Files) { onToggle(ToolPanel.Files) }
}

/** What a result row asks of the page: its time jumps, a long press opens the message menu. */
class ResultActions(
    val onJump: (MessageRow) -> Unit,
    val onLongPress: (MessageRow, Offset, Rect) -> Unit,
    val onLink: (String) -> Unit,
)

/**
 * The open tool's popover, anchored to the chat pane under its header (trap 22): a search form and
 * results, the pins, or the guild's file limits.
 */
@Composable
fun ChatToolsPanel(
    tools: ToolsViewModel,
    channelId: String,
    guildId: String?,
    members: List<Member>,
    customEmoji: Set<String>,
    limits: FileLimits?,
    results: ResultActions,
) {
    val panel = tools.panel ?: return
    val colors = Ember.colors
    val title = when (panel) {
        ToolPanel.Search -> t("Search messages")
        ToolPanel.Pins -> t("Pinned messages")
        ToolPanel.Files -> t("File limits")
    }
    val shape = RoundedCornerShape(12.dp)
    BoxWithConstraints(Modifier.fillMaxSize()) {
        Box(
            Modifier
                .fillMaxSize()
                .clickable(interactionSource = remember { MutableInteractionSource() }, indication = null, onClickLabel = t("Close"), onClick = tools::closePanel),
        )
        Column(
            Modifier
                .align(Alignment.TopEnd)
                .padding(top = 52.dp, end = 12.dp, start = 12.dp)
                .widthIn(max = 480.dp)
                .fillMaxWidth()
                .heightIn(max = maxHeight * 0.7f)
                .shadow(12.dp, shape)
                .clip(shape)
                .background(colors.panelSolid)
                .border(1.dp, colors.border, shape)
                .clickable(interactionSource = remember { MutableInteractionSource() }, indication = null, onClick = {})
                .semantics { paneTitle = title },
        ) {
            Row(Modifier.fillMaxWidth().height(TouchTarget).padding(start = 12.dp), verticalAlignment = Alignment.CenterVertically) {
                Text(title.uppercase(), color = colors.textDim, fontSize = 11.sp, letterSpacing = 0.05.em, modifier = Modifier.weight(1f))
                IconAction(DxIcons.Close, t("Close"), onClick = tools::closePanel, tint = colors.textMuted, iconSize = 16.dp)
            }
            Box(Modifier.fillMaxWidth().height(1.dp).background(colors.border))
            Column(
                Modifier.weight(1f, fill = false).verticalScroll(rememberScrollState()).padding(12.dp),
                verticalArrangement = Arrangement.spacedBy(12.dp),
            ) {
                tools.toolError?.let { ErrorLine(it) }
                if (panel == ToolPanel.Files && limits != null && limits.canEdit && guildId != null) {
                    FileLimitsPane(limits) { tools.core.setFileLimits(guildId, it.filesKb, it.avatarsKb, it.stickersKb, it.days) }
                }
                if (panel == ToolPanel.Search) SearchFormView(tools, channelId, members)
                if (panel != ToolPanel.Files) Results(tools, channelId, panel == ToolPanel.Pins, customEmoji, results)
            }
        }
    }
}

@Composable
private fun ErrorLine(message: String) {
    Text(
        LocalI18n.current.message(message),
        color = Ember.colors.danger,
        fontSize = 12.sp,
        modifier = Modifier.semantics { liveRegion = LiveRegionMode.Assertive },
    )
}

@Composable
private fun SearchFormView(tools: ToolsViewModel, channelId: String, members: List<Member>) {
    val colors = Ember.colors
    val form = tools.search
    val run = { tools.runSearch(channelId, 0, onlyPins = false) }
    Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
        ToolField(
            form.text,
            { tools.editSearch(form.copy(text = it)) },
            t("Search messages"),
            maxChars = 200,
            keyboardOptions = KeyboardOptions(imeAction = ImeAction.Search),
            keyboardActions = KeyboardActions(onSearch = { run() }),
        )
        val anyAuthor = t("Any author")
        SelectField(
            description = anyAuthor,
            current = members.firstOrNull { it.pubkey == form.author }?.username ?: anyAuthor,
            options = listOf("" to anyAuthor) + members.map { it.pubkey to it.username },
            onPick = { tools.editSearch(form.copy(author = it)) },
        )
        Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(4.dp)) {
                val label = t("From (UTC)")
                Text(label, color = colors.textDim, fontSize = 12.sp)
                OptionalDateField(parseIsoDate(form.after), label) { tools.editSearch(form.copy(after = it?.let(::isoDate).orEmpty())) }
            }
            Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(4.dp)) {
                val label = t("Through (UTC)")
                Text(label, color = colors.textDim, fontSize = 12.sp)
                OptionalDateField(parseIsoDate(form.before), label) { tools.editSearch(form.copy(before = it?.let(::isoDate).orEmpty())) }
            }
        }
        Row(verticalAlignment = Alignment.CenterVertically) {
            CheckRow(t("Has attachment"), form.hasAttachment, { tools.editSearch(form.copy(hasAttachment = it)) }, Modifier.weight(1f), size = 12f)
            CheckRow(t("Pinned"), form.pinnedOnly, { tools.editSearch(form.copy(pinnedOnly = it)) }, Modifier.weight(1f), size = 12f)
        }
        Box(Modifier.fillMaxWidth(), contentAlignment = Alignment.CenterEnd) {
            SecondaryAction(t("Search"), run, color = colors.accent, border = colors.accent)
        }
    }
}

@Composable
private fun Results(tools: ToolsViewModel, channelId: String, pins: Boolean, customEmoji: Set<String>, actions: ResultActions) {
    val colors = Ember.colors
    val found = tools.results
    if (found == null) {
        if (tools.searching) Centered(t("Searching…"))
        return
    }
    if (found.rows.isEmpty()) Centered(if (pins) t("Nothing is pinned here.") else t("No matching messages."))
    Column(Modifier.fillMaxWidth()) {
        Box(Modifier.fillMaxWidth().height(1.dp).background(colors.border))
        for (row in found.rows) ResultRow(row, customEmoji, actions)
    }
    val offset = found.offset
    if (found.hasNewer || found.hasOlder) {
        Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(8.dp, Alignment.CenterHorizontally)) {
            if (found.hasNewer) SecondaryAction(t("Newer"), { tools.runSearch(channelId, newerOffset(offset), pins) })
            if (found.hasOlder) SecondaryAction(t("Older"), { tools.runSearch(channelId, olderOffset(offset), pins) })
        }
    }
}

@Composable
private fun Centered(text: String) {
    Text(text, color = Ember.colors.textDim, fontSize = 12.sp, textAlign = TextAlign.Center, modifier = Modifier.fillMaxWidth().padding(vertical = 16.dp))
}

/** `MessageRow` with `on_jump`: its time is the jump; text only, as a result is read and then jumped to. */
@Composable
private fun ResultRow(row: MessageRow, customEmoji: Set<String>, actions: ResultActions) {
    val colors = Ember.colors
    val haptics = LocalHapticFeedback.current
    val zone = remember { ZoneId.systemDefault() }
    val latest by rememberUpdatedState(row)
    var coordinates by remember { mutableStateOf<LayoutCoordinates?>(null) }
    Row(
        Modifier
            .fillMaxWidth()
            .onGloballyPositioned { coordinates = it }
            .pointerInput(Unit) {
                detectTapGestures(onLongPress = { at ->
                    coordinates?.let { coords ->
                        haptics.performHapticFeedback(HapticFeedbackType.LongPress)
                        actions.onLongPress(latest, coords.localToRoot(at), coords.boundsInRoot())
                    }
                })
            }
            .padding(vertical = 6.dp),
        horizontalArrangement = Arrangement.spacedBy(12.dp),
    ) {
        Avatar(row.authorAvatar, row.authorName, size = 36.dp, fontSize = 14f, modifier = Modifier.padding(top = 2.dp))
        Column(Modifier.weight(1f)) {
            Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                Text(
                    row.authorName + " #" + discriminator(row.authorPubkey),
                    color = Color(row.nameColor),
                    fontSize = 14.sp,
                    fontWeight = FontWeight.SemiBold,
                    maxLines = 1,
                    overflow = TextOverflow.Ellipsis,
                    modifier = Modifier.weight(1f, fill = false),
                )
                Box(
                    Modifier
                        .heightIn(min = 32.dp)
                        .clickable(role = Role.Button, onClickLabel = t("Jump to message")) { actions.onJump(row) },
                    contentAlignment = Alignment.Center,
                ) {
                    Text(clockTime(row.createdAtMillis, zone), color = colors.textDim, fontSize = 10.sp, textDecoration = TextDecoration.Underline)
                }
            }
            if (row.nodes.isNotEmpty()) MessageContent(row, customEmoji, null, actions.onLink)
            if (row.pinned) Text(t("📌 Pinned"), color = colors.textDim, fontSize = 12.sp)
        }
    }
}

/** `FileLimits`: refilled whenever the fetched limits change; the core's refusal shows under the fields. */
@Composable
private fun FileLimitsPane(limits: FileLimits, onSave: suspend (FileLimitValues) -> Result<Unit>) {
    val colors = Ember.colors
    val i18n = LocalI18n.current
    val scope = rememberCoroutineScope()
    val initial = FileLimitsForm.of(limits)
    var files by rememberSaveable(limits) { mutableStateOf(initial.filesKb) }
    var avatars by rememberSaveable(limits) { mutableStateOf(initial.avatarsKb) }
    var stickers by rememberSaveable(limits) { mutableStateOf(initial.stickersKb) }
    var days by rememberSaveable(limits) { mutableStateOf(initial.days) }
    var refusal by rememberSaveable(limits) { mutableStateOf<String?>(null) }
    val ceiling = t("This server allows at most {0} KB for files, {1} KB for avatars, {2} KB for stickers and {3} days.", *limitArguments(limits))
    Column(verticalArrangement = Arrangement.spacedBy(10.dp)) {
        Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            NumberField(t("Chat files & photos (KB)"), files, Modifier.weight(1f)) { files = it }
            NumberField(t("Avatars & banners (KB)"), avatars, Modifier.weight(1f)) { avatars = it }
        }
        Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            NumberField(t("Emojis & stickers (KB)"), stickers, Modifier.weight(1f)) { stickers = it }
            NumberField(t("Keep for (days)"), days, Modifier.weight(1f)) { days = it }
        }
        Row(verticalAlignment = Alignment.CenterVertically) {
            Box(Modifier.weight(1f)) {
                refusal?.let {
                    Text(
                        it,
                        color = colors.danger,
                        fontSize = 12.sp,
                        modifier = Modifier.semantics { liveRegion = LiveRegionMode.Assertive },
                    )
                }
            }
            SecondaryAction(t("Save"), {
                val next = fileLimitValues(FileLimitsForm(files, avatars, stickers, days))
                if (next == null) {
                    refusal = ceiling
                } else {
                    refusal = null
                    scope.launch { onSave(next).onFailure { refusal = i18n.message(it.message ?: it.toString()) } }
                }
            }, color = colors.accent, border = colors.accent)
        }
    }
}

@Composable
private fun NumberField(label: String, value: String, modifier: Modifier, onChange: (String) -> Unit) {
    Column(modifier, verticalArrangement = Arrangement.spacedBy(4.dp)) {
        Text(label, color = Ember.colors.textDim, fontSize = 12.sp)
        ToolField(value, onChange, null, label = label, keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Number))
    }
}
