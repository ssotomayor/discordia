package com.discordia.app.ui.components

import androidx.compose.animation.AnimatedVisibility
import androidx.compose.animation.core.animateDpAsState
import androidx.compose.animation.fadeIn
import androidx.compose.animation.fadeOut
import androidx.compose.animation.slideInVertically
import androidx.compose.animation.slideOutVertically
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.interaction.collectIsFocusedAsState
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.RowScope
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.sizeIn
import androidx.compose.foundation.selection.selectable
import androidx.compose.foundation.selection.selectableGroup
import androidx.compose.foundation.selection.toggleable
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.BasicTextField
import androidx.compose.foundation.text.KeyboardActions
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.Icon
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.shadow
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.semantics.LiveRegionMode
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.liveRegion
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.em
import androidx.compose.ui.unit.sp
import com.discordia.app.i18n.LocalI18n
import com.discordia.app.i18n.t
import com.discordia.app.theme.BodyFamily
import com.discordia.app.theme.Ember
import com.discordia.app.theme.MonoFamily
import com.discordia.app.theme.colorMix

val FieldShape = RoundedCornerShape(14.dp)

/**
 * On/off. With [onCheckedChange] null it only draws, for a row that toggles as a whole
 * ([SwitchRow]); given one, it is the control, 48 dp to touch.
 */
@Composable
fun DxSwitch(
    checked: Boolean,
    onCheckedChange: ((Boolean) -> Unit)?,
    modifier: Modifier = Modifier,
    enabled: Boolean = true,
    danger: Boolean = false,
    label: String? = null,
) {
    val colors = Ember.colors
    val on = if (danger) colors.danger else colors.accent
    val track = RoundedCornerShape(13.dp)
    val knob by animateDpAsState(if (checked) 21.dp else 3.dp, label = "switch")
    val touch = if (onCheckedChange != null) {
        Modifier
            .sizeIn(minWidth = TouchTarget, minHeight = TouchTarget)
            .toggleable(value = checked, enabled = enabled, role = Role.Switch, onValueChange = onCheckedChange)
            .then(if (label != null) Modifier.semantics { contentDescription = label } else Modifier)
    } else {
        Modifier
    }
    Box(modifier.then(touch), contentAlignment = Alignment.Center) {
        Box(
            Modifier
                .size(width = 44.dp, height = 26.dp)
                .clip(track)
                .background(if (checked) on.copy(alpha = if (enabled) 1f else 0.5f) else colors.edge)
                .then(if (checked) Modifier else Modifier.border(1.dp, colors.borderStrong, track)),
        ) {
            Box(
                Modifier
                    .offset(x = knob, y = if (checked) 3.dp else 4.dp)
                    .size(if (checked) 20.dp else 18.dp)
                    .clip(CircleShape)
                    .background(if (checked) colors.onAccent else colors.textDim),
            )
        }
    }
}

/** The screen's one main action: 54 dp, the accent fill, `onAccent` text; [busy] swaps the label for a spinner. */
@Composable
fun PrimaryButton(
    text: String,
    onClick: () -> Unit,
    modifier: Modifier = Modifier,
    enabled: Boolean = true,
    busy: Boolean = false,
    icon: ImageVector? = null,
) {
    val colors = Ember.colors
    val live = enabled && !busy
    val surface = if (enabled) {
        Modifier.background(colors.accent, FieldShape)
    } else {
        Modifier.background(colors.panel2, FieldShape).border(1.dp, colors.border, FieldShape)
    }
    Row(
        modifier
            .fillMaxWidth()
            .heightIn(min = 54.dp)
            .clip(FieldShape)
            .then(surface)
            .clickable(enabled = live, role = Role.Button, onClick = onClick)
            .padding(horizontal = 16.dp, vertical = 10.dp),
        horizontalArrangement = Arrangement.spacedBy(8.dp, Alignment.CenterHorizontally),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        val content = if (enabled) colors.onAccent else colors.textDim
        if (busy) {
            CircularProgressIndicator(Modifier.size(18.dp), color = content, strokeWidth = 2.dp)
        } else if (icon != null) {
            Icon(icon, contentDescription = null, tint = content, modifier = Modifier.size(20.dp))
        }
        Text(text, color = content, fontSize = 15.sp, fontWeight = FontWeight.SemiBold, textAlign = TextAlign.Center)
    }
}

/** How a [ToneButton] is drawn: the soft accent fill of a second action, or only an outline. */
enum class ButtonTone { Soft, Outline, Danger }

/** An action beside or under the primary one; it takes the width its [modifier] gives it. */
@Composable
fun ToneButton(
    text: String,
    onClick: () -> Unit,
    modifier: Modifier = Modifier,
    tone: ButtonTone = ButtonTone.Outline,
    enabled: Boolean = true,
    icon: ImageVector? = null,
    minHeight: androidx.compose.ui.unit.Dp = TouchTarget,
) {
    val colors = Ember.colors
    val content = when {
        !enabled -> colors.textDim
        tone == ButtonTone.Soft -> colors.accentStrong
        tone == ButtonTone.Danger -> colors.danger
        else -> colors.text
    }
    val outline = when (tone) {
        ButtonTone.Soft -> colorMix(colors.accent, 0.4f, Color.Transparent, 0f)
        ButtonTone.Danger -> colorMix(colors.danger, 0.4f, Color.Transparent, 0f)
        ButtonTone.Outline -> colors.borderStrong
    }
    Row(
        modifier
            .heightIn(min = minHeight)
            .clip(FieldShape)
            .then(if (tone == ButtonTone.Soft) Modifier.background(colors.accentSoft) else Modifier)
            .border(1.dp, outline, FieldShape)
            .clickable(enabled = enabled, role = Role.Button, onClick = onClick)
            .padding(horizontal = 14.dp, vertical = 8.dp),
        horizontalArrangement = Arrangement.spacedBy(8.dp, Alignment.CenterHorizontally),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        if (icon != null) Icon(icon, contentDescription = null, tint = content, modifier = Modifier.size(20.dp))
        Text(
            text,
            color = content,
            fontSize = 14.sp,
            fontWeight = if (tone == ButtonTone.Soft) FontWeight.SemiBold else FontWeight.Medium,
            textAlign = TextAlign.Center,
            maxLines = 2,
            overflow = TextOverflow.Ellipsis,
        )
    }
}

/**
 * A field whose actions sit inside it at the end: a join code with its arrow, an invite code
 * with Copy and Rotate. [prefix] is drawn before the text and is not part of the value.
 */
@Composable
fun CodeField(
    value: String,
    onValueChange: (String) -> Unit,
    modifier: Modifier = Modifier,
    placeholder: String? = null,
    label: String? = null,
    prefix: String? = null,
    readOnly: Boolean = false,
    mono: Boolean = false,
    keyboardOptions: KeyboardOptions = KeyboardOptions.Default,
    keyboardActions: KeyboardActions = KeyboardActions.Default,
    trailing: @Composable RowScope.() -> Unit = {},
) {
    val colors = Ember.colors
    val interaction = remember { MutableInteractionSource() }
    val focused by interaction.collectIsFocusedAsState()
    val style = TextStyle(
        color = colors.text,
        fontFamily = if (mono) MonoFamily else BodyFamily,
        fontSize = if (mono) 16.sp else 15.sp,
        fontWeight = if (mono) FontWeight.Medium else FontWeight.Normal,
        letterSpacing = if (mono) 0.04.em else 0.em,
    )
    Row(
        modifier
            .fillMaxWidth()
            .heightIn(min = 54.dp)
            .clip(FieldShape)
            .background(colors.panel2)
            .border(1.dp, if (focused && !readOnly) colors.accent else colors.borderStrong, FieldShape)
            .padding(start = 14.dp, top = 3.dp, end = 3.dp, bottom = 3.dp),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(6.dp),
    ) {
        if (prefix != null) Text(prefix, color = colors.textDim, style = style)
        BasicTextField(
            value = value,
            onValueChange = onValueChange,
            modifier = Modifier
                .weight(1f)
                .heightIn(min = TouchTarget)
                .then(if (label != null) Modifier.semantics { contentDescription = label } else Modifier),
            readOnly = readOnly,
            textStyle = style,
            cursorBrush = SolidColor(colors.accent),
            singleLine = true,
            keyboardOptions = keyboardOptions,
            keyboardActions = keyboardActions,
            interactionSource = interaction,
            decorationBox = { field ->
                Box(Modifier.heightIn(min = TouchTarget), contentAlignment = Alignment.CenterStart) {
                    if (value.isEmpty() && placeholder != null) {
                        Text(placeholder, color = colors.textDim, style = style, maxLines = 1, overflow = TextOverflow.Ellipsis)
                    }
                    field()
                }
            },
        )
        trailing()
    }
}

/** A 48 dp button inside a [CodeField]; [filled] is the accent fill of a submit that is ready. */
@Composable
fun FieldAction(
    icon: ImageVector,
    label: String,
    onClick: () -> Unit,
    modifier: Modifier = Modifier,
    enabled: Boolean = true,
    filled: Boolean = false,
    busy: Boolean = false,
    tint: Color = Ember.colors.textMuted,
) {
    val colors = Ember.colors
    val shape = RoundedCornerShape(11.dp)
    val content = when {
        filled && enabled -> colors.onAccent
        !enabled -> colors.textDim
        else -> tint
    }
    Box(
        modifier
            .size(TouchTarget)
            .clip(shape)
            .then(
                when {
                    filled && enabled -> Modifier.background(colors.accent)
                    filled -> Modifier.background(colors.bg2)
                    else -> Modifier
                },
            )
            .clickable(enabled = enabled && !busy, role = Role.Button, onClickLabel = label, onClick = onClick)
            .semantics { contentDescription = label },
        contentAlignment = Alignment.Center,
    ) {
        if (busy) {
            CircularProgressIndicator(Modifier.size(20.dp), color = content, strokeWidth = 2.dp)
        } else {
            Icon(icon, contentDescription = null, tint = content, modifier = Modifier.size(21.dp))
        }
    }
}

/** A few exclusive choices side by side, each at least 48 dp tall; labels wrap rather than set the width. */
@Composable
fun <T> SegmentedControl(
    options: List<Pair<T, String>>,
    selected: T,
    onSelect: (T) -> Unit,
    modifier: Modifier = Modifier,
    fill: Boolean = false,
) {
    val colors = Ember.colors
    val shape = RoundedCornerShape(12.dp)
    Row(
        modifier
            .clip(shape)
            .background(colors.panel)
            .border(1.dp, colors.border, shape)
            .padding(3.dp)
            .selectableGroup(),
    ) {
        for ((value, text) in options) {
            val on = value == selected
            Box(
                Modifier
                    .then(if (fill) Modifier.weight(1f) else Modifier)
                    .sizeIn(minWidth = TouchTarget, minHeight = TouchTarget)
                    .clip(RoundedCornerShape(9.dp))
                    .then(if (on) Modifier.background(colors.accentSoft) else Modifier)
                    .selectable(selected = on, role = Role.Tab) { onSelect(value) }
                    .padding(horizontal = 12.dp, vertical = 6.dp),
                contentAlignment = Alignment.Center,
            ) {
                Text(
                    text,
                    color = if (on) colors.accentStrong else colors.textMuted,
                    fontSize = 12.5.sp,
                    fontWeight = if (on) FontWeight.SemiBold else FontWeight.Medium,
                    textAlign = TextAlign.Center,
                    maxLines = 2,
                    overflow = TextOverflow.Ellipsis,
                )
            }
        }
    }
}

/**
 * Discard and Save, on screen only while there is something to save. [changes] is how many
 * settings moved, when the caller can count them.
 */
@Composable
fun SaveBar(
    visible: Boolean,
    onDiscard: () -> Unit,
    onSave: () -> Unit,
    modifier: Modifier = Modifier,
    changes: Int? = null,
    saving: Boolean = false,
    saveLabel: String = t("Save"),
) {
    val colors = Ember.colors
    val i18n = LocalI18n.current
    val shape = RoundedCornerShape(18.dp)
    AnimatedVisibility(
        visible,
        modifier = modifier,
        enter = fadeIn() + slideInVertically { it / 2 },
        exit = fadeOut() + slideOutVertically { it / 2 },
    ) {
        Row(
            Modifier
                .padding(horizontal = 10.dp, vertical = 6.dp)
                .fillMaxWidth()
                .shadow(12.dp, shape)
                .clip(shape)
                .background(colors.bg2)
                .border(1.dp, colors.borderStrong, shape)
                .padding(start = 16.dp, top = 6.dp, end = 6.dp, bottom = 6.dp),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(6.dp),
        ) {
            Text(
                if (changes != null) i18n.plural("{0} unsaved change", "{0} unsaved changes", changes) else t("Unsaved changes."),
                color = colors.text,
                fontSize = 13.sp,
                fontWeight = FontWeight.Medium,
                modifier = Modifier.weight(1f).semantics { liveRegion = LiveRegionMode.Polite },
            )
            Box(
                Modifier
                    .heightIn(min = TouchTarget)
                    .clip(RoundedCornerShape(12.dp))
                    .clickable(enabled = !saving, role = Role.Button, onClick = onDiscard)
                    .padding(horizontal = 12.dp),
                contentAlignment = Alignment.Center,
            ) {
                Text(t("Discard"), color = colors.textMuted, fontSize = 13.sp, fontWeight = FontWeight.Medium)
            }
            Box(
                Modifier
                    .heightIn(min = TouchTarget)
                    .clip(RoundedCornerShape(12.dp))
                    .background(colors.accent)
                    .clickable(enabled = !saving, role = Role.Button, onClick = onSave)
                    .padding(horizontal = 16.dp),
                contentAlignment = Alignment.Center,
            ) {
                if (saving) {
                    CircularProgressIndicator(Modifier.size(18.dp), color = colors.onAccent, strokeWidth = 2.dp)
                } else {
                    Text(saveLabel, color = colors.onAccent, fontSize = 13.5.sp, fontWeight = FontWeight.SemiBold)
                }
            }
        }
    }
}
