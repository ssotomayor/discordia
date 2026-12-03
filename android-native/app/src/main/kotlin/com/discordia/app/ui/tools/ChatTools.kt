package com.discordia.app.ui.tools

import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.gestures.detectTapGestures
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.sizeIn
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.KeyboardActions
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.key
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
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
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.liveRegion
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.discordia.app.i18n.LocalI18n
import com.discordia.app.i18n.t
import com.discordia.app.model.Member
import com.discordia.app.model.MessageRow
import com.discordia.app.theme.DisplayFamily
import com.discordia.app.theme.DisplayTracking
import com.discordia.app.theme.Ember
import com.discordia.app.theme.MonoFamily
import com.discordia.app.ui.chat.MessageContent
import com.discordia.app.ui.chat.clockTime
import com.discordia.app.ui.components.Avatar
import com.discordia.app.ui.components.BottomSheet
import com.discordia.app.ui.components.DxIcons
import com.discordia.app.ui.components.IconAction
import com.discordia.app.ui.components.SectionLabel
import com.discordia.app.ui.components.ToneButton
import com.discordia.app.ui.components.TouchTarget
import com.discordia.app.ui.settings.CheckRow
import com.discordia.app.ui.settings.SelectField
import java.time.ZoneId

/** What a result row asks of the page: its time jumps, a long press opens the message menu. */
class ResultActions(
    val onJump: (MessageRow) -> Unit,
    val onLongPress: (MessageRow, Offset, Rect) -> Unit,
    val onLink: (String) -> Unit,
)

/**
 * The open tool as a sheet over the chat (trap 22): a search form with its results, or the
 * channel's pins, each a card that jumps to its message.
 */
@Composable
fun ChatToolsPanel(
    tools: ToolsViewModel,
    channelId: String,
    channelName: String,
    members: List<Member>,
    customEmoji: Set<String>,
    results: ResultActions,
) {
    val panel = tools.panel ?: return
    val colors = Ember.colors
    val pins = panel == ToolPanel.Pins
    BottomSheet(onDismiss = tools::closePanel) {
        Row(Modifier.fillMaxWidth().padding(start = 20.dp, end = 8.dp), verticalAlignment = Alignment.CenterVertically) {
            Column(Modifier.weight(1f)) {
                Text(
                    if (pins) t("Pinned messages") else t("Search messages"),
                    color = colors.text,
                    fontFamily = DisplayFamily,
                    letterSpacing = DisplayTracking,
                    fontWeight = FontWeight.Bold,
                    fontSize = 19.sp,
                    modifier = Modifier.semantics { heading() },
                )
                val count = tools.results?.rows?.size
                SectionLabel(if (pins && count != null) "# $channelName · $count" else "# $channelName")
            }
            IconAction(DxIcons.Close, t("Close"), onClick = tools::closePanel, iconSize = 22.dp)
        }
        Column(
            Modifier.padding(start = 14.dp, end = 14.dp, top = 6.dp, bottom = 12.dp),
            verticalArrangement = Arrangement.spacedBy(12.dp),
        ) {
            tools.toolError?.let { ErrorLine(it) }
            if (!pins) SearchFormView(tools, channelId, members)
            Results(tools, channelId, pins, customEmoji, results)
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
            ToneButton(t("Search"), run, tone = com.discordia.app.ui.components.ButtonTone.Soft)
        }
    }
}

@Composable
private fun Results(tools: ToolsViewModel, channelId: String, pins: Boolean, customEmoji: Set<String>, actions: ResultActions) {
    val found = tools.results
    if (found == null) {
        if (tools.searching) Centered(t("Searching…"))
        return
    }
    if (found.rows.isEmpty()) Centered(if (pins) t("Nothing is pinned here.") else t("No matching messages."))
    Column(Modifier.fillMaxWidth(), verticalArrangement = Arrangement.spacedBy(8.dp)) {
        for (row in found.rows) key(row.id) { ResultRow(row, customEmoji, labelPinned = !pins, actions) }
    }
    val offset = found.offset
    if (found.hasNewer || found.hasOlder) {
        Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(8.dp, Alignment.CenterHorizontally)) {
            if (found.hasNewer) ToneButton(t("Newer"), { tools.runSearch(channelId, newerOffset(offset), pins) })
            if (found.hasOlder) ToneButton(t("Older"), { tools.runSearch(channelId, olderOffset(offset), pins) })
        }
    }
}

@Composable
private fun Centered(text: String) {
    Text(
        text,
        color = Ember.colors.textDim,
        fontSize = 13.sp,
        textAlign = TextAlign.Center,
        modifier = Modifier.fillMaxWidth().padding(vertical = 20.dp).semantics { liveRegion = LiveRegionMode.Polite },
    )
}

/** One found message as a card; Jump goes to it, and a long press opens the message menu. [labelPinned] is for search, where not every row is a pin. */
@Composable
private fun ResultRow(row: MessageRow, customEmoji: Set<String>, labelPinned: Boolean, actions: ResultActions) {
    val colors = Ember.colors
    val haptics = LocalHapticFeedback.current
    val zone = remember { ZoneId.systemDefault() }
    val latest by rememberUpdatedState(row)
    var coordinates by remember { mutableStateOf<LayoutCoordinates?>(null) }
    val shape = RoundedCornerShape(16.dp)
    Column(
        Modifier
            .fillMaxWidth()
            .clip(shape)
            .background(colors.panel2)
            .border(1.dp, colors.border, shape)
            .onGloballyPositioned { coordinates = it }
            .pointerInput(Unit) {
                detectTapGestures(onLongPress = { at ->
                    coordinates?.let { coords ->
                        haptics.performHapticFeedback(HapticFeedbackType.LongPress)
                        actions.onLongPress(latest, coords.localToRoot(at), coords.boundsInRoot())
                    }
                })
            }
            .padding(start = 12.dp, end = 4.dp, bottom = 12.dp),
        verticalArrangement = Arrangement.spacedBy(2.dp),
    ) {
        Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            Avatar(row.authorAvatar, row.authorName, size = 28.dp, fontSize = 12f, corner = 8.dp)
            Text(
                row.authorName,
                color = Color(row.nameColor),
                fontSize = 13.5.sp,
                fontWeight = FontWeight.SemiBold,
                maxLines = 1,
                overflow = TextOverflow.Ellipsis,
                modifier = Modifier.weight(1f, fill = false),
            )
            Text(clockTime(row.createdAtMillis, zone), color = colors.textDim, fontFamily = MonoFamily, fontSize = 11.sp, modifier = Modifier.weight(1f))
            Box(
                Modifier
                    .sizeIn(minWidth = TouchTarget, minHeight = TouchTarget)
                    .clip(RoundedCornerShape(10.dp))
                    .clickable(role = Role.Button, onClickLabel = t("Jump to message")) { actions.onJump(row) }
                    .padding(horizontal = 10.dp),
                contentAlignment = Alignment.Center,
            ) {
                Text(t("Jump"), color = colors.accent, fontSize = 12.5.sp, fontWeight = FontWeight.SemiBold)
            }
        }
        Column(Modifier.padding(end = 8.dp)) {
            if (row.nodes.isNotEmpty()) MessageContent(row, customEmoji, null, actions.onLink)
            if (labelPinned && row.pinned) Text(t("📌 Pinned"), color = colors.textDim, fontSize = 12.sp)
        }
    }
}
