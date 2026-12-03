package com.discordia.app.ui.guild

import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxScope
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.RowScope
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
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
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.semantics.LiveRegionMode
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.liveRegion
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.em
import androidx.compose.ui.unit.sp
import com.discordia.app.i18n.LocalI18n
import com.discordia.app.i18n.t
import com.discordia.app.media.PictureSource
import com.discordia.app.model.GuildSettings
import com.discordia.app.model.GuildSettingsDraft
import com.discordia.app.model.GuildTab
import com.discordia.app.model.MemberSort
import com.discordia.app.model.TabInfo
import com.discordia.app.model.TierDraft
import com.discordia.app.nav.BackEntry
import com.discordia.app.nav.BackPriority
import com.discordia.app.theme.Ember
import com.discordia.app.theme.MonoFamily
import com.discordia.app.ui.appearance.AccentPalette
import com.discordia.app.ui.components.DxIcons
import com.discordia.app.ui.components.FullPage
import com.discordia.app.ui.components.GroupShape
import com.discordia.app.ui.components.GroupedList
import com.discordia.app.ui.components.GroupedRow
import com.discordia.app.ui.components.PageHeader
import com.discordia.app.ui.components.Picture
import com.discordia.app.ui.components.RowChevron
import com.discordia.app.ui.components.SaveBar
import com.discordia.app.ui.components.TouchTarget
import com.discordia.app.ui.components.initialOf
import com.discordia.app.ui.profile.CropEditorFor

/**
 * Guild settings over the whole screen: an index of the sections I may use, each its own page.
 * One Save covers every drafted page; closing with edits discards them, as it always did.
 */
@Composable
fun GuildSettingsSheet(vm: GuildSettingsViewModel, guildId: String, onClose: () -> Unit) {
    LaunchedEffect(guildId) { vm.attach(guildId) }
    BackEntry(BackPriority.SETTINGS, onBack = onClose)
    val settings = vm.settings
    val draft = vm.draft
    var loaded by remember(guildId) { mutableStateOf(false) }
    LaunchedEffect(settings == null) {
        if (settings != null) loaded = true else if (loaded) onClose()
    }
    Box(Modifier.fillMaxSize()) {
        if (settings == null || draft == null) {
            FullPage { PageHeader(t("Guild settings"), onClose, backIcon = DxIcons.Close, backLabel = t("Close")) }
        } else {
            val pages = pagesOf(settings)
            val info = pages.firstOrNull { it.tab == shownPage(pages.map(TabInfo::tab), vm.tab) }
            if (info == null) {
                IndexPage(vm, settings, draft, pages, onClose)
            } else {
                val toIndex = { vm.showTab(null) }
                // Composed after the sheet's own, so among equals Back leaves the page before the sheet.
                BackEntry(BackPriority.SETTINGS, onBack = toIndex)
                when (info.tab) {
                    GuildTab.Overview -> OverviewPage(vm, settings, draft, info, toIndex)
                    GuildTab.Access -> AccessPage(vm, settings, draft, info, toIndex)
                    GuildTab.Files -> FilesPage(vm, settings, draft, info, toIndex)
                    GuildTab.Moderation -> SectionPage(info.title, toIndex, subtitle = info.blurb) { ModerationTab(vm, settings) }
                    GuildTab.Leveling -> LevelingPage(vm, settings, draft, info, toIndex)
                    GuildTab.Roles -> SectionPage(info.title, toIndex, subtitle = info.blurb) { RolesTab(vm, settings) }
                    GuildTab.Emoji -> SectionPage(info.title, toIndex, subtitle = info.blurb) { EmojiTab(vm, settings) }
                    GuildTab.Soundboard -> SectionPage(info.title, toIndex, subtitle = info.blurb) { SoundsTab(vm, settings) }
                }
            }
            SheetPickers(vm, settings, draft)
        }
        // Composed last and only while one is up, so it is the newest entry over any page or sheet under it.
        if (vm.picker != null) BackEntry(BackPriority.SETTINGS, onBack = vm::closePicker)
    }
}

/** The pages I may open: the core's, and Files & retention, which the core does not list. */
@Composable
private fun pagesOf(settings: GuildSettings): List<TabInfo> =
    withFilesPage(settings.tabs, TabInfo(GuildTab.Files, t("Files & retention"), t("Upload sizes, and how long things are kept.")), settings.can.manage)

internal fun iconOf(tab: GuildTab): ImageVector = when (tab) {
    GuildTab.Overview -> DxIcons.Gear
    GuildTab.Access -> DxIcons.Shield
    GuildTab.Files -> DxIcons.Folder
    GuildTab.Moderation -> DxIcons.UserX
    GuildTab.Leveling -> DxIcons.Award
    GuildTab.Roles -> DxIcons.Users
    GuildTab.Emoji -> DxIcons.Smile
    GuildTab.Soundboard -> DxIcons.Soundboard
}

/** The way in: the guild as it will look, then a row per section saying where it stands. */
@Composable
private fun IndexPage(vm: GuildSettingsViewModel, settings: GuildSettings, draft: GuildSettingsDraft, pages: List<TabInfo>, onClose: () -> Unit) {
    val colors = Ember.colors
    val unsaved = vm.unsaved
    val dotLabel = t("Unsaved changes here")
    FullPage {
        PageHeader(t("Guild settings"), onClose, subtitle = settings.name, backIcon = DxIcons.Close, backLabel = t("Close"))
        Column(
            Modifier.weight(1f).fillMaxWidth().verticalScroll(rememberScrollState()).padding(start = 16.dp, end = 16.dp, top = 8.dp, bottom = 16.dp),
            verticalArrangement = Arrangement.spacedBy(14.dp),
        ) {
            GuildPreview(draft)
            GroupedList(dividerInset = 49.dp) {
                for (info in pages) {
                    key(info.tab) {
                        GroupedRow(
                            title = info.title,
                            icon = iconOf(info.tab),
                            subtitle = summaryOf(info.tab, settings, draft, vm.limitsForm),
                            minHeight = 60.dp,
                            onClick = { vm.showTab(info.tab) },
                        ) {
                            if (info.tab in unsaved) {
                                Box(Modifier.size(8.dp).clip(CircleShape).background(colors.warn).semantics { contentDescription = dotLabel })
                            }
                            RowChevron()
                        }
                    }
                }
            }
        }
        DraftSaveBar(vm)
    }
}

/** A section's row on the index: what the draft holds now, in a line. */
@Composable
private fun summaryOf(tab: GuildTab, settings: GuildSettings, draft: GuildSettingsDraft, limits: FilesForm?): String {
    val i18n = LocalI18n.current
    return when (tab) {
        GuildTab.Overview -> t("Name, description, icon, banner")
        GuildTab.Access -> listOfNotNull(
            if (draft.`private`) t("Private") else t("Public"),
            settings.gates.firstOrNull { it.gate == draft.gate }?.label,
            if (draft.panicMode) t("Lockdown") else null,
        ).joinToString(" · ")
        GuildTab.Files -> listOfNotNull(
            limits?.let { t("Chat {0} MB", it.filesMb) },
            (draft.retention.ifBlank { null } ?: settings.limits.retentionCap?.toString())?.let { t("messages kept {0} days", it) } ?: t("messages kept forever"),
        ).joinToString(" · ")
        GuildTab.Moderation -> listOfNotNull(
            when {
                !settings.can.ban -> null
                settings.bans.isEmpty() -> t("No bans")
                else -> i18n.plural("{0} ban", "{0} bans", settings.bans.size)
            },
            t("Audit log"),
        ).joinToString(" · ")
        GuildTab.Leveling -> if (draft.leveling.enabled) t("On") + " · " + i18n.plural("{0} rank", "{0} ranks", draft.leveling.tiers.size) else t("Off")
        GuildTab.Roles -> i18n.plural("{0} role", "{0} roles", settings.roles.size) + " · " + sortName(settings.memberSort)
        GuildTab.Emoji -> t("{0} of {1}", settings.emojis.size.toString(), settings.limits.maxEmojis.toString())
        GuildTab.Soundboard -> t("{0} of {1} sounds", settings.sounds.size.toString(), settings.limits.maxSounds.toString())
    }
}

@Composable
internal fun sortName(sort: MemberSort): String = when (sort) {
    MemberSort.Name -> t("By name")
    MemberSort.Level -> t("By level")
    MemberSort.Role -> t("By role")
    MemberSort.Rank -> t("By rank")
}

/** The banner with the icon over its lower edge, as the channel list will show them. */
@Composable
internal fun GuildPreview(draft: GuildSettingsDraft, modifier: Modifier = Modifier) {
    val colors = Ember.colors
    val iconShape = RoundedCornerShape(14.dp)
    val banner = remember(draft.banner) { PictureSource.of(draft.banner) }
    val icon = remember(draft.icon) { PictureSource.of(draft.icon) }
    Box(modifier.fillMaxWidth().padding(bottom = 22.dp)) {
        Box(Modifier.fillMaxWidth().height(76.dp).clip(GroupShape).background(colors.bg2).border(1.dp, colors.border, GroupShape)) {
            Picture(banner, t("guild banner"), Modifier.fillMaxSize(), contentScale = ContentScale.Crop, still = true)
        }
        Box(
            Modifier
                .align(Alignment.BottomStart)
                .offset(x = 12.dp, y = 22.dp)
                .size(52.dp)
                .clip(iconShape)
                .background(colors.bg)
                .padding(2.dp)
                .clip(RoundedCornerShape(12.dp))
                .background(colors.panel2),
            contentAlignment = Alignment.Center,
        ) {
            if (icon == null) {
                Text(initialOf(draft.name), color = colors.text, fontFamily = MonoFamily, fontSize = 14.sp, fontWeight = FontWeight.SemiBold)
            } else {
                Picture(icon, t("guild icon"), Modifier.fillMaxSize(), contentScale = ContentScale.Crop, still = true)
            }
        }
    }
}

/**
 * One section's page: its bar, [below] pinned under it, a scrolling body with [floating] over
 * it, [bottom] pinned under that, and [overlays] (sheets) over the whole page.
 */
@Composable
internal fun SectionPage(
    title: String,
    onBack: () -> Unit,
    subtitle: String? = null,
    trailing: @Composable RowScope.() -> Unit = {},
    below: @Composable ColumnScope.() -> Unit = {},
    bottom: @Composable ColumnScope.() -> Unit = {},
    floating: @Composable BoxScope.() -> Unit = {},
    overlays: @Composable BoxScope.() -> Unit = {},
    content: @Composable ColumnScope.() -> Unit,
) {
    Box(Modifier.fillMaxSize()) {
        FullPage {
            PageHeader(title, onBack, subtitle = subtitle, trailing = trailing)
            below()
            Box(Modifier.weight(1f).fillMaxWidth()) {
                Column(
                    Modifier.fillMaxSize().verticalScroll(rememberScrollState()).padding(start = 16.dp, end = 16.dp, top = 10.dp, bottom = 24.dp),
                    verticalArrangement = Arrangement.spacedBy(18.dp),
                    content = content,
                )
                floating()
            }
            bottom()
        }
        overlays()
    }
}

/** Discard and Save for every drafted page at once, with what the last Save answered over it. */
@Composable
internal fun DraftSaveBar(vm: GuildSettingsViewModel) {
    val colors = Ember.colors
    val failure = vm.failure
    val note = when {
        failure != null -> LocalI18n.current.message(failure)
        vm.savedNote && !vm.dirty -> t("Saved.")
        else -> null
    }
    Column(Modifier.fillMaxWidth()) {
        if (note != null) {
            Text(
                note,
                color = if (failure != null) colors.danger else colors.textDim,
                fontSize = 12.sp,
                lineHeight = 17.sp,
                modifier = Modifier.padding(horizontal = 20.dp, vertical = 4.dp).semantics { liveRegion = LiveRegionMode.Polite },
            )
        }
        SaveBar(vm.dirty, onDiscard = vm::discard, onSave = vm::save, changes = vm.changeCount.takeIf { it > 0 }, saving = vm.saving)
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

/** A line of help under a group, at the size the pages use. */
@Composable
internal fun PageNote(text: String, modifier: Modifier = Modifier, color: Color = Ember.colors.textDim) {
    Text(text, color = color, fontSize = 12.sp, lineHeight = 17.sp, modifier = modifier)
}

/** A quiet accent action beside a section's label. */
@Composable
internal fun LabelAction(text: String, onClick: () -> Unit) {
    Box(
        Modifier
            .heightIn(min = TouchTarget)
            .clip(RoundedCornerShape(12.dp))
            .clickable(role = Role.Button, onClick = onClick)
            .padding(horizontal = 8.dp),
        contentAlignment = Alignment.Center,
    ) {
        Text(text, color = Ember.colors.accent, fontSize = 12.5.sp, fontWeight = FontWeight.SemiBold)
    }
}

// The older sheets' pieces, which the server, agents and apps sheets still draw.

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
