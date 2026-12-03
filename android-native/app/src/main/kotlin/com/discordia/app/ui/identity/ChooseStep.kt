package com.discordia.app.ui.identity

import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.em
import androidx.compose.ui.unit.sp
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import com.discordia.app.i18n.Language
import com.discordia.app.i18n.LocalI18n
import com.discordia.app.i18n.t
import com.discordia.app.theme.DisplayFamily
import com.discordia.app.theme.Ember
import com.discordia.app.theme.MonoFamily
import com.discordia.app.ui.components.DxIcons
import com.discordia.app.ui.components.GroupedList
import com.discordia.app.ui.components.GroupedRow
import com.discordia.app.ui.components.PrimaryButton
import com.discordia.app.ui.components.RowChevron

/** The first screen: with no key on the phone, one way forward and the ways back in under it. */
@Composable
internal fun ChooseStep(vm: IdentitySetupViewModel, error: String?, language: Language, onLanguage: (Language) -> Unit) {
    val found by vm.identities.collectAsStateWithLifecycle()
    ChooseFrame(language, onLanguage) {
        if (found.isNotEmpty()) DetectedIdentities(found, vm)
        Headline(
            t("Your account is a key, and only you hold it."),
            t("No email, no password. The same key signs you in on every server you join."),
            brand = true,
        )
        error?.let { ErrorBox(LocalI18n.current.message(it)) }
        Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
            PrimaryButton(t("Create a new key"), onClick = vm::create, icon = DxIcons.Key)
            Text(
                t("You'll get 12 words to write down. They are the only way back in."),
                color = Ember.colors.textDim,
                fontSize = 12.sp,
                lineHeight = 17.sp,
                textAlign = TextAlign.Center,
                modifier = Modifier.fillMaxWidth(),
            )
        }
        Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
            LabelledRule(t("Already have one?"))
            GroupedList(dividerInset = 50.dp) {
                if (vm.googleAvailable) {
                    GroupedRow(
                        t("Sign in with Google"),
                        icon = DxIcons.Cloud,
                        subtitle = t("Bring back a Drive backup"),
                        minHeight = 60.dp,
                        onClick = vm::startGoogle,
                    ) { RowChevron() }
                }
                GroupedRow(
                    t("Restore from 12 words"),
                    icon = DxIcons.ChannelList,
                    subtitle = t("Works with the words from any Nostr wallet"),
                    minHeight = 60.dp,
                    onClick = { vm.choose(SetupStep.RestorePhrase) },
                ) { RowChevron() }
                GroupedRow(
                    t("Import a private key"),
                    icon = DxIcons.Key,
                    subtitle = t("A key you copied from another Nostr app"),
                    minHeight = 60.dp,
                    onClick = { vm.choose(SetupStep.ImportKey) },
                ) { RowChevron() }
            }
        }
    }
}

/** The mark and the language chip, over a column that sits at the bottom of the screen and scrolls when it must. */
@Composable
private fun ChooseFrame(language: Language, onLanguage: (Language) -> Unit, content: @Composable ColumnScope.() -> Unit) {
    val colors = Ember.colors
    Column(Modifier.fillMaxSize()) {
        Row(
            Modifier.fillMaxWidth().padding(start = 22.dp, top = 10.dp, end = 16.dp),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            val mark = RoundedCornerShape(10.dp)
            Box(
                Modifier.size(36.dp).clip(mark).background(colors.accentSoft).border(1.dp, colors.borderStrong, mark).clearAndSetSemantics {},
                contentAlignment = Alignment.Center,
            ) {
                Text(t("Discordia").take(1), color = colors.accent, fontFamily = DisplayFamily, fontWeight = FontWeight.ExtraBold, fontSize = 17.sp)
            }
            Spacer(Modifier.weight(1f))
            LanguageChip(language, onLanguage)
        }
        BoxWithConstraints(Modifier.weight(1f).fillMaxWidth()) {
            val full = maxHeight
            Column(
                Modifier
                    .fillMaxWidth()
                    .verticalScroll(rememberScrollState())
                    .heightIn(min = full)
                    .padding(start = 20.dp, top = 20.dp, end = 20.dp, bottom = 12.dp),
                verticalArrangement = Arrangement.Bottom,
                horizontalAlignment = Alignment.CenterHorizontally,
            ) {
                Column(
                    Modifier.widthIn(max = SetupWidth).fillMaxWidth(),
                    verticalArrangement = Arrangement.spacedBy(24.dp),
                    content = content,
                )
            }
        }
    }
}

@Composable
private fun Headline(title: String, blurb: String, brand: Boolean = false) {
    val colors = Ember.colors
    Column(Modifier.padding(horizontal = 2.dp), verticalArrangement = Arrangement.spacedBy(10.dp)) {
        if (brand) {
            Text(
                t("Discordia").uppercase(),
                color = colors.accent,
                fontFamily = MonoFamily,
                fontWeight = FontWeight.SemiBold,
                fontSize = 11.sp,
                letterSpacing = 0.1.em,
            )
        }
        Text(
            title,
            color = colors.text,
            fontFamily = DisplayFamily,
            fontWeight = FontWeight.ExtraBold,
            fontSize = 34.sp,
            lineHeight = 36.sp,
            letterSpacing = (-0.02).em,
            modifier = Modifier.semantics { heading() },
        )
        Text(blurb, color = colors.textMuted, fontSize = 15.sp, lineHeight = 22.sp)
    }
}
