package com.discordia.app.ui.identity

import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Icon
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.semantics.LiveRegionMode
import androidx.compose.ui.semantics.liveRegion
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.discordia.app.i18n.t
import com.discordia.app.model.Fingerprint
import com.discordia.app.theme.Ember
import com.discordia.app.theme.colorMix
import com.discordia.app.ui.components.DxIcons
import com.discordia.app.ui.components.DxTextField
import com.discordia.app.ui.components.PageHeader
import com.discordia.app.ui.components.SectionLabel

/** The widest a setup column grows, so a tablet or a phone on its side keeps a readable line. */
internal val SetupWidth = 520.dp

/** A step reached from the first screen: its bar, a body that scrolls, and [bottom] pinned under it. */
@Composable
internal fun StepPage(
    title: String,
    onBack: () -> Unit,
    bottom: (@Composable () -> Unit)? = null,
    content: @Composable ColumnScope.() -> Unit,
) {
    val colors = Ember.colors
    Column(Modifier.fillMaxSize()) {
        PageHeader(title, onBack)
        Column(
            Modifier.weight(1f).fillMaxWidth().verticalScroll(rememberScrollState()),
            horizontalAlignment = Alignment.CenterHorizontally,
        ) {
            Column(
                Modifier.widthIn(max = SetupWidth).fillMaxWidth().padding(start = 18.dp, top = 4.dp, end = 18.dp, bottom = 18.dp),
                verticalArrangement = Arrangement.spacedBy(18.dp),
                content = content,
            )
        }
        if (bottom != null) {
            Box(Modifier.fillMaxWidth().height(1.dp).background(colors.edge))
            Box(Modifier.fillMaxWidth().padding(horizontal = 18.dp, vertical = 12.dp), contentAlignment = Alignment.Center) {
                Box(Modifier.widthIn(max = SetupWidth)) { bottom() }
            }
        }
    }
}

@Composable
internal fun ErrorBox(message: String) {
    val colors = Ember.colors
    val shape = RoundedCornerShape(12.dp)
    Text(
        message,
        modifier = Modifier
            .fillMaxWidth()
            .clip(shape)
            .background(colorMix(colors.danger, 0.08f, Color.Transparent, 0f))
            .border(1.dp, colorMix(colors.danger, 0.4f, Color.Transparent, 0f), shape)
            .padding(horizontal = 12.dp, vertical = 10.dp)
            .semantics { liveRegion = LiveRegionMode.Polite },
        color = colors.danger,
        fontSize = 12.5.sp,
        lineHeight = 18.sp,
    )
}

/** A group's label between two rules. */
@Composable
internal fun LabelledRule(text: String, modifier: Modifier = Modifier) {
    val colors = Ember.colors
    Row(modifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(10.dp)) {
        Box(Modifier.weight(1f).height(1.dp).background(colors.edge))
        SectionLabel(text)
        Box(Modifier.weight(1f).height(1.dp).background(colors.edge))
    }
}

/** The key's colours: what a person recognises where they would never read the key. */
@Composable
internal fun SignatureBars(pubkey: String, count: Int, height: Dp, modifier: Modifier = Modifier) {
    Row(modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(3.dp)) {
        for (hsl in Fingerprint.colorSignature(pubkey, count)) {
            Box(Modifier.weight(1f).height(height).clip(RoundedCornerShape(50)).background(hsl.toColor()))
        }
    }
}

@Composable
internal fun NameField(vm: IdentitySetupViewModel, placeholder: String?) {
    Column(verticalArrangement = Arrangement.spacedBy(6.dp)) {
        SectionLabel(t("Display name"))
        DxTextField(vm.displayName, vm::editName, placeholder = placeholder, fontSize = 15f)
    }
}

/** What cannot be undone or recovered, said once in the warning colour. */
@Composable
internal fun WarningBox(text: String) {
    val colors = Ember.colors
    val shape = RoundedCornerShape(12.dp)
    Row(
        Modifier
            .fillMaxWidth()
            .clip(shape)
            .background(colorMix(colors.warn, 0.08f, Color.Transparent, 0f))
            .border(1.dp, colorMix(colors.warn, 0.28f, Color.Transparent, 0f), shape)
            .padding(horizontal = 12.dp, vertical = 10.dp),
        horizontalArrangement = Arrangement.spacedBy(8.dp),
    ) {
        Icon(DxIcons.Alert, contentDescription = null, tint = colors.warn, modifier = Modifier.size(18.dp))
        Text(text, color = colors.warn, fontSize = 12.5.sp, lineHeight = 18.sp, modifier = Modifier.weight(1f))
    }
}
