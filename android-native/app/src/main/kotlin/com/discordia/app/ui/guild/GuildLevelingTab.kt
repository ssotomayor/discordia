package com.discordia.app.ui.guild

import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.key
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.discordia.app.i18n.t
import com.discordia.app.model.GuildSettings
import com.discordia.app.model.GuildSettingsDraft
import com.discordia.app.model.LevelingDraft
import com.discordia.app.model.TierDraft
import com.discordia.app.theme.Ember
import com.discordia.app.theme.parseHexColor
import com.discordia.app.ui.components.DxTextField
import com.discordia.app.ui.components.TouchTarget
import com.discordia.app.ui.settings.CheckRow

/** `LevelingEditor`: the draft is the sheet's, so the one Save sees every edit here. */
@Composable
internal fun LevelingTab(vm: GuildSettingsViewModel, settings: GuildSettings, draft: GuildSettingsDraft) {
    val leveling = draft.leveling
    val limits = settings.limits
    val update: ((LevelingDraft) -> LevelingDraft) -> Unit = { change -> vm.edit { it.copy(leveling = change(it.leveling)) } }
    Section {
        SectionLabel(t("Levels"))
        CheckRow(t("Members earn experience here"), leveling.enabled, { on -> update { it.copy(enabled = on) } })
    }
    if (!leveling.enabled) return
    Column(verticalArrangement = Arrangement.spacedBy(4.dp)) {
        SectionLabel(t("Earned by"))
        AmountRow(t("Sending a message"), leveling.perMessage, t("xp")) { typed -> update { it.copy(perMessage = typedAmount(typed, limits.maxXpPerAction)) } }
        AmountRow(t("Adding a reaction"), leveling.perReaction, t("xp")) { typed -> update { it.copy(perReaction = typedAmount(typed, limits.maxXpPerAction)) } }
        AmountRow(t("Each minute in voice"), leveling.perVoiceMinute, t("xp")) { typed -> update { it.copy(perVoiceMinute = typedAmount(typed, limits.maxXpPerAction)) } }
        AmountRow(t("Cooldown between awards"), leveling.cooldownSecs, t("seconds")) { typed -> update { it.copy(cooldownSecs = typedAmount(typed, limits.maxCooldownSecs)) } }
        Hint(t("Zero pays out every time. Voice ignores this — a minute is already the gap."))
    }
    Column(verticalArrangement = Arrangement.spacedBy(2.dp)) {
        SectionLabel(t("Earned in"))
        if (settings.earningChannels.isEmpty()) Hint(t("No channels yet."))
        for (channel in settings.earningChannels) {
            CheckRow(channel.label, channel.channelId in leveling.channels, { on ->
                update { it.copy(channels = if (on) it.channels + channel.channelId else it.channels - channel.channelId) }
            })
        }
        val which = if (leveling.channels.isEmpty()) t("Nothing ticked means every channel earns.") else t("Only the ticked channels earn.")
        Hint(if (settings.hiddenChannels) which + " " + t("Hidden channels never earn.") else which)
    }
    TierEditor(vm, settings, leveling, update)
}

@Composable
private fun AmountRow(label: String, value: Int, unit: String, onType: (String) -> Unit) {
    val colors = Ember.colors
    Row(Modifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(8.dp)) {
        Text(label, color = colors.textMuted, fontSize = 12.sp, modifier = Modifier.weight(1f))
        NumberField(value.toString(), onType, Modifier.width(72.dp))
        Text(unit, color = colors.textMuted, fontSize = 12.sp, modifier = Modifier.width(56.dp))
    }
}

@Composable
private fun NumberField(value: String, onType: (String) -> Unit, modifier: Modifier) {
    DxTextField(value = value, onValueChange = onType, fontSize = 13f, keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Number), modifier = modifier)
}

/** Rows stay in the order they were added; the server sorts them, so typing never moves a row. */
@Composable
private fun TierEditor(vm: GuildSettingsViewModel, settings: GuildSettings, leveling: LevelingDraft, update: ((LevelingDraft) -> LevelingDraft) -> Unit) {
    val colors = Ember.colors
    val limits = settings.limits
    val tiers = leveling.tiers
    val emojiLabel = t("Emoji shown beside this rank's members")
    val colorLabel = t("Color")
    Column(verticalArrangement = Arrangement.spacedBy(4.dp)) {
        Row(verticalAlignment = Alignment.CenterVertically) {
            SectionLabel(t("Rank names"), Modifier.weight(1f))
            Text("${tiers.size}/${limits.maxTiers}", color = colors.textDim, fontSize = 10.sp)
        }
        if (tiers.isEmpty()) Hint(t("No names yet — members show as Lv1, Lv2 and so on."))
        tiers.forEachIndexed { index, tier ->
            key(index) {
                Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                    NumberField(tier.xp.toString(), { typed -> update { it.withTier(index) { row -> row.copy(xp = typedThreshold(typed)) } } }, Modifier.width(72.dp))
                    Text(t("xp"), color = colors.textDim, fontSize = 10.sp)
                    DxTextField(
                        value = tier.name,
                        onValueChange = { typed -> if (typed.length <= limits.tierNameChars) update { it.withTier(index) { row -> row.copy(name = typed) } } },
                        placeholder = t("Rank name"),
                        fontSize = 13f,
                        modifier = Modifier.weight(1f),
                    )
                    EmojiButton(tier.emoji, settings.emojis, emojiLabel) { vm.openPicker(SheetPicker.TierEmoji(index)) }
                    ColorSwatch(tier.color, colorLabel) { vm.openPicker(SheetPicker.TierColor(index)) }
                }
                Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.End) {
                    SmallAction(t("Remove"), colors.textDim, bordered = false) {
                        update { it.copy(tiers = it.tiers.filterIndexed { i, _ -> i != index }) }
                    }
                }
            }
        }
        if (tiers.size < limits.maxTiers) {
            SmallAction(t("+ Rank"), colors.accent, bordered = true) { update { it.copy(tiers = it.tiers + nextTier(it.tiers)) } }
        }
        Hint(t("A member wears the highest rank they have reached. Rows are sorted by threshold when you save, and one without a name is dropped."))
    }
}

private fun LevelingDraft.withTier(index: Int, change: (TierDraft) -> TierDraft): LevelingDraft =
    copy(tiers = tiers.mapIndexed { i, tier -> if (i == index) change(tier) else tier })

/** `input type=color`: the chosen colour, or the theme's when there is none; it opens the palette. */
@Composable
internal fun ColorSwatch(hex: String?, label: String, onClick: () -> Unit) {
    val colors = Ember.colors
    val shape = RoundedCornerShape(6.dp)
    Box(Modifier.size(TouchTarget).clickable(role = Role.Button, onClickLabel = label, onClick = onClick), contentAlignment = Alignment.Center) {
        Box(Modifier.size(28.dp).clip(shape).background(hex?.let(::parseHexColor) ?: colors.accent).border(1.dp, colors.border, shape))
    }
}
