package com.discordia.app.ui.components

import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.interaction.collectIsFocusedAsState
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.sizeIn
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.BasicTextField
import androidx.compose.foundation.text.KeyboardActions
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.material3.Icon
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.em
import androidx.compose.ui.unit.sp
import com.discordia.app.theme.BodyFamily
import com.discordia.app.theme.Ember

/** The 48 dp floor Android asks of anything tappable. */
val TouchTarget = 48.dp

/** `.dxf-cta`: the accent gradient while live; disabled gets its own surface, not a fade. */
@Composable
fun CtaButton(text: String, enabled: Boolean, onClick: () -> Unit, modifier: Modifier = Modifier) {
    val colors = Ember.colors
    val shape = RoundedCornerShape(12.dp)
    val surface = if (enabled) {
        Modifier.background(Brush.horizontalGradient(listOf(colors.accentStrong, colors.accent)), shape)
    } else {
        Modifier.background(colors.panel2, shape).border(1.dp, colors.border, shape)
    }
    Box(
        modifier = modifier
            .fillMaxWidth()
            .heightIn(min = TouchTarget)
            .clip(shape)
            .then(surface)
            .clickable(enabled = enabled, role = Role.Button, onClick = onClick)
            .padding(horizontal = 16.dp, vertical = 10.dp),
        contentAlignment = Alignment.Center,
    ) {
        Text(
            text = text,
            color = if (enabled) Color(0xFF1A1206) else colors.textDim,
            fontSize = 14.sp,
            fontWeight = if (enabled) FontWeight.Bold else FontWeight.SemiBold,
            textAlign = TextAlign.Center,
        )
    }
}

/** A quiet full-width text action, like `BackButton` in `identity_setup.rs`. */
@Composable
fun TextAction(text: String, onClick: () -> Unit, modifier: Modifier = Modifier, color: Color = Ember.colors.textMuted) {
    Box(
        modifier = modifier
            .fillMaxWidth()
            .heightIn(min = TouchTarget)
            .clickable(role = Role.Button, onClick = onClick),
        contentAlignment = Alignment.Center,
    ) {
        Text(text = text, color = color, fontSize = 12.sp)
    }
}

/** `LABEL` in `identity_setup.rs`: 10 px, semibold, uppercase, wide tracking. */
@Composable
fun FieldLabel(text: String, modifier: Modifier = Modifier) {
    Text(
        text = text.uppercase(),
        modifier = modifier,
        color = Ember.colors.textMuted,
        fontSize = 10.sp,
        fontWeight = FontWeight.SemiBold,
        letterSpacing = 0.05.em,
    )
}

/** `INPUT` in `identity_setup.rs`: transparent, an edge border that turns accent on focus. */
@Composable
fun DxTextField(
    value: String,
    onValueChange: (String) -> Unit,
    modifier: Modifier = Modifier,
    placeholder: String? = null,
    singleLine: Boolean = true,
    minLines: Int = 1,
    fontFamily: FontFamily = BodyFamily,
    fontSize: Float = 14f,
    keyboardOptions: KeyboardOptions = KeyboardOptions.Default,
    keyboardActions: KeyboardActions = KeyboardActions.Default,
) {
    val colors = Ember.colors
    val interaction = remember { MutableInteractionSource() }
    val focused by interaction.collectIsFocusedAsState()
    val shape = RoundedCornerShape(8.dp)
    BasicTextField(
        value = value,
        onValueChange = onValueChange,
        modifier = modifier
            .fillMaxWidth()
            .heightIn(min = TouchTarget)
            .border(1.dp, if (focused) colors.accent else colors.edge, shape),
        textStyle = TextStyle(color = colors.text, fontFamily = fontFamily, fontSize = fontSize.sp),
        cursorBrush = SolidColor(colors.accent),
        singleLine = singleLine,
        minLines = minLines,
        maxLines = if (singleLine) 1 else Int.MAX_VALUE,
        keyboardOptions = keyboardOptions,
        keyboardActions = keyboardActions,
        interactionSource = interaction,
        decorationBox = { field ->
            Box(Modifier.padding(horizontal = 12.dp, vertical = 12.dp)) {
                if (value.isEmpty() && placeholder != null) {
                    Text(placeholder, color = colors.textDim, fontFamily = fontFamily, fontSize = fontSize.sp)
                }
                field()
            }
        },
    )
}

/** An icon-only button: 48 dp to touch, [label] for TalkBack. */
@Composable
fun IconAction(
    icon: ImageVector,
    label: String,
    onClick: () -> Unit,
    modifier: Modifier = Modifier,
    tint: Color = Ember.colors.textMuted,
    iconSize: Dp = 20.dp,
) {
    Box(
        modifier = modifier
            .sizeIn(minWidth = TouchTarget, minHeight = TouchTarget)
            .clip(RoundedCornerShape(12.dp))
            .clickable(role = Role.Button, onClickLabel = label, onClick = onClick),
        contentAlignment = Alignment.Center,
    ) {
        Icon(icon, contentDescription = label, tint = tint, modifier = Modifier.size(iconSize))
    }
}

/** `profiles::Avatar` without a picture: the name's first letter in accent. */
@Composable
fun AvatarPlaceholder(name: String, size: Dp, modifier: Modifier = Modifier, fontSize: Float = 12f) {
    val colors = Ember.colors
    val shape = RoundedCornerShape(6.dp)
    val initial = name.firstOrNull()?.let { if (it in 'a'..'z') it - 32 else it }?.toString() ?: "?"
    Box(
        modifier = modifier
            .size(size)
            .clip(shape)
            .border(1.dp, colors.border, shape),
        contentAlignment = Alignment.Center,
    ) {
        Text(initial, color = colors.accent, fontSize = fontSize.sp, fontWeight = FontWeight.Medium)
    }
}
