package com.discordia.app.ui.identity

import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.IntrinsicSize
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.Icon
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.platform.LocalClipboardManager
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.semantics.LiveRegionMode
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.liveRegion
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.AnnotatedString
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import com.discordia.app.i18n.LocalI18n
import com.discordia.app.i18n.t
import com.discordia.app.model.Fingerprint
import com.discordia.app.theme.Ember
import com.discordia.app.theme.MonoFamily
import com.discordia.app.ui.components.DxIcons
import com.discordia.app.ui.components.PrimaryButton
import com.discordia.app.ui.components.SectionLabel
import com.discordia.app.ui.components.TouchTarget

/** A key made and not yet kept: name it, write its words down, then confirm. */
@Composable
internal fun CreateStep(vm: IdentitySetupViewModel, error: String?) {
    val colors = Ember.colors
    val draft by vm.draft.collectAsStateWithLifecycle()
    val busy by vm.busy.collectAsStateWithLifecycle()
    val identity = draft ?: return
    val words = remember(identity.phrase) { phraseWords(identity.phrase) }
    StepPage(
        t("New key"),
        onBack = vm::back,
        bottom = {
            PrimaryButton(t("I've saved my words — continue"), onClick = vm::confirm, enabled = !busy && vm.displayName.isNotBlank())
        },
    ) {
        error?.let { ErrorBox(LocalI18n.current.message(it)) }
        NameField(vm, placeholder = null)
        Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
            Row(verticalAlignment = Alignment.CenterVertically) {
                SectionLabel(t("Your {0} recovery words", words.size.toString()), Modifier.weight(1f))
                Row(
                    Modifier
                        .heightIn(min = TouchTarget)
                        .clip(RoundedCornerShape(12.dp))
                        .clickable(role = Role.Button) { vm.reveal = !vm.reveal }
                        .padding(horizontal = 8.dp),
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.spacedBy(4.dp),
                ) {
                    Icon(if (vm.reveal) DxIcons.EyeOff else DxIcons.Eye, contentDescription = null, tint = colors.accent, modifier = Modifier.size(18.dp))
                    Text(if (vm.reveal) t("Hide") else t("Reveal"), color = colors.accent, fontSize = 13.sp, fontWeight = FontWeight.SemiBold)
                }
            }
            WordGrid(words, vm.reveal)
            WarningBox(t("Write these down in order. They are the only way to restore this key if you lose this phone."))
        }
        KeySignature(identity.pubkey)
    }
}

/** The phrase one numbered word per cell, so it can be copied down a word at a time. */
@Composable
private fun WordGrid(words: List<String>, reveal: Boolean) {
    val hidden = t("The recovery words are hidden")
    val fontScale = LocalDensity.current.fontScale
    BoxWithConstraints(Modifier.fillMaxWidth()) {
        val columns = phraseColumns(maxWidth.value, fontScale)
        Column(
            Modifier.then(if (reveal) Modifier else Modifier.clearAndSetSemantics { contentDescription = hidden }),
            verticalArrangement = Arrangement.spacedBy(CELL_GAP_DP.dp),
        ) {
            for ((row, line) in words.chunked(columns).withIndex()) {
                Row(Modifier.height(IntrinsicSize.Min), horizontalArrangement = Arrangement.spacedBy(CELL_GAP_DP.dp)) {
                    for ((column, word) in line.withIndex()) {
                        WordCell(row * columns + column + 1, if (reveal) word else HIDDEN_WORD, Modifier.weight(1f).fillMaxHeight())
                    }
                    repeat(columns - line.size) { Spacer(Modifier.weight(1f)) }
                }
            }
        }
    }
}

private const val HIDDEN_WORD = "••••••"

@Composable
private fun WordCell(number: Int, word: String, modifier: Modifier = Modifier) {
    val colors = Ember.colors
    val shape = RoundedCornerShape(10.dp)
    Row(
        modifier
            .heightIn(min = 40.dp)
            .clip(shape)
            .background(colors.bg2)
            .border(1.dp, colors.edge, shape)
            .padding(horizontal = 8.dp, vertical = 6.dp)
            .semantics(mergeDescendants = true) {},
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(7.dp),
    ) {
        Text(slotNumber(number), color = colors.textDim, fontFamily = MonoFamily, fontWeight = FontWeight.Medium, fontSize = 10.sp)
        Text(word, color = colors.text, fontFamily = MonoFamily, fontWeight = FontWeight.Medium, fontSize = 13.5.sp, lineHeight = 18.sp)
    }
}

/** The new key as its colours and its first and last characters; a tap copies all of it. */
@Composable
private fun KeySignature(pubkey: String) {
    val colors = Ember.colors
    val clipboard = LocalClipboardManager.current
    var copied by remember(pubkey) { mutableStateOf(false) }
    Column(verticalArrangement = Arrangement.spacedBy(6.dp)) {
        SectionLabel(t("Your key's signature"))
        SignatureBars(pubkey, count = 16, height = 8.dp)
        Box(
            Modifier
                .fillMaxWidth()
                .heightIn(min = TouchTarget)
                .clip(RoundedCornerShape(10.dp))
                .clickable(role = Role.Button, onClickLabel = t("Copy")) {
                    clipboard.setText(AnnotatedString(pubkey))
                    copied = true
                },
            contentAlignment = Alignment.CenterStart,
        ) {
            Text(
                if (copied) t("Full key copied") else t("{0} · tap to copy the full key", Fingerprint.shortNpub(pubkey, head = 8, tail = 4)),
                color = if (copied) colors.up else colors.textDim,
                fontFamily = MonoFamily,
                fontSize = 11.sp,
                lineHeight = 16.sp,
                modifier = Modifier.semantics { liveRegion = LiveRegionMode.Polite },
            )
        }
    }
}
