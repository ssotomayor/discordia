package com.discordia.app.ui.guild

import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.safeDrawing
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.windowInsetsPadding
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.Icon
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import com.discordia.app.i18n.t
import com.discordia.app.media.PictureSource
import com.discordia.app.model.CustomEmoji
import com.discordia.app.model.GuildEmojiRow
import com.discordia.app.model.GuildSettings
import com.discordia.app.theme.Ember
import com.discordia.app.ui.chat.EmojiPicker
import com.discordia.app.ui.chat.EmojiSaving
import com.discordia.app.ui.chat.recentKey
import com.discordia.app.ui.components.Backdrop
import com.discordia.app.ui.components.DxIcons
import com.discordia.app.ui.components.Picture
import com.discordia.app.ui.components.TouchTarget
import com.discordia.app.ui.settings.OutlineButton

/**
 * `SoundEmojiPicker` and the rank's `TopicEmojiPicker`: the guild's emoji and the built-in ones,
 * centred over the sheet. [onPick] gets a glyph or `:code:`, or null for "No emoji" when [clearable].
 */
@Composable
internal fun EmojiChoice(vm: GuildSettingsViewModel, settings: GuildSettings, clearable: Boolean, onPick: (String?) -> Unit) {
    val core = vm.core
    val recent by core.recentEmoji.collectAsStateWithLifecycle()
    val unicode = remember(core) { core.unicodeEmoji() }
    val custom = remember(settings.emojis, settings.name) {
        settings.emojis.map { CustomEmoji(it.shortcode, it.media, settings.guildId, settings.name) }
    }
    val saving = remember(core, settings.guildId) {
        EmojiSaving({ emoji, code -> core.saveEmoji(code, emoji.media, settings.guildId) }, { core.removeSavedEmoji(it.media) })
    }
    Box(Modifier.fillMaxSize()) {
        Backdrop(dim = true, onDismiss = vm::closePicker)
        Column(
            Modifier.fillMaxSize().windowInsetsPadding(WindowInsets.safeDrawing).padding(16.dp),
            horizontalAlignment = Alignment.CenterHorizontally,
            verticalArrangement = Arrangement.spacedBy(8.dp, Alignment.CenterVertically),
        ) {
            if (clearable) OutlineButton(t("No emoji"), onClick = { onPick(null) }, color = Ember.colors.textMuted)
            EmojiPicker(
                custom = custom,
                recent = recent,
                unicode = unicode,
                isDm = false,
                saving = saving,
                onPick = { pick -> recentKey(pick)?.let(onPick) },
                onEscape = vm::closePicker,
            )
        }
    }
}

/** A sound's or rank's emoji: a guild `:code:` as its picture, anything else as the glyph. */
@Composable
internal fun EmojiGlyph(text: String, emojis: List<GuildEmojiRow>, size: Dp = 18.dp) {
    val custom = text.takeIf { it.length > 2 && it.startsWith(":") && it.endsWith(":") }
        ?.let { code -> emojis.firstOrNull { ":${it.shortcode}:" == code } }
    if (custom != null) {
        Picture(PictureSource.of(custom.media), text, Modifier.size(size), contentScale = ContentScale.Fit, still = true)
    } else {
        Text(text, fontSize = (size.value * 0.85f).sp, lineHeight = size.value.sp)
    }
}

/** `SoundEmojiButton`: the emoji chosen, or the smile that offers one. */
@Composable
internal fun EmojiButton(emoji: String?, emojis: List<GuildEmojiRow>, label: String, onClick: () -> Unit) {
    val colors = Ember.colors
    val shape = RoundedCornerShape(8.dp)
    Box(
        Modifier
            .size(TouchTarget)
            .clickable(role = Role.Button, onClickLabel = label, onClick = onClick),
        contentAlignment = Alignment.Center,
    ) {
        Box(Modifier.heightIn(min = 30.dp).size(30.dp).border(1.dp, colors.border, shape), contentAlignment = Alignment.Center) {
            if (emoji != null) {
                EmojiGlyph(emoji, emojis)
            } else {
                Icon(DxIcons.Smile, contentDescription = label, tint = colors.textDim, modifier = Modifier.size(16.dp))
            }
        }
    }
}
