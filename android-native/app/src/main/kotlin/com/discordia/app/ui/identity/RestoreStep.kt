package com.discordia.app.ui.identity

import androidx.compose.ui.text.input.TextFieldValue
import androidx.compose.ui.text.TextRange
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.interaction.collectIsFocusedAsState
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.BasicTextField
import androidx.compose.foundation.text.KeyboardActions
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.material3.Icon
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.platform.LocalClipboardManager
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import com.discordia.app.i18n.LocalI18n
import com.discordia.app.i18n.t
import com.discordia.app.theme.Ember
import com.discordia.app.theme.MonoFamily
import com.discordia.app.ui.components.DxIcons
import com.discordia.app.ui.components.PrimaryButton
import com.discordia.app.ui.components.SectionLabel
import com.discordia.app.ui.components.TouchTarget

/** A phrase typed a word per slot or pasted whole; the core receives the slots joined. */
@Composable
internal fun RestoreStep(vm: IdentitySetupViewModel, error: String?) {
    val colors = Ember.colors
    val busy by vm.busy.collectAsStateWithLifecycle()
    val clipboard = LocalClipboardManager.current
    val slots = vm.slots
    val requesters = remember(slots.size) { List(slots.size) { FocusRequester() } }
    var moveTo by remember { mutableStateOf<Int?>(null) }
    LaunchedEffect(moveTo, requesters) {
        val target = moveTo ?: return@LaunchedEffect
        runCatching { requesters.getOrNull(target)?.requestFocus() }
        moveTo = null
    }
    StepPage(
        t("Restore from 12 words"),
        onBack = vm::back,
        bottom = {
            PrimaryButton(
                t("Restore key"),
                onClick = vm::restore,
                enabled = !busy && vm.displayName.isNotBlank() && vm.phrase.isNotBlank(),
            )
        },
    ) {
        Text(
            t("Type or paste the words from Discordia or any other Nostr wallet."),
            color = colors.textMuted,
            fontSize = 14.sp,
            lineHeight = 21.sp,
        )
        error?.let { ErrorBox(LocalI18n.current.message(it)) }
        Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
            Row(verticalAlignment = Alignment.CenterVertically) {
                SectionLabel(
                    t("Recovery phrase · {0} / {1}", filledSlots(slots).toString(), slots.size.toString()),
                    Modifier.weight(1f),
                )
                Row(
                    Modifier
                        .heightIn(min = TouchTarget)
                        .clip(RoundedCornerShape(12.dp))
                        .clickable(role = Role.Button) { clipboard.getText()?.text?.let(vm::pastePhrase) }
                        .padding(horizontal = 8.dp),
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.spacedBy(4.dp),
                ) {
                    Icon(DxIcons.Clipboard, contentDescription = null, tint = colors.accent, modifier = Modifier.size(18.dp))
                    Text(t("Paste all"), color = colors.accent, fontSize = 13.sp, fontWeight = FontWeight.SemiBold)
                }
            }
            val fontScale = LocalDensity.current.fontScale
            BoxWithConstraints(Modifier.fillMaxWidth()) {
                val columns = phraseColumns(maxWidth.value, fontScale)
                Column(verticalArrangement = Arrangement.spacedBy(CELL_GAP_DP.dp)) {
                    for ((row, line) in slots.chunked(columns).withIndex()) {
                        Row(horizontalArrangement = Arrangement.spacedBy(CELL_GAP_DP.dp)) {
                            for ((column, word) in line.withIndex()) {
                                val index = row * columns + column
                                SlotField(
                                    index = index,
                                    value = word,
                                    last = index == slots.lastIndex,
                                    requester = requesters[index],
                                    onChange = { text, inserted -> vm.editSlot(index, text, inserted)?.let { moveTo = it } },
                                    onNext = { moveTo = index + 1 },
                                    modifier = Modifier.weight(1f),
                                )
                            }
                            repeat(columns - line.size) { Spacer(Modifier.weight(1f)) }
                        }
                    }
                }
            }
            Text(
                t("The words are hidden from the keyboard's suggestions and history."),
                color = colors.textDim,
                fontSize = 12.sp,
                lineHeight = 17.sp,
            )
        }
        NameField(vm, placeholder = t("your-handle"))
    }
}

@Composable
private fun SlotField(
    index: Int,
    value: String,
    last: Boolean,
    requester: FocusRequester,
    onChange: (String, String?) -> Unit,
    onNext: () -> Unit,
    modifier: Modifier = Modifier,
) {
    val colors = Ember.colors
    // The selection before an edit is what tells a paste over the word from one after it.
    var field by remember { mutableStateOf(TextFieldValue(value, TextRange(value.length))) }
    if (field.text != value) field = TextFieldValue(value, TextRange(value.length))
    val shape = RoundedCornerShape(10.dp)
    val interaction = remember { MutableInteractionSource() }
    val focused by interaction.collectIsFocusedAsState()
    val label = t("Word {0}", (index + 1).toString())
    BasicTextField(
        value = field,
        onValueChange = { next ->
            val before = field
            field = next
            if (next.text != before.text) {
                onChange(next.text, insertedText(before.text, before.selection.start, before.selection.end, next.text))
            }
        },
        modifier = modifier
            .heightIn(min = TouchTarget)
            .clip(shape)
            .background(colors.panel2)
            .border(1.dp, if (focused) colors.accent else colors.border, shape)
            .focusRequester(requester)
            .semantics { contentDescription = label },
        textStyle = TextStyle(color = colors.text, fontFamily = MonoFamily, fontWeight = FontWeight.Medium, fontSize = 13.5.sp),
        cursorBrush = SolidColor(colors.accent),
        singleLine = true,
        // The password type is what keeps the words out of the keyboard's suggestions and history.
        keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Password, imeAction = if (last) ImeAction.Done else ImeAction.Next),
        keyboardActions = KeyboardActions(onNext = { onNext() }),
        interactionSource = interaction,
        decorationBox = { field ->
            Row(
                Modifier.padding(horizontal = 8.dp),
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.spacedBy(7.dp),
            ) {
                Text(
                    slotNumber(index + 1),
                    color = colors.textDim,
                    fontFamily = MonoFamily,
                    fontWeight = FontWeight.Medium,
                    fontSize = 10.sp,
                    modifier = Modifier.clearAndSetSemantics {},
                )
                Box(Modifier.weight(1f)) { field() }
            }
        },
    )
}
