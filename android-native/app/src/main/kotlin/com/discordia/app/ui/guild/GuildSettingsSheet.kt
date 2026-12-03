package com.discordia.app.ui.guild

import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.safeDrawing
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.windowInsetsPadding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Icon
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.key
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.alpha
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.selected
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.em
import androidx.compose.ui.unit.sp
import com.discordia.app.i18n.LocalI18n
import com.discordia.app.i18n.t
import com.discordia.app.model.GuildSettings
import com.discordia.app.model.GuildSettingsDraft
import com.discordia.app.model.GuildTab
import com.discordia.app.model.TabInfo
import com.discordia.app.model.TierDraft
import com.discordia.app.nav.BackEntry
import com.discordia.app.nav.BackPriority
import com.discordia.app.theme.DisplayFamily
import com.discordia.app.theme.DisplayTracking
import com.discordia.app.theme.Ember
import com.discordia.app.ui.appearance.AccentPalette
import com.discordia.app.ui.components.Backdrop
import com.discordia.app.ui.components.PrimaryButton
import com.discordia.app.ui.components.DxIcons
import com.discordia.app.ui.components.IconAction
import com.discordia.app.ui.components.TouchTarget
import com.discordia.app.ui.profile.CropEditorFor
import com.discordia.app.ui.settings.OutlineButton

/**
 * `GuildSettingsDialog` as `.dxf-sheet` draws it on a phone: the whole screen, the tabs a strip
 * across the top, one Save for every tab's drafts. Closing with edits discards them, as Discard says.
 */
@Composable
fun GuildSettingsSheet(vm: GuildSettingsViewModel, guildId: String, onClose: () -> Unit) {
    LaunchedEffect(guildId) { vm.attach(guildId) }
    BackEntry(BackPriority.SETTINGS, onBack = onClose)
    // Registered after the sheet's own, so among equals it wins while a picker is up.
    BackEntry(BackPriority.SETTINGS, enabled = vm.picker != null, onBack = vm::closePicker)
    val settings = vm.settings
    val draft = vm.draft
    var loaded by remember(guildId) { mutableStateOf(false) }
    LaunchedEffect(settings == null) {
        if (settings != null) loaded = true else if (loaded) onClose()
    }
    val colors = Ember.colors
    Box(Modifier.fillMaxSize()) {
        Backdrop(dim = true, onDismiss = onClose)
        val shape = RoundedCornerShape(8.dp)
        Column(
            Modifier
                .fillMaxSize()
                .windowInsetsPadding(WindowInsets.safeDrawing)
                .padding(8.dp)
                .clip(shape)
                .background(colors.panelSolid)
                .border(1.dp, colors.border, shape)
                .clickable(interactionSource = remember { MutableInteractionSource() }, indication = null, onClick = {}),
        ) {
            Heading(settings?.name.orEmpty(), onClose)
            if (settings != null && draft != null) {
                val current = shownTab(settings.tabs.map { it.tab }, vm.tab)
                if (settings.tabs.isNotEmpty()) TabStrip(settings.tabs, current, vm.changes.unsaved, vm::showTab)
                Column(
                    Modifier.weight(1f).fillMaxWidth().verticalScroll(rememberScrollState()).padding(16.dp),
                    verticalArrangement = Arrangement.spacedBy(16.dp),
                ) {
                    settings.tabs.firstOrNull { it.tab == current }?.let { TabHeading(it) }
                    when (current) {
                        GuildTab.Overview -> OverviewTab(vm, settings, draft)
                        GuildTab.Access -> AccessTab(vm, settings, draft)
                        GuildTab.Moderation -> ModerationTab(vm, settings, draft)
                        GuildTab.Leveling -> LevelingTab(vm, settings, draft)
                        GuildTab.Roles -> RolesTab(vm, settings)
                        GuildTab.Emoji -> EmojiTab(vm, settings)
                        GuildTab.Soundboard -> SoundsTab(vm, settings)
                        null -> Unit
                    }
                }
                Footer(vm, onClose)
            } else {
                Box(Modifier.weight(1f))
            }
        }
        if (settings != null && draft != null) SheetPickers(vm, settings, draft)
    }
}

@Composable
private fun Heading(name: String, onClose: () -> Unit) {
    val colors = Ember.colors
    Column {
        Row(Modifier.fillMaxWidth().heightIn(min = 48.dp).padding(start = 16.dp, end = 4.dp), verticalAlignment = Alignment.CenterVertically) {
            Text(
                t("Guild settings — {0}", name),
                color = colors.accent,
                fontSize = 16.sp,
                fontWeight = FontWeight.Medium,
                maxLines = 1,
                overflow = TextOverflow.Ellipsis,
                modifier = Modifier.weight(1f).semantics { heading() },
            )
            IconAction(DxIcons.Close, t("Close"), onClose, tint = colors.textDim)
        }
        Box(Modifier.fillMaxWidth().height(1.dp).background(colors.border))
    }
}

private fun iconOf(tab: GuildTab): ImageVector = when (tab) {
    GuildTab.Overview -> DxIcons.Gear
    GuildTab.Access -> DxIcons.Shield
    GuildTab.Moderation -> DxIcons.UserX
    GuildTab.Leveling -> DxIcons.Award
    GuildTab.Roles -> DxIcons.Users
    GuildTab.Emoji -> DxIcons.Smile
    GuildTab.Soundboard -> DxIcons.Soundboard
}

/** `.dxf-sheet-nav` on a phone: a scrolling strip, the warn dot on a tab holding an unsaved edit. */
@Composable
private fun TabStrip(tabs: List<TabInfo>, current: GuildTab?, unsaved: List<GuildTab>, onSelect: (GuildTab) -> Unit) {
    val colors = Ember.colors
    val dotLabel = t("Unsaved changes here")
    Column(Modifier.fillMaxWidth().background(colors.panel2)) {
        Row(
            Modifier.fillMaxWidth().horizontalScroll(rememberScrollState()).padding(8.dp),
            horizontalArrangement = Arrangement.spacedBy(4.dp),
        ) {
            for (info in tabs) {
                val active = info.tab == current
                val dirty = info.tab in unsaved
                Row(
                    Modifier
                        .heightIn(min = 44.dp)
                        .clip(RoundedCornerShape(8.dp))
                        .background(if (active) colors.panelSolid else Color.Transparent)
                        .clickable(role = Role.Tab) { onSelect(info.tab) }
                        .semantics(mergeDescendants = true) {
                            selected = active
                            if (dirty) contentDescription = "${info.title}, $dotLabel"
                        }
                        .padding(horizontal = 10.dp),
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.spacedBy(8.dp),
                ) {
                    if (active) Box(Modifier.size(3.dp, 18.dp).clip(RoundedCornerShape(3.dp)).background(colors.accent))
                    val tint = if (active) colors.text else colors.textDim
                    Icon(iconOf(info.tab), contentDescription = null, tint = tint, modifier = Modifier.size(16.dp))
                    Text(info.title, color = tint, fontSize = 13.sp, fontWeight = if (active) FontWeight.Medium else FontWeight.Normal, maxLines = 1)
                    if (dirty) Box(Modifier.size(6.dp).clip(CircleShape).background(colors.warn))
                }
            }
        }
        Box(Modifier.fillMaxWidth().height(1.dp).background(colors.border))
    }
}

@Composable
private fun TabHeading(info: TabInfo) {
    val colors = Ember.colors
    Column {
        Text(
            info.title,
            color = colors.text,
            fontFamily = DisplayFamily,
            letterSpacing = DisplayTracking,
            fontSize = 17.sp,
            fontWeight = FontWeight.Bold,
            modifier = Modifier.semantics { heading() },
        )
        Text(info.blurb, color = colors.textDim, fontSize = 12.5.sp, modifier = Modifier.padding(top = 2.dp))
    }
}

/** The one Save: offered while anything moved and the guild still has a name. */
@Composable
private fun Footer(vm: GuildSettingsViewModel, onClose: () -> Unit) {
    val colors = Ember.colors
    val changes = vm.changes
    Column {
        Box(Modifier.fillMaxWidth().height(1.dp).background(colors.border))
        Column(Modifier.fillMaxWidth().padding(horizontal = 12.dp, vertical = 8.dp), verticalArrangement = Arrangement.spacedBy(6.dp)) {
            val failure = vm.failure
            val status = when {
                failure != null -> LocalI18n.current.message(failure)
                changes.dirty -> t("Unsaved changes.")
                vm.savedNote -> t("Saved.")
                else -> null
            }
            status?.let { Text(it, color = if (failure != null) colors.danger else colors.textDim, fontSize = 11.sp) }
            Row(horizontalArrangement = Arrangement.spacedBy(8.dp), verticalAlignment = Alignment.CenterVertically) {
                OutlineButton(if (changes.dirty) t("Discard") else t("Close"), onClose, color = colors.textMuted)
                PrimaryButton(t("Save changes"), enabled = changes.dirty && !changes.nameEmpty, onClick = vm::save, modifier = Modifier.weight(1f))
            }
        }
    }
}

/** The crop editor, an emoji picker or a palette over the whole sheet, never inside its scroll (trap 22). */
@Composable
private fun SheetPickers(vm: GuildSettingsViewModel, settings: GuildSettings, draft: GuildSettingsDraft) {
    when (val picker = vm.picker) {
        null -> Unit
        is SheetPicker.Crop -> key(picker.path) {
            CropEditorFor(
                vm.core,
                picker.path,
                picker.shape,
                crop = { rect -> vm.core.profilePicture(picker.path, picker.shape, rect) },
                onCancel = vm::closePicker,
                onApply = { value: String -> vm.cropped(picker.shape, value) },
            )
        }
        is SheetPicker.TierEmoji -> EmojiChoice(vm, settings, clearable = false) { picked ->
            picked?.let { emoji -> vm.edit { it.withTier(picker.index) { tier -> tier.copy(emoji = emoji) } } }
            vm.closePicker()
        }
        is SheetPicker.TierColor -> key(picker.index) {
            AccentPalette(
                initial = draft.leveling.tiers.getOrNull(picker.index)?.color,
                onCancel = vm::closePicker,
                onApply = { color ->
                    vm.edit { it.withTier(picker.index) { tier -> tier.copy(color = color) } }
                    vm.closePicker()
                },
                title = t("Color"),
            )
        }
        SheetPicker.RoleColor -> AccentPalette(
            initial = vm.roleColor,
            onCancel = vm::closePicker,
            onApply = vm::pickRoleColor,
            title = t("Color"),
        )
        is SheetPicker.StagedEmoji -> EmojiChoice(vm, settings, clearable = vm.staged.firstOrNull { it.key == picker.key }?.let { vm.stagedEditOf(it).emoji } != null) { picked ->
            vm.staged.firstOrNull { it.key == picker.key }?.let { sound -> vm.editStaged(sound.key, vm.stagedEditOf(sound).copy(emoji = picked)) }
            vm.closePicker()
        }
        is SheetPicker.SoundEmoji -> EmojiChoice(vm, settings, clearable = settings.sounds.firstOrNull { it.id == picker.soundId }?.emoji != null) { picked ->
            vm.core.setSoundEmoji(settings.guildId, picker.soundId, picked)
            vm.closePicker()
        }
    }
}

private fun GuildSettingsDraft.withTier(index: Int, change: (TierDraft) -> TierDraft): GuildSettingsDraft =
    copy(leveling = leveling.copy(tiers = leveling.tiers.mapIndexed { i, tier -> if (i == index) change(tier) else tier }))

// Pieces every tab draws, at `.dxf-sheet`'s sizes.

/** The 10 px uppercase heading over each block. */
@Composable
internal fun SectionLabel(text: String, modifier: Modifier = Modifier) {
    Text(text.uppercase(), color = Ember.colors.textMuted, fontSize = 10.sp, fontWeight = FontWeight.SemiBold, letterSpacing = 0.08.em, modifier = modifier)
}

/** A block under a top border, as `border-t pt-3` separates them. */
@Composable
internal fun Section(content: @Composable ColumnScope.() -> Unit) {
    val colors = Ember.colors
    Column(verticalArrangement = Arrangement.spacedBy(6.dp)) {
        Box(Modifier.fillMaxWidth().height(1.dp).background(colors.border))
        Column(Modifier.padding(top = 6.dp), verticalArrangement = Arrangement.spacedBy(6.dp), content = content)
    }
}

@Composable
internal fun Hint(text: String, color: Color = Ember.colors.textDim) {
    Text(text, color = color, fontSize = 11.sp, lineHeight = 16.sp)
}

/** The small uppercase buttons: bordered for an action, plain for a quiet one. */
@Composable
internal fun SmallAction(text: String, color: Color, bordered: Boolean, enabled: Boolean = true, onClick: () -> Unit) {
    val colors = Ember.colors
    val shape = RoundedCornerShape(4.dp)
    Box(
        Modifier
            .heightIn(min = TouchTarget)
            .alpha(if (enabled) 1f else 0.4f)
            .clickable(enabled = enabled, role = Role.Button, onClick = onClick),
        contentAlignment = Alignment.Center,
    ) {
        Text(
            text.uppercase(),
            color = color,
            fontSize = 10.sp,
            letterSpacing = 0.05.em,
            maxLines = 1,
            modifier = Modifier
                .then(if (bordered) Modifier.border(1.dp, colors.border, shape) else Modifier)
                .padding(horizontal = 10.dp, vertical = 6.dp),
        )
    }
}
