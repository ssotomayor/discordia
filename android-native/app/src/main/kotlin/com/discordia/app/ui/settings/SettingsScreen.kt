package com.discordia.app.ui.settings

import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.RowScope
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.safeDrawing
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.windowInsetsPadding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Icon
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.selected
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.discordia.app.i18n.Language
import com.discordia.app.i18n.t
import com.discordia.app.nav.BackEntry
import com.discordia.app.nav.BackPriority
import com.discordia.app.theme.DisplayFamily
import com.discordia.app.theme.DisplayTracking
import com.discordia.app.theme.Ember
import com.discordia.app.theme.colorMix
import com.discordia.app.ui.components.DxIcons
import com.discordia.app.ui.components.IconAction
import com.discordia.app.ui.components.LanguageSelector

/** `settings_dialog::SettingsTab`, as far as Android reaches. */
enum class SettingsTab { General, Audio, Video, Updates, Diagnostics }

enum class AudioSection { Microphone, Sound }

/** `settings_mobile::group`: Updates and Diagnostics share the App tab. */
fun SettingsTab.group(): SettingsTab = if (this == SettingsTab.Diagnostics) SettingsTab.Updates else this

/** `settings_dialog.rs` on a phone: the dialog fills the screen, its tabs at the bottom. */
@Composable
fun SettingsScreen(language: Language, onLanguage: (Language) -> Unit, onClose: () -> Unit) {
    val colors = Ember.colors
    var tab by rememberSaveable { mutableStateOf(SettingsTab.General) }
    var audio by rememberSaveable { mutableStateOf(AudioSection.Microphone) }
    BackEntry(BackPriority.SETTINGS, onBack = onClose)

    Box(
        Modifier
            .fillMaxSize()
            .background(Color.Black.copy(alpha = 0.5f))
            .windowInsetsPadding(WindowInsets.safeDrawing)
            .padding(8.dp),
    ) {
        val shape = RoundedCornerShape(8.dp)
        Column(
            Modifier
                .fillMaxSize()
                .clip(shape)
                .background(colors.panelSolid)
                .border(1.dp, colors.border, shape),
        ) {
            Row(
                Modifier.fillMaxWidth().heightIn(min = 48.dp).padding(horizontal = 12.dp),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                Text(
                    t("Settings"),
                    color = colors.text,
                    fontSize = 20.sp,
                    fontWeight = FontWeight.Medium,
                    modifier = Modifier.weight(1f).semantics { heading() },
                )
                IconAction(DxIcons.Close, t("Close"), onClick = onClose, tint = colors.textDim)
            }
            Box(Modifier.fillMaxWidth().height(1.dp).background(colors.border))
            Column(
                Modifier
                    .weight(1f)
                    .fillMaxWidth()
                    .verticalScroll(rememberScrollState())
                    .padding(16.dp),
            ) {
                if (tab.group() == SettingsTab.Updates) {
                    SubTabs(
                        listOf(SettingsTab.Updates to t("Updates"), SettingsTab.Diagnostics to t("Diagnostics")),
                        tab,
                        label = t("App"),
                    ) { tab = it }
                }
                when (tab) {
                    SettingsTab.General -> {
                        Heading(t("General"))
                        Card { LanguageSelector(language, onLanguage) }
                    }
                    SettingsTab.Audio -> {
                        Heading(t("Voice and audio"))
                        Blurb(t("Choose your devices, check your voice and make yourself heard."))
                        SubTabs(
                            listOf(AudioSection.Microphone to t("Microphone"), AudioSection.Sound to t("Sound")),
                            audio,
                            label = t("Voice and audio"),
                        ) { audio = it }
                    }
                    SettingsTab.Video -> {
                        Heading(t("Video and screen"))
                        Blurb(t("Your camera, and the shape of what you share."))
                    }
                    SettingsTab.Updates -> Heading(t("Updates"))
                    SettingsTab.Diagnostics -> {
                        Heading(t("Diagnostics"))
                        Blurb(t("The only thing here that configures nothing: it measures."))
                    }
                }
            }
            SettingsNav(tab.group()) { if (tab.group() != it) tab = it }
        }
    }
}

@Composable
private fun Heading(text: String) {
    Text(
        text,
        color = Ember.colors.text,
        fontFamily = DisplayFamily,
        letterSpacing = DisplayTracking,
        fontWeight = FontWeight.Bold,
        fontSize = 22.sp,
        modifier = Modifier.semantics { heading() },
    )
}

@Composable
private fun Blurb(text: String) {
    Text(
        text,
        color = Ember.colors.textDim,
        fontSize = 12.5.sp,
        modifier = Modifier.padding(top = 2.dp, bottom = 16.dp),
    )
}

@Composable
private fun Card(content: @Composable () -> Unit) {
    val colors = Ember.colors
    val shape = RoundedCornerShape(14.dp)
    Box(
        Modifier
            .padding(top = 16.dp)
            .fillMaxWidth()
            .clip(shape)
            .background(colors.panel2)
            .border(1.dp, colors.border, shape)
            .padding(16.dp),
    ) {
        content()
    }
}

/** `.dxf-settings-audio-tabs`: a segmented row, used for Audio's and App's sections. */
@Composable
private fun <T> SubTabs(options: List<Pair<T, String>>, selected: T, label: String, onSelect: (T) -> Unit) {
    val colors = Ember.colors
    val shape = RoundedCornerShape(12.dp)
    Row(
        Modifier
            .padding(bottom = 20.dp)
            .fillMaxWidth()
            .clip(shape)
            .background(colors.panel2)
            .border(1.dp, colors.border, shape)
            .semantics { contentDescription = label }
            .padding(4.dp),
        horizontalArrangement = Arrangement.spacedBy(4.dp),
    ) {
        for ((value, text) in options) {
            val active = value == selected
            Text(
                text,
                color = if (active) colors.accent else colors.text,
                fontSize = 13.sp,
                textAlign = TextAlign.Center,
                modifier = Modifier
                    .weight(1f)
                    .heightIn(min = 44.dp)
                    .clip(RoundedCornerShape(8.dp))
                    .background(if (active) colors.panelSolid else Color.Transparent)
                    .clickable(role = Role.Tab) { onSelect(value) }
                    .semantics { this.selected = active }
                    .padding(horizontal = 4.dp, vertical = 12.dp),
            )
        }
    }
}

/** `settings_mobile::Navigation`: four tabs at the foot of the dialog. */
@Composable
private fun SettingsNav(current: SettingsTab, onSelect: (SettingsTab) -> Unit) {
    val colors = Ember.colors
    Column(Modifier.fillMaxWidth().background(colors.panel2)) {
        Box(Modifier.fillMaxWidth().height(1.dp).background(colors.border))
        Row(
            Modifier.fillMaxWidth().padding(8.dp),
            horizontalArrangement = Arrangement.spacedBy(4.dp),
        ) {
            NavTab(DxIcons.Gear, t("General"), current == SettingsTab.General) { onSelect(SettingsTab.General) }
            NavTab(DxIcons.Speaker, t("Audio"), current == SettingsTab.Audio) { onSelect(SettingsTab.Audio) }
            NavTab(DxIcons.Camera, t("Video"), current == SettingsTab.Video) { onSelect(SettingsTab.Video) }
            NavTab(DxIcons.Download, t("App"), current == SettingsTab.Updates) { onSelect(SettingsTab.Updates) }
        }
    }
}

@Composable
private fun RowScope.NavTab(icon: ImageVector, label: String, active: Boolean, onClick: () -> Unit) {
    val colors = Ember.colors
    val tint = if (active) colors.accent else colors.textMuted
    Column(
        Modifier
            .weight(1f)
            .heightIn(min = 58.dp)
            .clip(RoundedCornerShape(12.dp))
            .background(if (active) colorMix(colors.accent, 0.15f, colors.panel2, 0.85f) else Color.Transparent)
            .clickable(role = Role.Tab, onClick = onClick)
            .semantics(mergeDescendants = true) { selected = active }
            .padding(horizontal = 2.dp, vertical = 8.dp),
        horizontalAlignment = Alignment.CenterHorizontally,
        verticalArrangement = Arrangement.spacedBy(5.dp, Alignment.CenterVertically),
    ) {
        Icon(icon, contentDescription = null, tint = tint, modifier = Modifier.size(20.dp))
        Text(label, color = tint, fontSize = 12.sp, lineHeight = 16.sp, textAlign = TextAlign.Center)
    }
}
