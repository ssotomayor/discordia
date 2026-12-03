package com.discordia.app.ui.tools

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
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.alpha
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.selected
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.discordia.app.theme.Ember
import com.discordia.app.ui.components.TouchTarget

/** `FIELD`: the dialogs' input, its edge turning accent on focus; [maxChars] is `maxlength`, in characters. */
@Composable
fun ToolField(
    value: String,
    onValueChange: (String) -> Unit,
    placeholder: String?,
    modifier: Modifier = Modifier,
    maxChars: Int = Int.MAX_VALUE,
    singleLine: Boolean = true,
    minLines: Int = 1,
    label: String? = null,
    keyboardOptions: KeyboardOptions = KeyboardOptions.Default,
    keyboardActions: KeyboardActions = KeyboardActions.Default,
    onFocused: () -> Unit = {},
) {
    val colors = Ember.colors
    val interaction = remember { MutableInteractionSource() }
    val focused by interaction.collectIsFocusedAsState()
    val focus by rememberUpdatedState(onFocused)
    LaunchedEffect(focused) { if (focused) focus() }
    val shape = RoundedCornerShape(10.dp)
    BasicTextField(
        value = value,
        onValueChange = { next -> onValueChange(if (charCount(next) > maxChars) next.substring(0, next.offsetByCodePoints(0, maxChars)) else next) },
        modifier = modifier
            .fillMaxWidth()
            .heightIn(min = TouchTarget)
            .clip(shape)
            .background(colors.panel2)
            .border(1.dp, if (focused) colors.accent else colors.edgeStrong, shape)
            .then(if (label != null) Modifier.semantics { contentDescription = label } else Modifier),
        textStyle = TextStyle(color = colors.text, fontSize = 12.5.sp),
        cursorBrush = SolidColor(colors.accent),
        singleLine = singleLine,
        minLines = minLines,
        maxLines = if (singleLine) 1 else 8,
        keyboardOptions = keyboardOptions,
        keyboardActions = keyboardActions,
        interactionSource = interaction,
        decorationBox = { field ->
            Box(Modifier.padding(horizontal = 12.dp, vertical = 14.dp)) {
                if (value.isEmpty() && placeholder != null) Text(placeholder, color = colors.textDim, fontSize = 12.5.sp)
                field()
            }
        },
    )
}

/** `ToolButton`: a 32 dp framed icon, accent while its panel is open. */
@Composable
fun HeaderTool(icon: ImageVector, label: String, active: Boolean, onClick: () -> Unit) {
    val colors = Ember.colors
    val shape = RoundedCornerShape(8.dp)
    Box(
        Modifier
            .sizeIn(minWidth = 40.dp, minHeight = TouchTarget)
            .clickable(role = Role.Button, onClickLabel = label, onClick = onClick)
            .semantics {
                contentDescription = label
                selected = active
            },
        contentAlignment = Alignment.Center,
    ) {
        Box(
            Modifier
                .size(32.dp)
                .clip(shape)
                .background(colors.panel2)
                .border(1.dp, if (active) colors.accent else colors.border, shape),
            contentAlignment = Alignment.Center,
        ) {
            Icon(icon, contentDescription = null, tint = if (active) colors.accent else colors.textMuted, modifier = Modifier.size(16.dp))
        }
    }
}

/** `SECONDARY`: a small bordered action. */
@Composable
fun SecondaryAction(label: String, onClick: () -> Unit, color: Color = Ember.colors.textMuted, border: Color = Ember.colors.border, enabled: Boolean = true) {
    val shape = RoundedCornerShape(8.dp)
    Box(
        Modifier
            .heightIn(min = TouchTarget)
            .alpha(if (enabled) 1f else 0.5f)
            .clickable(enabled = enabled, role = Role.Button, onClick = onClick),
        contentAlignment = Alignment.Center,
    ) {
        Text(
            label,
            color = color,
            fontSize = 12.sp,
            modifier = Modifier.border(1.dp, border, shape).padding(horizontal = 12.dp, vertical = 4.dp),
        )
    }
}
