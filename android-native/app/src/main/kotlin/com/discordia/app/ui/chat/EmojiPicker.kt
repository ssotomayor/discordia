package com.discordia.app.ui.chat

import androidx.compose.foundation.ExperimentalFoundationApi
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.combinedClickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.KeyboardActions
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Icon
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.derivedStateOf
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.alpha
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.draw.shadow
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.input.key.Key
import androidx.compose.ui.input.key.KeyEventType
import androidx.compose.ui.input.key.key
import androidx.compose.ui.input.key.onPreviewKeyEvent
import androidx.compose.ui.input.key.type
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.platform.LocalConfiguration
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.selected
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.em
import androidx.compose.ui.unit.min
import androidx.compose.ui.unit.sp
import com.discordia.app.i18n.LocalI18n
import com.discordia.app.i18n.t
import com.discordia.app.media.PictureSource
import com.discordia.app.model.CustomEmoji
import com.discordia.app.model.UnicodeEmoji
import com.discordia.app.theme.Ember
import com.discordia.app.theme.MonoFamily
import com.discordia.app.ui.components.DxIcons
import com.discordia.app.ui.components.DxTextField
import com.discordia.app.ui.components.Picture
import kotlinx.coroutines.launch

/** `.dxf-platform-mobile .dxf-emoji-popover`: at most 45% of the screen tall and 32 dp short of its width. */
@Composable
fun emojiPopoverWidth(): Dp = min((LocalConfiguration.current.screenWidthDp - 32).dp, 340.dp)

@Composable
private fun pickerBodyHeight(): Dp {
    val screen = LocalConfiguration.current.screenHeightDp
    return min(min(352.dp, (screen * 0.5f).dp), (screen * 0.45f).dp - 72.dp).coerceAtLeast(120.dp)
}

/** The popover every picker sits in: `bg-[var(--panel-solid)] border rounded-md shadow-lg`. */
fun Modifier.popoverFrame(background: Color, border: Color, radius: Dp = 6.dp): Modifier {
    val shape = RoundedCornerShape(radius)
    return shadow(14.dp, shape).clip(shape).background(background).border(1.dp, border, shape)
}

/** What the picker draws custom emoji from and does with a long press on one. */
class EmojiSaving(
    val onSave: suspend (CustomEmoji, String) -> Result<Unit>,
    val onRemove: (CustomEmoji) -> Unit,
)

/**
 * `EmojiPicker`, for the composer and reactions. The search is not focused on open: the soft
 * keyboard would cover the grid it is meant to narrow.
 */
@Composable
fun EmojiPicker(
    custom: List<CustomEmoji>,
    recent: List<String>,
    unicode: List<UnicodeEmoji>,
    isDm: Boolean,
    saving: EmojiSaving,
    onPick: (Suggestion) -> Unit,
    onEscape: () -> Unit,
    modifier: Modifier = Modifier,
) {
    val colors = Ember.colors
    var editing by rememberSaveable { mutableStateOf<String?>(null) }
    val target = editing?.let { code -> custom.firstOrNull { it.shortcode == code } }
    Column(
        modifier
            .width(emojiPopoverWidth())
            .popoverFrame(colors.panelSolid, colors.border)
            .padding(8.dp),
    ) {
        if (target != null) {
            EmojiSaveForm(target, saving) { editing = null }
        } else {
            PickerBody(custom, recent, unicode, isDm, onPick, onEscape, onEdit = { editing = it.shortcode })
        }
    }
}

@OptIn(ExperimentalFoundationApi::class)
@Composable
private fun PickerBody(
    custom: List<CustomEmoji>,
    recent: List<String>,
    unicode: List<UnicodeEmoji>,
    isDm: Boolean,
    onPick: (Suggestion) -> Unit,
    onEscape: () -> Unit,
    onEdit: (CustomEmoji) -> Unit,
) {
    val colors = Ember.colors
    var query by rememberSaveable { mutableStateOf("") }
    val groups = remember(unicode) { emojiGroups(unicode) }
    val content = remember(query, recent, custom, groups) { pickerContent(query, recent, custom, groups) }
    val lines = remember(content) { pickerLines(content.sections) }
    val starts = remember(lines) { sectionStarts(lines) }
    val lastRows = remember(content) { content.sections.associate { it.key to (it.cells.size - 1) / PICKER_COLUMNS } }
    val list = rememberLazyListState()
    val active by remember(starts) { derivedStateOf { activeSection(starts, list.firstVisibleItemIndex) } }
    var jump by remember { mutableStateOf<String?>(null) }
    LaunchedEffect(jump, starts) {
        val key = jump ?: return@LaunchedEffect
        starts[key]?.let { list.scrollToItem(it) }
        jump = null
    }
    val customLabel = if (isDm) t("Your emoji") else t("This guild")
    val search = t("Search emoji…")

    DxTextField(
        value = query,
        onValueChange = { query = it },
        placeholder = search,
        fontSize = 12f,
        keyboardOptions = KeyboardOptions(imeAction = ImeAction.Done),
        keyboardActions = KeyboardActions(onDone = { content.first?.let(onPick) }),
        modifier = Modifier
            .padding(bottom = 8.dp)
            .semantics { contentDescription = search }
            .onPreviewKeyEvent { event ->
                if (event.type == KeyEventType.KeyDown && event.key == Key.Escape) {
                    onEscape()
                    true
                } else {
                    false
                }
            },
    )
    Row(Modifier.height(pickerBodyHeight()), horizontalArrangement = Arrangement.spacedBy(4.dp)) {
        Column(
            Modifier
                .fillMaxHeight()
                .drawBehind { drawRect(colors.border, topLeft = Offset(size.width - 1.dp.toPx(), 0f), size = size.copy(width = 1.dp.toPx())) }
                .padding(end = 4.dp)
                .verticalScroll(rememberScrollState()),
        ) {
            for (entry in content.rail) {
                RailButton(entry, active == entry.key, customLabel, custom.firstOrNull()) {
                    query = ""
                    jump = entry.key
                }
            }
        }
        LazyColumn(Modifier.weight(1f).fillMaxHeight(), state = list) {
            for (line in lines) {
                when (line) {
                    is PickerLine.Heading -> stickyHeader(key = "h-${line.section}") {
                        SectionHeading(
                            when (line.kind) {
                                SectionKind.Recent -> t("Recently used")
                                SectionKind.Custom -> customLabel
                                else -> line.group?.let { t(groupLabel(it)) }.orEmpty()
                            },
                        )
                    }
                    is PickerLine.Cells -> item(key = "r-${line.section}-${line.row}") {
                        val divided = line.row == lastRows[line.section] && (line.section == "recent" || line.section == "custom")
                        CellRow(line.cells, custom, divided, onPick, onEdit)
                    }
                }
            }
            if (content.nothing) {
                item(key = "nothing") {
                    Text(
                        t("No emoji match your search."),
                        color = colors.textDim,
                        fontSize = 11.sp,
                        modifier = Modifier.padding(horizontal = 4.dp, vertical = 8.dp),
                    )
                }
            }
        }
    }
}

@Composable
private fun SectionHeading(text: String) {
    val colors = Ember.colors
    Text(
        text.uppercase(),
        color = colors.textDim,
        fontSize = 9.sp,
        letterSpacing = 0.05.em,
        modifier = Modifier
            .fillMaxWidth()
            .background(colors.panelSolid)
            .padding(start = 4.dp, end = 4.dp, bottom = 4.dp)
            .semantics { heading() },
    )
}

/** `.dxf-emoji-rail-btn`: a group's glyph, faded until its section is at the top. */
@Composable
private fun RailButton(entry: RailEntry, active: Boolean, customLabel: String, firstCustom: CustomEmoji?, onClick: () -> Unit) {
    val colors = Ember.colors
    val label = when (entry.kind) {
        SectionKind.Recent -> t("Recently used")
        SectionKind.Custom -> customLabel
        else -> entry.group?.let { t(groupLabel(it)) }.orEmpty()
    }
    Box(
        Modifier
            .size(width = 32.dp, height = 44.dp)
            .clip(RoundedCornerShape(6.dp))
            .background(if (active) colors.text.copy(alpha = 0.08f) else Color.Transparent)
            .clickable(role = Role.Tab, onClickLabel = label, onClick = onClick)
            .semantics {
                contentDescription = label
                selected = active
            }
            .alpha(if (active) 1f else 0.55f),
        contentAlignment = Alignment.Center,
    ) {
        val tint = if (active) colors.accent else colors.textMuted
        when (entry.kind) {
            SectionKind.Recent -> Icon(DxIcons.Clock, contentDescription = null, tint = tint, modifier = Modifier.size(16.dp))
            SectionKind.Custom -> {
                val source = remember(firstCustom) { PictureSource.of(firstCustom?.media) }
                if (source != null) {
                    Picture(source, null, Modifier.size(20.dp), contentScale = ContentScale.Fit)
                } else {
                    Icon(DxIcons.Smile, contentDescription = null, tint = tint, modifier = Modifier.size(16.dp))
                }
            }
            else -> Text(entry.group?.let(::groupGlyph).orEmpty(), fontSize = 18.sp, lineHeight = 18.sp)
        }
    }
}

@OptIn(ExperimentalFoundationApi::class)
@Composable
private fun CellRow(
    cells: List<Suggestion>,
    custom: List<CustomEmoji>,
    divided: Boolean,
    onPick: (Suggestion) -> Unit,
    onEdit: (CustomEmoji) -> Unit,
) {
    val colors = Ember.colors
    Column(Modifier.fillMaxWidth()) {
        Row(Modifier.fillMaxWidth().padding(bottom = 4.dp), horizontalArrangement = Arrangement.spacedBy(4.dp)) {
            for (cell in cells) {
                val emoji = customOf(cell, custom)?.takeIf { it.guildId != null }
                val label = when (cell) {
                    is Suggestion.Custom -> ":${cell.code}:"
                    else -> ":${cell.name}:"
                }
                val keep = when {
                    emoji == null -> null
                    emoji.savedAs != null -> t("Remove from my emoji")
                    else -> t("Save to my emoji")
                }
                Box(
                    Modifier
                        .weight(1f)
                        .height(44.dp)
                        .clip(RoundedCornerShape(4.dp))
                        .combinedClickable(
                            role = Role.Button,
                            onLongClickLabel = keep,
                            onLongClick = emoji?.let { { onEdit(it) } },
                            onClick = { onPick(cell) },
                        )
                        .semantics { contentDescription = label },
                    contentAlignment = Alignment.Center,
                ) {
                    CellFace(cell)
                }
            }
            repeat(PICKER_COLUMNS - cells.size) { Box(Modifier.weight(1f)) }
        }
        // `pb-1.5 mb-1.5 border-b`: recent and this conversation's own end on a rule.
        if (divided) Box(Modifier.padding(top = 2.dp, bottom = 6.dp).fillMaxWidth().height(1.dp).background(colors.border))
    }
}

@Composable
private fun CellFace(cell: Suggestion) {
    when (cell) {
        is Suggestion.Custom -> {
            val source = remember(cell.media) { PictureSource.of(cell.media) }
            if (source == null) {
                Text("…", color = Ember.colors.textDim, fontSize = 8.sp)
            } else {
                Picture(source, null, Modifier.size(32.dp), contentScale = ContentScale.Fit)
            }
        }
        is Suggestion.Unicode -> Text(cell.glyph, fontSize = 28.sp, lineHeight = 28.sp)
        is Suggestion.Mention -> Unit
    }
}

/** `EmojiSaveForm`: what a long press on a custom emoji opens in place of the grid. */
@Composable
private fun EmojiSaveForm(target: CustomEmoji, saving: EmojiSaving, onDone: () -> Unit) {
    val colors = Ember.colors
    val i18n = LocalI18n.current
    var name by rememberSaveable(target.media) { mutableStateOf(target.shortcode) }
    var error by remember(target.media) { mutableStateOf<String?>(null) }
    val scope = rememberCoroutineScope()
    Column(Modifier.widthIn(max = 224.dp).padding(4.dp)) {
        Row(
            Modifier.padding(bottom = 8.dp),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(8.dp),
        ) {
            val source = remember(target.media) { PictureSource.of(target.media) }
            Picture(source, null, Modifier.size(20.dp), contentScale = ContentScale.Fit)
            Text(":${target.shortcode}:", color = colors.text, fontFamily = MonoFamily, fontSize = 12.sp, maxLines = 1, overflow = TextOverflow.Ellipsis)
            Text(target.guildName, color = colors.textDim, fontSize = 10.sp, maxLines = 1, overflow = TextOverflow.Ellipsis)
        }
        val saved = target.savedAs
        if (saved != null) {
            Text(t("Saved as :{0}: — yours to use in DMs.", saved), color = colors.textDim, fontSize = 10.sp, modifier = Modifier.padding(bottom = 6.dp))
            Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                FormAction(t("Remove from my emoji"), colors.danger, bordered = true) {
                    saving.onRemove(target)
                    onDone()
                }
                FormAction(t("Back"), colors.textDim, bordered = false, onClick = onDone)
            }
        } else {
            Text(t("Save it to use in DMs, under a name of your own:"), color = colors.textDim, fontSize = 10.sp, modifier = Modifier.padding(bottom = 6.dp))
            Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(2.dp)) {
                Text(":", color = colors.textDim, fontFamily = MonoFamily, fontSize = 12.sp)
                DxTextField(
                    value = name,
                    onValueChange = { name = it.take(MAX_SHORTCODE_LEN) },
                    fontFamily = MonoFamily,
                    fontSize = 12f,
                    modifier = Modifier.weight(1f),
                )
                Text(":", color = colors.textDim, fontFamily = MonoFamily, fontSize = 12.sp)
            }
            error?.let { Text(i18n.message(it), color = colors.danger, fontSize = 10.sp, modifier = Modifier.padding(top = 4.dp)) }
            Row(Modifier.padding(top = 6.dp), horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                FormAction(t("Save to my emoji"), colors.accent, bordered = true) {
                    scope.launch {
                        saving.onSave(target, name)
                            .onSuccess { onDone() }
                            .onFailure { error = it.message ?: it.toString() }
                    }
                }
                FormAction(t("Back"), colors.textDim, bordered = false, onClick = onDone)
            }
        }
    }
}

/** The form's small uppercase buttons, 48 dp tall to touch. */
@Composable
private fun FormAction(label: String, color: Color, bordered: Boolean, onClick: () -> Unit) {
    val colors = Ember.colors
    val shape = RoundedCornerShape(4.dp)
    Box(Modifier.heightIn(min = 48.dp), contentAlignment = Alignment.Center) {
        Box(
            Modifier
                .clip(shape)
                .then(if (bordered) Modifier.border(1.dp, colors.border, shape) else Modifier)
                .clickable(role = Role.Button, onClick = onClick)
                .padding(horizontal = 8.dp, vertical = 6.dp),
            contentAlignment = Alignment.Center,
        ) {
            Text(label.uppercase(), color = color, fontSize = 10.sp, letterSpacing = 0.05.em, fontWeight = FontWeight.Normal)
        }
    }
}
