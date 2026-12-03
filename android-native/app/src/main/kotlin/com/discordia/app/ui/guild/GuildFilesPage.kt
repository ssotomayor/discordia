package com.discordia.app.ui.guild

import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.interaction.collectIsFocusedAsState
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.BasicTextField
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.semantics.LiveRegionMode
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.liveRegion
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.discordia.app.i18n.LocalI18n
import com.discordia.app.i18n.t
import com.discordia.app.model.GuildSettings
import com.discordia.app.model.GuildSettingsDraft
import com.discordia.app.model.TabInfo
import com.discordia.app.theme.Ember
import com.discordia.app.theme.MonoFamily
import com.discordia.app.ui.components.DxIcons
import com.discordia.app.ui.components.GroupedList
import com.discordia.app.ui.components.GroupedRow
import com.discordia.app.ui.components.SectionLabel
import com.discordia.app.ui.components.TouchTarget

/**
 * Files & retention: the largest uploads in megabytes (stored in kilobytes), how long files are
 * kept, and how long messages are. The limits go by their own call and retention with the draft;
 * the one save bar sends both.
 */
@Composable
internal fun FilesPage(vm: GuildSettingsViewModel, settings: GuildSettings, draft: GuildSettingsDraft, info: TabInfo, onBack: () -> Unit) {
    val colors = Ember.colors
    val limits = vm.fileLimits
    val form = vm.limitsForm
    val editable = vm.canEditLimits
    val megabytes = t("MB")
    val days = t("days")
    SectionPage(info.title, onBack, subtitle = info.blurb, bottom = { DraftSaveBar(vm) }) {
        if (limits != null && form != null) {
            Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
                SectionLabel(t("Largest upload"))
                GroupedList(dividerInset = 47.dp) {
                    ValueRow(DxIcons.Image, t("Chat files & photos"), form.filesMb, megabytes, decimal = true, editable = editable) { vm.editLimits(form.copy(filesMb = it)) }
                    ValueRow(DxIcons.User, t("Avatars & banners"), form.avatarsMb, megabytes, decimal = true, editable = editable) { vm.editLimits(form.copy(avatarsMb = it)) }
                    ValueRow(DxIcons.Smile, t("Emojis & stickers"), form.stickersMb, megabytes, decimal = true, editable = editable) { vm.editLimits(form.copy(stickersMb = it)) }
                }
                if (editable) {
                    Text(
                        t("This server allows at most {0} MB for files, {1} MB for avatars, {2} MB for stickers and {3} days.", *ceilingArguments(limits)),
                        color = if (vm.limitsInvalid) colors.danger else colors.textDim,
                        fontSize = 12.sp,
                        lineHeight = 17.sp,
                        modifier = if (vm.limitsInvalid) Modifier.semantics { liveRegion = LiveRegionMode.Assertive } else Modifier,
                    )
                }
                vm.limitsFailure?.let {
                    PageNote(LocalI18n.current.message(it), Modifier.semantics { liveRegion = LiveRegionMode.Assertive }, color = colors.danger)
                }
            }
        }
        Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
            SectionLabel(t("Keep for"))
            GroupedList(dividerInset = 47.dp) {
                if (limits != null && form != null) {
                    ValueRow(DxIcons.Paperclip, t("Files"), form.days, days, editable = editable) { vm.editLimits(form.copy(days = it.take(5))) }
                }
                ValueRow(
                    DxIcons.Chat,
                    t("Messages"),
                    draft.retention,
                    days,
                    placeholder = settings.limits.retentionCap?.toString() ?: t("forever"),
                ) { typed -> vm.edit { it.copy(retention = typed.take(4)) } }
            }
            PageNote(settings.retentionHint)
        }
    }
}

/** A setting that is one number: its name, then the value and unit in a box; not [editable], it is only read. */
@Composable
private fun ValueRow(
    icon: ImageVector,
    title: String,
    value: String,
    unit: String,
    decimal: Boolean = false,
    placeholder: String? = null,
    editable: Boolean = true,
    onChange: (String) -> Unit,
) {
    val colors = Ember.colors
    val shape = RoundedCornerShape(10.dp)
    val interaction = remember { MutableInteractionSource() }
    val focused by interaction.collectIsFocusedAsState()
    val style = TextStyle(color = if (editable) colors.text else colors.textMuted, fontFamily = MonoFamily, fontSize = 14.sp, fontWeight = FontWeight.Medium, textAlign = TextAlign.End)
    val box = Modifier
        .widthIn(min = 96.dp)
        .heightIn(min = TouchTarget)
        .clip(shape)
        .then(if (editable) Modifier.background(colors.panel2).border(1.dp, if (focused) colors.accent else colors.borderStrong, shape) else Modifier)
        .padding(horizontal = 10.dp)
    val unitText = @Composable { Text(unit, color = colors.textDim, fontFamily = MonoFamily, fontSize = 11.sp) }
    GroupedRow(title = title, icon = icon, minHeight = 60.dp) {
        if (!editable) {
            Row(box, verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(4.dp, Alignment.End)) {
                Text(value, style = style)
                unitText()
            }
        } else {
            // The box is the field itself, so all 48 dp of it take the tap.
            BasicTextField(
                value = value,
                onValueChange = { typed -> onChange(typed.filter { it in '0'..'9' || (decimal && (it == '.' || it == ',')) }) },
                modifier = box.semantics { contentDescription = title },
                textStyle = style,
                cursorBrush = SolidColor(colors.accent),
                singleLine = true,
                keyboardOptions = KeyboardOptions(keyboardType = if (decimal) KeyboardType.Decimal else KeyboardType.Number),
                interactionSource = interaction,
                decorationBox = { field ->
                    Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(4.dp, Alignment.End)) {
                        Box(Modifier.width(64.dp), contentAlignment = Alignment.CenterEnd) {
                            if (value.isEmpty() && placeholder != null) Text(placeholder, style = style, color = colors.textDim, maxLines = 1)
                            field()
                        }
                        unitText()
                    }
                },
            )
        }
    }
}
