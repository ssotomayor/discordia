package com.discordia.app.ui.guild

import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.interaction.collectIsFocusedAsState
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.IntrinsicSize
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.BasicTextField
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.material3.Icon
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.key
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.discordia.app.i18n.t
import com.discordia.app.model.DEFAULT_LEVEL_UP_MESSAGE
import com.discordia.app.model.GuildSettings
import com.discordia.app.model.GuildSettingsDraft
import com.discordia.app.model.LevelUpPost
import com.discordia.app.model.LevelingDraft
import com.discordia.app.model.TabInfo
import com.discordia.app.model.TierDraft
import com.discordia.app.nav.BackPriority
import com.discordia.app.theme.Ember
import com.discordia.app.theme.LocalUiSizes
import com.discordia.app.theme.MonoFamily
import com.discordia.app.theme.colorMix
import com.discordia.app.theme.parseHexColor
import com.discordia.app.ui.components.BottomSheet
import com.discordia.app.ui.components.ButtonTone
import com.discordia.app.ui.components.DxIcons
import com.discordia.app.ui.components.DxSwitch
import com.discordia.app.ui.components.DxTextField
import com.discordia.app.ui.components.FieldShape
import com.discordia.app.ui.components.GroupedList
import com.discordia.app.ui.components.PrimaryButton
import com.discordia.app.ui.components.RadioList
import com.discordia.app.ui.components.RadioOption
import com.discordia.app.ui.components.SectionLabel
import com.discordia.app.ui.components.SwitchRow
import com.discordia.app.ui.components.ToneButton
import com.discordia.app.ui.components.TouchTarget

/** `LevelingEditor`: the draft is the sheet's, so the one Save sees every edit here. */
@OptIn(ExperimentalLayoutApi::class)
@Composable
internal fun LevelingPage(vm: GuildSettingsViewModel, settings: GuildSettings, draft: GuildSettingsDraft, info: TabInfo, onBack: () -> Unit) {
    val colors = Ember.colors
    val leveling = draft.leveling
    val limits = settings.limits
    val update: ((LevelingDraft) -> LevelingDraft) -> Unit = { change -> vm.edit { it.copy(leveling = change(it.leveling)) } }
    var choosing by rememberSaveable { mutableStateOf(false) }
    var editing by rememberSaveable { mutableStateOf<Int?>(null) }
    var announcing by rememberSaveable { mutableStateOf(false) }
    val chosen = settings.earningChannels.filter { it.channelId in leveling.channels }
    val which = if (leveling.channels.isEmpty()) t("With none chosen, every channel earns.") else t("Only the chosen channels earn.")
    SectionPage(
        info.title,
        onBack,
        trailing = { DxSwitch(leveling.enabled, { on -> update { it.copy(enabled = on) } }, label = t("Members earn experience here")) },
        bottom = { DraftSaveBar(vm) },
        overlays = {
            if (choosing && leveling.enabled) {
                BottomSheet(onDismiss = { choosing = false }, title = t("Earned in"), backPriority = BackPriority.SETTINGS) {
                    Column(Modifier.padding(start = 16.dp, end = 16.dp, bottom = 12.dp), verticalArrangement = Arrangement.spacedBy(10.dp)) {
                        GroupedList {
                            for (channel in settings.earningChannels) {
                                key(channel.channelId) {
                                    SwitchRow(
                                        title = channel.label,
                                        checked = channel.channelId in leveling.channels,
                                        onCheckedChange = { on ->
                                            update { it.copy(channels = if (on) it.channels + channel.channelId else it.channels - channel.channelId) }
                                        },
                                        minHeight = 52.dp,
                                    )
                                }
                            }
                        }
                        PageNote(which)
                        PrimaryButton(t("Done"), onClick = { choosing = false })
                    }
                }
            }
            if (announcing && leveling.enabled) {
                BottomSheet(onDismiss = { announcing = false }, title = t("Level-up announcement"), backPriority = BackPriority.SETTINGS) {
                    Column(Modifier.padding(start = 16.dp, end = 16.dp, bottom = 12.dp), verticalArrangement = Arrangement.spacedBy(10.dp)) {
                        RadioList(levelUpChoices(settings), leveling.levelUpPost, { post -> update { it.copy(levelUpPost = post) } })
                        PrimaryButton(t("Done"), onClick = { announcing = false })
                    }
                }
            }
            val index = editing
            val tier = index?.let(leveling.tiers::getOrNull)
            if (index != null && tier != null && leveling.enabled) {
                RankSheet(
                    vm = vm,
                    settings = settings,
                    index = index,
                    tier = tier,
                    onChange = { change -> update { it.withTier(index, change) } },
                    onRemove = {
                        editing = null
                        update { it.copy(tiers = it.tiers.filterIndexed { i, _ -> i != index }) }
                    },
                    onDone = { editing = null },
                )
            }
        },
    ) {
        PageNote(info.blurb)
        if (!leveling.enabled) {
            PageNote(t("Leveling is off. Turn it on to choose what earns experience and to name the ranks."))
        } else {
            Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
                SectionLabel(t("Earned by"))
                Row(Modifier.height(IntrinsicSize.Min), horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                    AmountCell(t("Sending a message"), leveling.perMessage, t("xp"), Modifier.weight(1f)) { typed -> update { it.copy(perMessage = typedAmount(typed, limits.maxXpPerAction)) } }
                    AmountCell(t("Adding a reaction"), leveling.perReaction, t("xp"), Modifier.weight(1f)) { typed -> update { it.copy(perReaction = typedAmount(typed, limits.maxXpPerAction)) } }
                }
                Row(Modifier.height(IntrinsicSize.Min), horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                    AmountCell(t("Each minute in voice"), leveling.perVoiceMinute, t("xp"), Modifier.weight(1f)) { typed -> update { it.copy(perVoiceMinute = typedAmount(typed, limits.maxXpPerAction)) } }
                    AmountCell(t("Cooldown between awards"), leveling.cooldownSecs, t("seconds"), Modifier.weight(1f)) { typed -> update { it.copy(cooldownSecs = typedAmount(typed, limits.maxCooldownSecs)) } }
                }
                PageNote(t("Zero pays out every time. Voice ignores this — a minute is already the gap."))
            }
            Column(verticalArrangement = Arrangement.spacedBy(4.dp)) {
                Row(verticalAlignment = Alignment.CenterVertically) {
                    val count = if (chosen.isEmpty()) "" else " · " + t("{0} of {1}", chosen.size.toString(), settings.earningChannels.size.toString())
                    SectionLabel(t("Earned in") + count, Modifier.weight(1f))
                    if (settings.earningChannels.isNotEmpty()) LabelAction(t("Choose")) { choosing = true }
                }
                if (settings.earningChannels.isEmpty()) PageNote(t("No channels yet."))
                if (chosen.isNotEmpty()) {
                    val chip = RoundedCornerShape(10.dp)
                    FlowRow(Modifier.padding(bottom = 4.dp), horizontalArrangement = Arrangement.spacedBy(6.dp), verticalArrangement = Arrangement.spacedBy(6.dp)) {
                        for (channel in chosen) {
                            Text(
                                channel.label,
                                color = colors.accentStrong,
                                fontSize = 12.5.sp,
                                fontWeight = FontWeight.Medium,
                                maxLines = 1,
                                overflow = TextOverflow.Ellipsis,
                                modifier = Modifier
                                    .clip(chip)
                                    .background(colors.accentSoft)
                                    .border(1.dp, colorMix(colors.accent, 0.45f, Color.Transparent, 0f), chip)
                                    .padding(horizontal = 10.dp, vertical = 6.dp),
                            )
                        }
                    }
                }
                PageNote(if (settings.hiddenChannels) which + " " + t("Hidden channels never earn.") else which)
            }
            RankList(settings, leveling, onAdd = {
                editing = leveling.tiers.size
                update { it.copy(tiers = it.tiers + nextTier(it.tiers)) }
            }, onEdit = { editing = it })
            LevelUpSection(settings, leveling, onChoose = { announcing = true }, update = update)
        }
    }
}

@Composable
private fun levelUpChoices(settings: GuildSettings): List<RadioOption<LevelUpPost>> =
    listOf(
        RadioOption<LevelUpPost>(LevelUpPost.Off, t("Don't announce")),
        RadioOption<LevelUpPost>(LevelUpPost.Earned, t("Where it was earned"), t("A minute in voice posts in the first text channel.")),
    ) + settings.levelUpChannels.map { RadioOption<LevelUpPost>(LevelUpPost.Channel(it.channelId), it.label) }

/** `LevelUpEditor`: where a new level is announced, and in what words. */
@Composable
private fun LevelUpSection(
    settings: GuildSettings,
    leveling: LevelingDraft,
    onChoose: () -> Unit,
    update: ((LevelingDraft) -> LevelingDraft) -> Unit,
) {
    val post = leveling.levelUpPost
    val where = levelUpChoices(settings).firstOrNull { it.value == post }?.title ?: t("Don't announce")
    Column(verticalArrangement = Arrangement.spacedBy(6.dp)) {
        Row(verticalAlignment = Alignment.CenterVertically) {
            SectionLabel(t("Level-up announcement") + " · " + where, Modifier.weight(1f).padding(vertical = 14.dp))
            LabelAction(t("Choose"), onChoose)
        }
        if (post != LevelUpPost.Off) {
            DxTextField(
                value = leveling.levelUpMessage,
                onValueChange = { typed -> if (typed.length <= settings.limits.levelUpMessageChars) update { it.copy(levelUpMessage = typed) } },
                placeholder = DEFAULT_LEVEL_UP_MESSAGE,
                modifier = Modifier.fillMaxWidth(),
            )
            PageNote(t("{0} mentions the person, {1} is their new level, {2} their rank and {3} its emoji.", "{user}", "{level}", "{rank}", "{rankEmoji}"))
            if (leveling.tiers.isNotEmpty()) PageNote(t("With ranks, a post goes out only when someone reaches a new rank, and the level is that rank's number."))
        }
    }
}

/** One of the four amounts: its name over the number. The whole cell is the field, so a tap anywhere in it types. */
@Composable
private fun AmountCell(label: String, value: Int, unit: String, modifier: Modifier, onType: (String) -> Unit) {
    val colors = Ember.colors
    val interaction = remember { MutableInteractionSource() }
    val focused by interaction.collectIsFocusedAsState()
    BasicTextField(
        value = value.toString(),
        onValueChange = onType,
        modifier = modifier
            .fillMaxHeight()
            .heightIn(min = 72.dp)
            .clip(FieldShape)
            .background(colors.panel)
            .border(1.dp, if (focused) colors.accent else colors.border, FieldShape)
            .semantics { contentDescription = label },
        textStyle = TextStyle(color = colors.text, fontFamily = MonoFamily, fontSize = 20.sp, fontWeight = FontWeight.SemiBold),
        cursorBrush = SolidColor(colors.accent),
        singleLine = true,
        keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Number),
        interactionSource = interaction,
        decorationBox = { field ->
            Column(Modifier.padding(horizontal = 12.dp, vertical = 10.dp), verticalArrangement = Arrangement.SpaceBetween) {
                Text(label, color = colors.textMuted, fontSize = 12.sp, lineHeight = 16.sp)
                Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(4.dp)) {
                    Box(Modifier.weight(1f)) { field() }
                    Text(unit, color = colors.textDim, fontFamily = MonoFamily, fontSize = 11.sp)
                }
            }
        },
    )
}

/** Rows stay in the order they were added; the server sorts them, so typing never moves a row. */
@Composable
private fun RankList(settings: GuildSettings, leveling: LevelingDraft, onAdd: () -> Unit, onEdit: (Int) -> Unit) {
    val colors = Ember.colors
    val tiers = leveling.tiers
    val edit = t("Edit rank")
    val glyph = 20.dp * LocalUiSizes.current.emojiScale
    Column(verticalArrangement = Arrangement.spacedBy(4.dp)) {
        Row(verticalAlignment = Alignment.CenterVertically) {
            SectionLabel(t("Rank names") + " · " + tiers.size + "/" + settings.limits.maxTiers, Modifier.weight(1f).padding(vertical = 14.dp))
            if (tiers.size < settings.limits.maxTiers) LabelAction(t("+ Rank"), onAdd)
        }
        if (tiers.isEmpty()) {
            PageNote(t("No names yet — members show as Lv1, Lv2 and so on."))
        } else {
            GroupedList(dividerInset = 12.dp) {
                tiers.forEachIndexed { index, tier ->
                    key(index) {
                        Row(
                            Modifier
                                .fillMaxWidth()
                                .heightIn(min = 52.dp)
                                .clickable(role = Role.Button, onClickLabel = edit) { onEdit(index) }
                                .padding(start = 12.dp, end = 4.dp, top = 4.dp, bottom = 4.dp),
                            verticalAlignment = Alignment.CenterVertically,
                            horizontalArrangement = Arrangement.spacedBy(10.dp),
                        ) {
                            Text(
                                tier.xp.toString(),
                                color = colors.textDim,
                                fontFamily = MonoFamily,
                                fontSize = 12.sp,
                                fontWeight = FontWeight.Medium,
                                textAlign = TextAlign.End,
                                modifier = Modifier.widthIn(min = 44.dp),
                            )
                            EmojiGlyph(tier.emoji, settings.emojis, size = glyph)
                            Text(
                                tier.name.ifBlank { t("Rank name") },
                                color = if (tier.name.isBlank()) colors.textDim else tier.color?.let(::parseHexColor) ?: colors.accent,
                                fontSize = 14.sp,
                                fontWeight = FontWeight.Medium,
                                maxLines = 1,
                                overflow = TextOverflow.Ellipsis,
                                modifier = Modifier.weight(1f),
                            )
                            Box(Modifier.size(40.dp), contentAlignment = Alignment.Center) {
                                Icon(DxIcons.MoreVertical, contentDescription = null, tint = colors.textDim, modifier = Modifier.size(20.dp))
                            }
                        }
                    }
                }
            }
        }
        PageNote(
            t("A member wears the highest rank they have reached. Rows are sorted by threshold when you save, and one without a name is dropped."),
            Modifier.padding(top = 4.dp),
        )
    }
}

/** One rank's fields: the threshold, the name, its emoji and colour, and Remove. */
@Composable
private fun RankSheet(
    vm: GuildSettingsViewModel,
    settings: GuildSettings,
    index: Int,
    tier: TierDraft,
    onChange: ((TierDraft) -> TierDraft) -> Unit,
    onRemove: () -> Unit,
    onDone: () -> Unit,
) {
    val threshold = t("Experience needed")
    BottomSheet(onDismiss = onDone, title = t("Edit rank"), backPriority = BackPriority.SETTINGS) {
        Column(Modifier.padding(start = 16.dp, end = 16.dp, bottom = 12.dp), verticalArrangement = Arrangement.spacedBy(12.dp)) {
            Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(4.dp)) {
                EmojiButton(tier.emoji, settings.emojis, t("Emoji shown beside this rank's members")) { vm.openPicker(SheetPicker.TierEmoji(index)) }
                DxTextField(
                    value = tier.name,
                    onValueChange = { typed -> if (typed.length <= settings.limits.tierNameChars) onChange { it.copy(name = typed) } },
                    placeholder = t("Rank name"),
                    modifier = Modifier.weight(1f),
                )
                ColorSwatch(tier.color, t("Color")) { vm.openPicker(SheetPicker.TierColor(index)) }
            }
            Column(verticalArrangement = Arrangement.spacedBy(6.dp)) {
                SectionLabel(threshold)
                Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                    DxTextField(
                        value = tier.xp.toString(),
                        onValueChange = { typed -> onChange { it.copy(xp = typedThreshold(typed)) } },
                        fontFamily = MonoFamily,
                        keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Number),
                        modifier = Modifier.weight(1f).semantics { contentDescription = threshold },
                    )
                    Text(t("xp"), color = Ember.colors.textDim, fontFamily = MonoFamily, fontSize = 12.sp)
                }
            }
            Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                ToneButton(t("Remove"), onRemove, Modifier.weight(1f), tone = ButtonTone.Danger, icon = DxIcons.Trash, minHeight = 54.dp)
                PrimaryButton(t("Done"), onDone, Modifier.weight(1f))
            }
        }
    }
}

private fun LevelingDraft.withTier(index: Int, change: (TierDraft) -> TierDraft): LevelingDraft =
    copy(tiers = tiers.mapIndexed { i, tier -> if (i == index) change(tier) else tier })

/** `input type=color`: the chosen colour, or the theme's when there is none; it opens the palette. */
@Composable
internal fun ColorSwatch(hex: String?, label: String, onClick: () -> Unit) {
    val colors = Ember.colors
    val shape = RoundedCornerShape(8.dp)
    Box(Modifier.size(TouchTarget).clickable(role = Role.Button, onClickLabel = label, onClick = onClick).semantics { contentDescription = label }, contentAlignment = Alignment.Center) {
        Box(Modifier.size(28.dp).clip(shape).background(hex?.let(::parseHexColor) ?: colors.accent).border(1.dp, colors.borderStrong, shape))
    }
}
