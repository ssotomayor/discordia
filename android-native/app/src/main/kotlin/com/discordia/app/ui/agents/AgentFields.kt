package com.discordia.app.ui.agents

import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.interaction.collectIsFocusedAsState
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.BasicTextField
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.text.input.PasswordVisualTransformation
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.discordia.app.i18n.LocalI18n
import com.discordia.app.i18n.t
import com.discordia.app.media.PictureSource
import com.discordia.app.model.AgentForm
import com.discordia.app.model.AgentLight
import com.discordia.app.model.CropShape
import com.discordia.app.model.PresetChoice
import com.discordia.app.theme.Ember
import com.discordia.app.theme.MonoFamily
import com.discordia.app.ui.components.DxTextField
import com.discordia.app.ui.components.Picture
import com.discordia.app.ui.components.TouchTarget
import com.discordia.app.ui.components.dashedBorder
import com.discordia.app.ui.guild.Hint
import com.discordia.app.ui.guild.SectionLabel
import com.discordia.app.ui.guild.SmallAction
import com.discordia.app.ui.settings.SelectField

/** `dot`: a status light in the theme's colour for it. */
@Composable
internal fun Light(light: AgentLight) {
    val colors = Ember.colors
    val color = when (lightTone(light)) {
        LightTone.Dim -> colors.textDim
        LightTone.Warn -> colors.warn
        LightTone.Success -> colors.success
        LightTone.Danger -> colors.danger
    }
    Box(Modifier.size(8.dp).clip(CircleShape).background(color))
}

/** `AgentFields`: what both editors share. */
@Composable
internal fun AgentFields(vm: AgentsViewModel, form: AgentForm, presets: List<PresetChoice>, keyPlaceholder: String) {
    val colors = Ember.colors
    val i18n = LocalI18n.current
    val preset = presets.firstOrNull { it.preset == form.preset }
    Column(verticalArrangement = Arrangement.spacedBy(10.dp)) {
        Labelled(t("Name")) {
            DxTextField(form.name, { typed -> if (typed.length <= NAME_CHARS) vm.edit { it.copy(name = typed) } }, fontSize = 12f)
        }
        Labelled(t("Instructions")) {
            DxTextField(
                form.prompt,
                { typed -> vm.edit { it.copy(prompt = typed) } },
                placeholder = t("Who it is and how it should answer."),
                singleLine = false,
                minLines = 4,
                fontSize = 12f,
            )
        }
        Row(horizontalArrangement = Arrangement.spacedBy(12.dp)) {
            Labelled(t("Provider"), Modifier.weight(1f)) {
                SelectField(
                    description = t("Provider"),
                    current = preset?.label.orEmpty(),
                    options = presets.map { it to it.label },
                    onPick = vm::choosePreset,
                )
            }
            Labelled(t("Model"), Modifier.weight(1f)) {
                Row(horizontalArrangement = Arrangement.spacedBy(6.dp), verticalAlignment = Alignment.CenterVertically) {
                    DxTextField(form.model, { typed -> vm.edit { it.copy(model = typed) } }, Modifier.weight(1f), fontFamily = MonoFamily, fontSize = 12f)
                    SmallAction(t("List"), colors.accent, bordered = true, enabled = !vm.busy, onClick = vm::listModels)
                }
            }
        }
        if (vm.models.isNotEmpty()) ModelChoices(vm.models) { picked -> vm.edit { it.copy(model = picked) } }
        if (preset?.editableAddress == true) {
            Labelled(t("Address")) {
                DxTextField(
                    form.baseUrl,
                    { typed -> vm.edit { it.copy(baseUrl = typed) } },
                    placeholder = "http://127.0.0.1:11434/v1",
                    fontFamily = MonoFamily,
                    fontSize = 12f,
                )
            }
        }
        Labelled(t("API key")) { SecretField(vm.apiKey, vm::typeKey, keyPlaceholder, t("API key")) }
        Row(horizontalArrangement = Arrangement.spacedBy(12.dp)) {
            Labelled(t("Questions per person per hour"), Modifier.weight(1f)) {
                CountField(form.perMemberPerHour.toLong(), min = 1L) { n -> vm.edit { it.copy(perMemberPerHour = n.coerceAtMost(Int.MAX_VALUE.toLong()).toInt()) } }
            }
            Labelled(t("Tokens per day"), Modifier.weight(1f)) {
                CountField(form.dailyTokens, min = 1_000L) { n -> vm.edit { it.copy(dailyTokens = n) } }
            }
        }
        val disclosed = remember(form.preset, form.baseUrl) { vm.core.agentDisclosed(form.preset, form.baseUrl) }
        Text(t("Members are told that what it reads is sent to {0}.", disclosed), color = colors.warn, fontSize = 10.sp)
        vm.error?.let { Text(i18n.message(it), color = colors.danger, fontSize = 11.sp) }
    }
}

/** The model `datalist`: what List found, one tap to take it. */
@Composable
private fun ModelChoices(models: List<String>, onPick: (String) -> Unit) {
    val colors = Ember.colors
    val shape = RoundedCornerShape(4.dp)
    Column(Modifier.fillMaxWidth().clip(shape).border(1.dp, colors.border, shape).padding(vertical = 4.dp)) {
        for (model in models) {
            Text(
                model,
                color = colors.text,
                fontSize = 12.sp,
                fontFamily = MonoFamily,
                modifier = Modifier.fillMaxWidth().heightIn(min = TouchTarget).clickable(role = Role.Button) { onPick(model) }.padding(horizontal = 10.dp, vertical = 14.dp),
            )
        }
    }
}

/** `LookFields`: the picture, banner and bio every guild shows. */
@Composable
internal fun LookFields(vm: AgentsViewModel, form: AgentForm) {
    val colors = Ember.colors
    val i18n = LocalI18n.current
    Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
        SectionLabel(t("Picture, banner and bio"))
        Row(horizontalArrangement = Arrangement.spacedBy(8.dp), verticalAlignment = Alignment.CenterVertically) {
            Preview(form.avatar, t("Picture…"), Modifier.size(48.dp))
            Preview(form.banner, t("Banner…"), Modifier.weight(1f).height(48.dp))
        }
        Row(horizontalArrangement = Arrangement.spacedBy(8.dp), verticalAlignment = Alignment.CenterVertically) {
            SmallAction(t("Picture…"), colors.textMuted, bordered = true) { vm.pickPicture(CropShape.Square) }
            if (form.avatar != null) SmallAction(t("Clear picture"), colors.textDim, bordered = false) { vm.edit { it.copy(avatar = null) } }
        }
        Row(horizontalArrangement = Arrangement.spacedBy(8.dp), verticalAlignment = Alignment.CenterVertically) {
            SmallAction(t("Banner…"), colors.textMuted, bordered = true) { vm.pickPicture(CropShape.Banner) }
            if (form.banner != null) SmallAction(t("Clear banner"), colors.textDim, bordered = false) { vm.edit { it.copy(banner = null) } }
        }
        DxTextField(
            form.bio,
            { typed -> if (typed.codePointCount(0, typed.length) <= BIO_CHARS) vm.edit { it.copy(bio = typed) } },
            placeholder = t("Bio on its profile card…"),
            singleLine = false,
            minLines = 2,
            fontSize = 12f,
        )
        vm.pictureNote?.let { Hint(i18n.message(it), colors.warn) }
        Hint(t("Every guild shows these unless it gives the agent a look of its own in Integrations."))
    }
}

@Composable
private fun Preview(value: String?, description: String, modifier: Modifier) {
    val colors = Ember.colors
    val shape = RoundedCornerShape(6.dp)
    val source = remember(value) { PictureSource.of(value) }
    if (source == null) {
        Box(modifier.dashedBorder(colors.border, 6.dp))
    } else {
        Picture(source, description, modifier.clip(shape).border(1.dp, colors.border, shape), contentScale = ContentScale.Crop, still = true)
    }
}

/** `try_it`: one awaited reply, as if someone mentioned it. */
@Composable
internal fun TryIt(vm: AgentsViewModel) {
    val colors = Ember.colors
    Column(verticalArrangement = Arrangement.spacedBy(6.dp)) {
        Box(Modifier.fillMaxWidth().height(1.dp).background(colors.border))
        SectionLabel(t("Try it"))
        Row(horizontalArrangement = Arrangement.spacedBy(6.dp), verticalAlignment = Alignment.CenterVertically) {
            DxTextField(
                vm.question,
                vm::typeQuestion,
                Modifier.weight(1f),
                placeholder = t("Ask something, as if you mentioned it"),
                fontSize = 12f,
            )
            SmallAction(t("Send"), colors.accent, bordered = true, enabled = !vm.busy, onClick = vm::tryIt)
        }
        vm.reply?.let { reply ->
            val shape = RoundedCornerShape(4.dp)
            Text(reply, color = colors.text, fontSize = 12.sp, modifier = Modifier.fillMaxWidth().clip(shape).border(1.dp, colors.border, shape).padding(8.dp))
        }
    }
}

@Composable
internal fun Labelled(label: String, modifier: Modifier = Modifier, content: @Composable () -> Unit) {
    Column(modifier, verticalArrangement = Arrangement.spacedBy(4.dp)) {
        SectionLabel(label)
        content()
    }
}

/** A typed number that keeps its last good value while half-written, as `type=number` does. */
@Composable
internal fun CountField(value: Long, min: Long, onValue: (Long) -> Unit) {
    var text by rememberSaveable(value) { mutableStateOf(value.toString()) }
    DxTextField(
        text,
        { typed ->
            text = typed
            typedCount(typed, min)?.let(onValue)
        },
        fontSize = 12f,
        keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Number),
    )
}

/** `type=password`: what is typed is never shown, and never leaves the view model's memory. */
@Composable
private fun SecretField(value: String, onValueChange: (String) -> Unit, placeholder: String, label: String) {
    val colors = Ember.colors
    val interaction = remember { MutableInteractionSource() }
    val focused by interaction.collectIsFocusedAsState()
    val shape = RoundedCornerShape(8.dp)
    BasicTextField(
        value = value,
        onValueChange = onValueChange,
        modifier = Modifier
            .fillMaxWidth()
            .heightIn(min = TouchTarget)
            .border(1.dp, if (focused) colors.accent else colors.edge, shape)
            .semantics { contentDescription = label },
        textStyle = TextStyle(color = colors.text, fontFamily = MonoFamily, fontSize = 12.sp),
        cursorBrush = SolidColor(colors.accent),
        singleLine = true,
        visualTransformation = PasswordVisualTransformation(),
        keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Password),
        interactionSource = interaction,
        decorationBox = { field ->
            Box(Modifier.padding(12.dp)) {
                if (value.isEmpty()) Text(placeholder, color = colors.textDim, fontSize = 12.sp)
                field()
            }
        },
    )
}

/** `maxlength: 32` on the name, and `protocol::MAX_BIO_CHARS`. */
private const val NAME_CHARS = 32
private const val BIO_CHARS = 280
