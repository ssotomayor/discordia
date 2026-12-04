package com.discordia.app.ui.guild

import com.discordia.app.nav.BackPriority
import com.discordia.app.ui.components.BottomSheet
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.selection.selectable
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.Icon
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.key
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.semantics.LiveRegionMode
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.liveRegion
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.discordia.app.i18n.LocalI18n
import com.discordia.app.i18n.t
import com.discordia.app.media.PictureSource
import com.discordia.app.model.GuildEmojiRow
import com.discordia.app.model.GuildSettings
import com.discordia.app.model.SoundRow
import com.discordia.app.model.StagedSound
import com.discordia.app.model.TabInfo
import com.discordia.app.theme.BodyFamily
import com.discordia.app.theme.Ember
import com.discordia.app.theme.MonoFamily
import com.discordia.app.ui.components.ButtonTone
import com.discordia.app.ui.components.DxIcons
import com.discordia.app.ui.components.DxTextField
import com.discordia.app.ui.components.FieldShape
import com.discordia.app.ui.components.GroupShape
import com.discordia.app.ui.components.GroupedList
import com.discordia.app.ui.components.IconAction
import com.discordia.app.ui.components.Picture
import com.discordia.app.ui.components.ToneButton
import com.discordia.app.ui.components.TouchTarget
import com.discordia.app.ui.components.dashedBorder
import java.util.Locale
import kotlinx.coroutines.launch

private const val EMOJI_COLUMNS = 4

/** `EmojiSettings`: a picture sent as picked and named, then a grid; a tile picked shows its actions. */
@Composable
internal fun EmojiPage(vm: GuildSettingsViewModel, settings: GuildSettings, info: TabInfo, onBack: () -> Unit) {
    val colors = Ember.colors
    val limits = settings.limits
    var shortcode by rememberSaveable { mutableStateOf("") }
    var selected by rememberSaveable { mutableStateOf<String?>(null) }
    val picked = settings.emojis.firstOrNull { it.id == selected }
    SectionPage(
        info.title,
        onBack,
        trailing = { CountText(settings.emojis.size, limits.maxEmojis) },
        below = { Meter(settings.emojis.size, limits.maxEmojis) },
        overlays = {
            if (picked != null) {
                key(picked.id) {
                    ItemActions(
                        title = ":${picked.shortcode}:",
                        titleFont = MonoFamily,
                        subtitle = picked.provenance,
                        name = picked.shortcode,
                        maxChars = limits.shortcodeChars,
                        onRename = { vm.core.renameEmoji(settings.guildId, picked.id, it) },
                        onRemove = {
                            selected = null
                            vm.core.deleteEmoji(settings.guildId, picked.id)
                        },
                        onClose = { selected = null },
                    ) {
                        Picture(remember(picked.media) { PictureSource.of(picked.media) }, null, Modifier.size(32.dp), contentScale = ContentScale.Fit)
                    }
                }
            }
        },
    ) {
        PageNote(info.blurb)
        if (settings.emojis.size >= limits.maxEmojis) {
            PageNote(t("This guild has reached the emoji limit. Remove one to add another."), color = colors.warn)
        } else if (vm.emojiPick == null) {
            AddTile(DxIcons.Photo, t("Add emoji"), t("PNG, JPEG, GIF or WebP · up to {0} KB", (limits.emojiBytes / 1024).toString()), vm::pickEmoji)
        } else {
            Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                PickTile(vm.emojiPick, t("Choose an image"), vm::pickEmoji)
                DxTextField(
                    value = shortcode,
                    onValueChange = { if (it.length <= limits.shortcodeChars) shortcode = it },
                    placeholder = t("name"),
                    modifier = Modifier.weight(1f),
                )
                ToneButton(t("Add"), { vm.addEmoji(shortcode) { shortcode = "" } }, tone = ButtonTone.Soft, enabled = shortcode.isNotBlank(), minHeight = 52.dp)
            }
        }
        vm.emojiError?.let { PageNote(LocalI18n.current.message(it), Modifier.semantics { liveRegion = LiveRegionMode.Polite }, color = colors.danger) }
        if (settings.emojis.isEmpty()) {
            PageNote(t("No custom emoji yet."))
        } else {
            Column(verticalArrangement = Arrangement.spacedBy(6.dp)) {
                for (row in settings.emojis.chunked(EMOJI_COLUMNS)) {
                    Row(horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                        for (emoji in row) {
                            key(emoji.id) {
                                EmojiTile(emoji, emoji.id == selected, Modifier.weight(1f)) { selected = if (selected == emoji.id) null else emoji.id }
                            }
                        }
                        repeat(EMOJI_COLUMNS - row.size) { Spacer(Modifier.weight(1f)) }
                    }
                }
            }
        }
    }
}

@Composable
private fun EmojiTile(emoji: GuildEmojiRow, selected: Boolean, modifier: Modifier, onClick: () -> Unit) {
    val colors = Ember.colors
    val source = remember(emoji.media) { PictureSource.of(emoji.media) }
    Column(
        modifier
            .clip(FieldShape)
            .background(colors.panel)
            .border(1.dp, if (selected) colors.accent else colors.border, FieldShape)
            .selectable(selected = selected, onClick = onClick)
            .padding(start = 4.dp, end = 4.dp, top = 10.dp, bottom = 8.dp),
        horizontalAlignment = Alignment.CenterHorizontally,
        verticalArrangement = Arrangement.spacedBy(6.dp),
    ) {
        Picture(source, null, Modifier.size(36.dp), contentScale = ContentScale.Fit)
        Text(emoji.shortcode, color = colors.textMuted, fontFamily = MonoFamily, fontSize = 9.5.sp, fontWeight = FontWeight.Medium, maxLines = 1, overflow = TextOverflow.Ellipsis)
    }
}

/** The picked picture waiting for its name; tapping it picks another. */
@Composable
private fun PickTile(path: String?, label: String, onPick: () -> Unit) {
    val colors = Ember.colors
    Box(
        Modifier
            .size(52.dp)
            .dashedBorder(colors.borderStrong, 14.dp)
            .clickable(role = Role.Button, onClickLabel = label, onClick = onPick),
        contentAlignment = Alignment.Center,
    ) {
        if (path != null) Picture(PictureSource.Local(path), label, Modifier.size(36.dp), contentScale = ContentScale.Fit)
    }
}

/** The dashed way in to adding something: what it adds, and what it takes. */
@Composable
private fun AddTile(icon: ImageVector, title: String, subtitle: String, onClick: () -> Unit) {
    val colors = Ember.colors
    Row(
        Modifier
            .fillMaxWidth()
            .heightIn(min = 60.dp)
            .clip(GroupShape)
            .dashedBorder(colors.borderStrong, 16.dp)
            .clickable(role = Role.Button, onClick = onClick)
            .padding(horizontal = 14.dp, vertical = 10.dp),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(12.dp),
    ) {
        Icon(icon, contentDescription = null, tint = colors.accent, modifier = Modifier.size(24.dp))
        Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(2.dp)) {
            Text(title, color = colors.text, fontSize = 14.sp, fontWeight = FontWeight.Medium)
            Text(subtitle, color = colors.textDim, fontSize = 11.5.sp, lineHeight = 16.sp)
        }
    }
}

/** How many of the allowed are used, read out as "81 of 100". */
@Composable
private fun CountText(count: Int, max: Int) {
    val spoken = t("{0} of {1}", count.toString(), max.toString())
    Text(
        "$count / $max",
        color = Ember.colors.textMuted,
        fontFamily = MonoFamily,
        fontSize = 12.sp,
        fontWeight = FontWeight.Medium,
        modifier = Modifier.padding(end = 10.dp).semantics { contentDescription = spoken },
    )
}

@Composable
private fun Meter(count: Int, max: Int) {
    val colors = Ember.colors
    val shape = RoundedCornerShape(2.dp)
    val used = if (max > 0) (count.toFloat() / max).coerceIn(0f, 1f) else 0f
    Box(Modifier.padding(start = 16.dp, end = 16.dp, bottom = 10.dp).fillMaxWidth().height(4.dp).clip(shape).background(colors.edge)) {
        Box(Modifier.fillMaxWidth(used).fillMaxHeight().clip(shape).background(if (count >= max) colors.warn else colors.accent))
    }
}

/** What was tapped, in a sheet: Rename (in place) and Remove. */
@Composable
private fun ItemActions(
    title: String,
    titleFont: FontFamily,
    subtitle: String?,
    name: String,
    maxChars: Int,
    onRename: suspend (String) -> Result<Unit>,
    onRemove: () -> Unit,
    onClose: () -> Unit,
    leading: @Composable () -> Unit,
) {
    val colors = Ember.colors
    val scope = rememberCoroutineScope()
    var renaming by rememberSaveable { mutableStateOf<String?>(null) }
    // A sheet, not a pinned bar: with the keyboard up in landscape a bar left the field no room.
    BottomSheet(onDismiss = onClose, backPriority = BackPriority.SETTINGS) {
        Column(
            Modifier.fillMaxWidth().padding(start = 16.dp, end = 10.dp, bottom = 10.dp),
            verticalArrangement = Arrangement.spacedBy(6.dp),
        ) {
            Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(10.dp)) {
                leading()
                Column(Modifier.weight(1f)) {
                    Text(title, color = colors.text, fontFamily = titleFont, fontSize = 13.5.sp, fontWeight = FontWeight.Medium, maxLines = 1, overflow = TextOverflow.Ellipsis)
                    subtitle?.let { Text(it, color = colors.textDim, fontSize = 11.sp, maxLines = 1, overflow = TextOverflow.Ellipsis) }
                }
                IconAction(DxIcons.Close, t("Close"), onClose, tint = colors.textDim)
            }
            val draft = renaming
            Row(Modifier.padding(end = 6.dp), verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                if (draft != null) {
                    DxTextField(value = draft, onValueChange = { if (it.length <= maxChars) renaming = it }, modifier = Modifier.weight(1f))
                    ToneButton(t("Save"), { scope.launch { onRename(draft).onSuccess { renaming = null } } }, tone = ButtonTone.Soft, minHeight = 52.dp)
                    ToneButton(t("Cancel"), { renaming = null }, minHeight = 52.dp)
                } else {
                    ToneButton(t("Rename"), { renaming = name }, Modifier.weight(1f))
                    ToneButton(t("Remove"), onRemove, Modifier.weight(1f), tone = ButtonTone.Danger)
                }
            }
        }
    }
}

/**
 * `SoundSettings`: files staged one pick at a time (the picker returns one), each checked, named and
 * previewed before one Add sends the batch; stored sounds play, take an emoji, and a tap shows Rename and Remove.
 */
@Composable
internal fun SoundsPage(vm: GuildSettingsViewModel, settings: GuildSettings, info: TabInfo, onBack: () -> Unit) {
    val colors = Ember.colors
    val i18n = LocalI18n.current
    val limits = settings.limits
    val room = (limits.maxSounds - settings.sounds.size).coerceAtLeast(0)
    val staged = vm.staged
    var selected by rememberSaveable { mutableStateOf<String?>(null) }
    val picked = settings.sounds.firstOrNull { it.id == selected }
    SectionPage(
        info.title,
        onBack,
        trailing = { CountText(settings.sounds.size, limits.maxSounds) },
        below = { Meter(settings.sounds.size, limits.maxSounds) },
        overlays = {
            if (picked != null) {
                key(picked.id) {
                    ItemActions(
                        title = picked.name,
                        titleFont = BodyFamily,
                        subtitle = picked.provenance,
                        name = picked.name,
                        maxChars = limits.soundNameChars,
                        onRename = { vm.core.renameSound(settings.guildId, picked.id, it) },
                        onRemove = {
                            selected = null
                            vm.core.deleteSound(settings.guildId, picked.id)
                        },
                        onClose = { selected = null },
                    ) {
                        picked.emoji?.let { EmojiGlyph(it, settings.emojis, size = 24.dp) }
                    }
                }
            }
        },
    ) {
        PageNote(
            t(
                "Anyone in a voice channel here can play these to everyone in it. MP3, OGG or WAV, up to {0} KB and {1} seconds each. Stored on this server.",
                (limits.soundBytes / 1024).toString(),
                limits.soundSecsText,
            ),
        )
        if (room == 0) {
            PageNote(t("This guild has reached the sound limit. Remove one to add another."), color = colors.warn)
        } else {
            AddTile(
                DxIcons.Upload,
                if (vm.checking > 0) t("Checking {0}…", vm.checking.toString()) else t("Choose files"),
                if (staged.isEmpty()) t("Pick several at once; each gets a name and a preview before it is added.") else t("{0} ready to add", staged.size.toString()),
                vm::stageSound,
            )
        }
        if (staged.isNotEmpty()) {
            val names = staged.map { vm.stagedEditOf(it).name }
            GroupedList(dividerInset = 0.dp) {
                for (sound in staged) key(sound.key) { StagedRow(vm, settings, sound) }
                Row(Modifier.padding(10.dp), verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                    val label = when {
                        vm.adding -> t("Adding…")
                        staged.size == 1 -> t("Add 1 sound")
                        else -> i18n.plural("Add {0} sound", "Add {0} sounds", staged.size)
                    }
                    ToneButton(label, vm::addStaged, Modifier.weight(1f), tone = ButtonTone.Soft, enabled = canAddStaged(names, room, limits.soundNameChars, vm.adding))
                    ToneButton(t("Clear"), vm::clearStaged, enabled = !vm.adding)
                }
            }
        }
        vm.soundError?.let { PageNote(i18n.message(it), Modifier.semantics { liveRegion = LiveRegionMode.Polite }, color = colors.danger) }
        if (settings.sounds.isEmpty()) {
            PageNote(t("No sounds yet."))
        } else {
            GroupedList(dividerInset = 0.dp) {
                for (sound in settings.sounds) {
                    key(sound.id) {
                        SoundItem(vm, settings, sound, sound.id == selected) { selected = if (selected == sound.id) null else sound.id }
                    }
                }
            }
        }
    }
}

@Composable
private fun StagedRow(vm: GuildSettingsViewModel, settings: GuildSettings, sound: StagedSound) {
    val colors = Ember.colors
    val edit = vm.stagedEditOf(sound)
    val valid = soundName(edit.name, settings.limits.soundNameChars) != null
    Row(Modifier.padding(horizontal = 2.dp, vertical = 4.dp), verticalAlignment = Alignment.CenterVertically) {
        IconAction(DxIcons.Play, t("Preview — only you hear it"), { vm.core.previewStagedSound(sound.key) }, tint = colors.accent, iconSize = 18.dp)
        EmojiButton(edit.emoji, settings.emojis, t("Choose an emoji for this sound")) { vm.openPicker(SheetPicker.StagedEmoji(sound.key)) }
        Box(Modifier.weight(1f).then(if (valid) Modifier else Modifier.border(1.5.dp, colors.danger, FieldShape).padding(1.5.dp))) {
            DxTextField(
                value = edit.name,
                onValueChange = { if (it.length <= settings.limits.soundNameChars) vm.editStaged(sound.key, edit.copy(name = it)) },
                placeholder = t("name"),
            )
        }
        Text(
            t("{0} s", String.format(Locale.ROOT, "%.1f", sound.secs)),
            color = colors.textDim,
            fontFamily = MonoFamily,
            fontSize = 11.sp,
            modifier = Modifier.padding(start = 8.dp),
        )
        IconAction(DxIcons.Close, t("Don't add this one"), { vm.core.discardSound(sound.key) }, tint = colors.textDim, iconSize = 16.dp)
    }
}

/** A stored sound: previewed only once its audio is here; tapping its name picks it for the action bar. */
@Composable
private fun SoundItem(vm: GuildSettingsViewModel, settings: GuildSettings, sound: SoundRow, selected: Boolean, onSelect: () -> Unit) {
    val colors = Ember.colors
    Row(
        Modifier
            .fillMaxWidth()
            .heightIn(min = 56.dp)
            .background(if (selected) colors.accentSoft else Color.Transparent)
            .selectable(selected = selected, onClick = onSelect)
            .padding(start = 2.dp, end = 12.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        if (sound.ready) {
            IconAction(DxIcons.Play, t("Preview — only you hear it"), { vm.core.previewSound(settings.guildId, sound.id) }, tint = colors.accent, iconSize = 18.dp)
        } else {
            Box(Modifier.size(TouchTarget), contentAlignment = Alignment.Center) {
                Icon(DxIcons.Play, contentDescription = t("Loading…"), tint = colors.accent.copy(alpha = 0.4f), modifier = Modifier.size(18.dp))
            }
        }
        EmojiButton(sound.emoji, settings.emojis, t("Choose an emoji for this sound")) { vm.openPicker(SheetPicker.SoundEmoji(sound.id)) }
        Column(Modifier.weight(1f).padding(start = 6.dp), verticalArrangement = Arrangement.spacedBy(2.dp)) {
            Text(sound.name, color = colors.text, fontSize = 14.sp, maxLines = 1, overflow = TextOverflow.Ellipsis)
            sound.provenance?.let { Text(it, color = colors.textDim, fontSize = 11.5.sp, maxLines = 1, overflow = TextOverflow.Ellipsis) }
        }
    }
}
