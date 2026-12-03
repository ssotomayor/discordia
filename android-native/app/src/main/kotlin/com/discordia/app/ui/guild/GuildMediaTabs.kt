package com.discordia.app.ui.guild

import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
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
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.text.style.TextAlign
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
import com.discordia.app.theme.Ember
import com.discordia.app.theme.MonoFamily
import com.discordia.app.ui.components.DxIcons
import com.discordia.app.ui.components.DxTextField
import com.discordia.app.ui.components.IconAction
import com.discordia.app.ui.components.Picture
import com.discordia.app.ui.components.TouchTarget
import com.discordia.app.ui.components.dashedBorder
import java.util.Locale
import kotlinx.coroutines.launch

/** `EmojiSettings`: a picture sent as picked, named, then listed with who added it. */
@Composable
internal fun EmojiTab(vm: GuildSettingsViewModel, settings: GuildSettings) {
    val colors = Ember.colors
    val limits = settings.limits
    var shortcode by rememberSaveable { mutableStateOf("") }
    val full = settings.emojis.size >= limits.maxEmojis
    Column(verticalArrangement = Arrangement.spacedBy(6.dp)) {
        CountedHeading(t("Custom emoji"), settings.emojis.size, limits.maxEmojis)
        Hint(t("Members of this guild type :name: to use them. PNG, JPEG, GIF or WebP, up to 256 KB."))
        if (full) {
            Hint(t("This guild has reached the emoji limit. Remove one to add another."), colors.warn)
        } else {
            Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                PickTile(vm.emojiPick, t("Choose an image"), vm::pickEmoji)
                DxTextField(
                    value = shortcode,
                    onValueChange = { if (it.length <= limits.shortcodeChars) shortcode = it },
                    placeholder = t("name"),
                    fontSize = 13f,
                    modifier = Modifier.weight(1f),
                )
                SmallAction(t("Add"), colors.accent, bordered = true, enabled = vm.emojiPick != null && shortcode.isNotBlank()) {
                    vm.addEmoji(shortcode) { shortcode = "" }
                }
            }
        }
        vm.emojiError?.let { Hint(LocalI18n.current.message(it), colors.danger) }
        if (settings.emojis.isEmpty()) Hint(t("No custom emoji yet."))
        for (emoji in settings.emojis) key(emoji.id) { EmojiRow(vm, settings, emoji) }
    }
}

@Composable
private fun PickTile(path: String?, label: String, onPick: () -> Unit) {
    val colors = Ember.colors
    Box(
        Modifier
            .size(TouchTarget)
            .dashedBorder(colors.border, 6.dp)
            .clickable(role = Role.Button, onClickLabel = label, onClick = onPick),
        contentAlignment = Alignment.Center,
    ) {
        if (path != null) {
            Picture(PictureSource.Local(path), label, Modifier.size(32.dp), contentScale = ContentScale.Fit)
        } else {
            Text("+", color = colors.textMuted, fontSize = 16.sp)
        }
    }
}

@Composable
private fun EmojiRow(vm: GuildSettingsViewModel, settings: GuildSettings, emoji: GuildEmojiRow) {
    val colors = Ember.colors
    val scope = rememberCoroutineScope()
    var renaming by rememberSaveable(emoji.id) { mutableStateOf<String?>(null) }
    Row(Modifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(8.dp)) {
        val source = remember(emoji.media) { PictureSource.of(emoji.media) }
        Picture(source, ":${emoji.shortcode}:", Modifier.size(24.dp), contentScale = ContentScale.Fit)
        val draft = renaming
        if (draft != null) {
            DxTextField(
                value = draft,
                onValueChange = { if (it.length <= settings.limits.shortcodeChars) renaming = it },
                fontSize = 12f,
                modifier = Modifier.weight(1f),
            )
            SmallAction(t("Save"), colors.accent, bordered = true) {
                scope.launch { vm.core.renameEmoji(settings.guildId, emoji.id, draft).onSuccess { renaming = null } }
            }
        } else {
            Column(Modifier.weight(1f)) {
                Text(":${emoji.shortcode}:", color = colors.text, fontFamily = MonoFamily, fontSize = 12.sp, maxLines = 1, overflow = TextOverflow.Ellipsis)
                emoji.provenance?.let { Text(it, color = colors.textDim, fontSize = 10.sp, maxLines = 1, overflow = TextOverflow.Ellipsis) }
            }
            SmallAction(t("Rename"), colors.textDim, bordered = false) { renaming = emoji.shortcode }
        }
        SmallAction(t("Remove"), colors.textDim, bordered = false) { vm.core.deleteEmoji(settings.guildId, emoji.id) }
    }
}

/**
 * `SoundSettings`: files staged one pick at a time (the picker returns one), each checked, named and
 * previewed before one Add sends the batch; stored sounds rename, take an emoji, or go.
 */
@Composable
internal fun SoundsTab(vm: GuildSettingsViewModel, settings: GuildSettings) {
    val colors = Ember.colors
    val i18n = LocalI18n.current
    val limits = settings.limits
    val room = (limits.maxSounds - settings.sounds.size).coerceAtLeast(0)
    val staged = vm.staged
    Column(verticalArrangement = Arrangement.spacedBy(6.dp)) {
        CountedHeading(t("Soundboard"), settings.sounds.size, limits.maxSounds)
        Hint(
            t(
                "Anyone in a voice channel here can play these to everyone in it. MP3, OGG or WAV, up to {0} KB and {1} seconds each. Stored on this server.",
                (limits.soundBytes / 1024).toString(),
                limits.soundSecsText,
            ),
        )
        if (room == 0) {
            Hint(t("This guild has reached the sound limit. Remove one to add another."), colors.warn)
        } else {
            Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                SmallAction(
                    if (vm.checking > 0) t("Checking {0}…", vm.checking.toString()) else t("Choose files"),
                    colors.textMuted,
                    bordered = true,
                    onClick = vm::stageSound,
                )
                Text(
                    if (staged.isEmpty()) t("Pick several at once; each gets a name and a preview before it is added.") else t("{0} ready to add", staged.size.toString()),
                    color = colors.textDim,
                    fontSize = 10.sp,
                    modifier = Modifier.weight(1f),
                )
            }
        }
        if (staged.isNotEmpty()) {
            val names = staged.map { vm.stagedEditOf(it).name }
            Column(Modifier.fillMaxWidth().border(1.dp, colors.border, RoundedCornerShape(4.dp)).padding(horizontal = 8.dp, vertical = 4.dp)) {
                for (sound in staged) key(sound.key) { StagedRow(vm, settings, sound) }
                Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                    val label = when {
                        vm.adding -> t("Adding…")
                        staged.size == 1 -> t("Add 1 sound")
                        else -> i18n.plural("Add {0} sound", "Add {0} sounds", staged.size)
                    }
                    SmallAction(label, colors.accent, bordered = true, enabled = canAddStaged(names, room, limits.soundNameChars, vm.adding), onClick = vm::addStaged)
                    SmallAction(t("Clear"), colors.textDim, bordered = false, enabled = !vm.adding, onClick = vm::clearStaged)
                }
            }
        }
        vm.soundError?.let { Hint(i18n.message(it), colors.danger) }
        if (settings.sounds.isEmpty()) Hint(t("No sounds yet."))
        for (sound in settings.sounds) key(sound.id) { SoundRowItem(vm, settings, sound) }
    }
}

@Composable
private fun StagedRow(vm: GuildSettingsViewModel, settings: GuildSettings, sound: StagedSound) {
    val colors = Ember.colors
    val edit = vm.stagedEditOf(sound)
    val valid = soundName(edit.name, settings.limits.soundNameChars) != null
    Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(4.dp)) {
        IconAction(DxIcons.Play, t("Preview — only you hear it"), { vm.core.previewStagedSound(sound.key) }, tint = colors.accent, iconSize = 14.dp)
        EmojiButton(edit.emoji, settings.emojis, t("Choose an emoji for this sound")) { vm.openPicker(SheetPicker.StagedEmoji(sound.key)) }
        DxTextField(
            value = edit.name,
            onValueChange = { if (it.length <= settings.limits.soundNameChars) vm.editStaged(sound.key, edit.copy(name = it)) },
            placeholder = t("name"),
            fontSize = 12f,
            modifier = Modifier.weight(1f).then(if (valid) Modifier else Modifier.border(1.dp, colors.danger, RoundedCornerShape(8.dp))),
        )
        Text(
            t("{0} s", String.format(Locale.ROOT, "%.1f", sound.secs)),
            color = colors.textDim,
            fontSize = 10.sp,
            textAlign = TextAlign.End,
            modifier = Modifier.width(40.dp),
        )
        IconAction(DxIcons.Close, t("Don't add this one"), { vm.core.discardSound(sound.key) }, tint = colors.textDim, iconSize = 12.dp)
    }
}

/** A stored sound: previewed only once its audio is here. */
@Composable
private fun SoundRowItem(vm: GuildSettingsViewModel, settings: GuildSettings, sound: SoundRow) {
    val colors = Ember.colors
    val scope = rememberCoroutineScope()
    var renaming by rememberSaveable(sound.id) { mutableStateOf<String?>(null) }
    Row(Modifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(4.dp)) {
        if (sound.ready) {
            IconAction(DxIcons.Play, t("Preview — only you hear it"), { vm.core.previewSound(settings.guildId, sound.id) }, tint = colors.accent, iconSize = 14.dp)
        } else {
            Box(Modifier.size(TouchTarget), contentAlignment = Alignment.Center) {
                Icon(DxIcons.Play, contentDescription = t("Loading…"), tint = colors.accent.copy(alpha = 0.4f), modifier = Modifier.size(14.dp))
            }
        }
        EmojiButton(sound.emoji, settings.emojis, t("Choose an emoji for this sound")) { vm.openPicker(SheetPicker.SoundEmoji(sound.id)) }
        val draft = renaming
        if (draft != null) {
            DxTextField(
                value = draft,
                onValueChange = { if (it.length <= settings.limits.soundNameChars) renaming = it },
                fontSize = 12f,
                modifier = Modifier.weight(1f),
            )
            SmallAction(t("Save"), colors.accent, bordered = true) {
                scope.launch { vm.core.renameSound(settings.guildId, sound.id, draft).onSuccess { renaming = null } }
            }
        } else {
            Column(Modifier.weight(1f)) {
                Text(sound.name, color = colors.text, fontSize = 12.sp, maxLines = 1, overflow = TextOverflow.Ellipsis)
                sound.provenance?.let { Text(it, color = colors.textDim, fontSize = 10.sp, maxLines = 1, overflow = TextOverflow.Ellipsis) }
            }
            SmallAction(t("Rename"), colors.textDim, bordered = false) { renaming = sound.name }
        }
        SmallAction(t("Remove"), colors.textDim, bordered = false) { vm.core.deleteSound(settings.guildId, sound.id) }
    }
}

@Composable
private fun CountedHeading(title: String, count: Int, max: Int) {
    Row(verticalAlignment = Alignment.CenterVertically) {
        SectionLabel(title, Modifier.weight(1f))
        Text("$count/$max", color = Ember.colors.textDim, fontSize = 10.sp)
    }
}
