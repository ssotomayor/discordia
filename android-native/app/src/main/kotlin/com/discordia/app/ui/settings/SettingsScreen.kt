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
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.layout.LayoutCoordinates
import androidx.compose.ui.layout.onGloballyPositioned
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.selected
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import com.discordia.app.i18n.Language
import com.discordia.app.i18n.t
import com.discordia.app.nav.BackEntry
import com.discordia.app.nav.BackPriority
import com.discordia.app.theme.Ember
import com.discordia.app.theme.colorMix
import com.discordia.app.ui.components.DxIcons
import com.discordia.app.ui.components.IconAction
import kotlinx.coroutines.launch

/** `settings_dialog::SettingsTab`, as far as Android reaches. */
enum class SettingsTab { General, Audio, Video, Updates, Diagnostics }

enum class AudioSection { Microphone, Sound }

/** `settings_mobile::group`: Updates and Diagnostics share the App tab. */
fun SettingsTab.group(): SettingsTab = if (this == SettingsTab.Diagnostics) SettingsTab.Updates else this

/** Where a test's remedy scrolls to: the scrolled column and the controls marked in it. */
private class ScrollMarks {
    var content: LayoutCoordinates? = null
    val marks = HashMap<MicRemedy, LayoutCoordinates>()

    fun offsetOf(remedy: MicRemedy): Float? {
        val column = content?.takeIf { it.isAttached } ?: return null
        val target = marks[remedy]?.takeIf { it.isAttached } ?: return null
        return column.localPositionOf(target, Offset.Zero).y
    }
}

/** `settings_dialog.rs` on a phone: the dialog fills the screen, its tabs at the bottom. */
@Composable
fun SettingsScreen(vm: SettingsViewModel, language: Language, onLanguage: (Language) -> Unit, commands: UpdateCommands, onClose: () -> Unit) {
    val colors = Ember.colors
    val tab = vm.tab
    val scroll = rememberScrollState()
    val scope = rememberCoroutineScope()
    val marks = remember { ScrollMarks() }
    val lead = with(LocalDensity.current) { 120.dp.toPx() }
    val mark: (MicRemedy) -> Modifier = { remedy -> Modifier.onGloballyPositioned { marks.marks[remedy] = it } }
    val onRemedy: (MicRemedy) -> Unit = { remedy ->
        marks.offsetOf(remedy)?.let { y -> scope.launch { scroll.animateScrollTo((y - lead).toInt().coerceAtLeast(0)) } }
    }
    BackEntry(BackPriority.SETTINGS, onBack = onClose)
    // `show_stats` is the dialog's signal in Dioxus: it starts unticked each time the dialog opens.
    DisposableEffect(vm) { onDispose { vm.toggleStats(false) } }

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
                    .verticalScroll(scroll)
                    .onGloballyPositioned { marks.content = it }
                    .padding(16.dp),
            ) {
                if (tab.group() == SettingsTab.Updates) {
                    SubTabs(
                        listOf(SettingsTab.Updates to t("Updates"), SettingsTab.Diagnostics to t("Diagnostics")),
                        tab,
                        label = t("App"),
                        onSelect = vm::showTab,
                    )
                }
                when (tab) {
                    SettingsTab.General -> GeneralTab(vm, language, onLanguage)
                    SettingsTab.Audio -> AudioTab(vm, mark, onRemedy)
                    SettingsTab.Video -> VideoTab(vm.core)
                    SettingsTab.Updates -> {
                        val updates by vm.core.updates.collectAsStateWithLifecycle()
                        UpdatesPanel(updates, commands)
                    }
                    SettingsTab.Diagnostics -> DiagnosticsTab(vm)
                }
            }
            SettingsNav(tab.group()) { if (tab.group() != it) vm.showTab(it) }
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
