package com.discordia.app.ui.settings

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.getValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import com.discordia.app.i18n.LocalI18n
import com.discordia.app.i18n.t
import com.discordia.app.model.MediaStats
import com.discordia.app.model.ScreenStats
import com.discordia.app.theme.Ember
import com.discordia.app.theme.MonoFamily

/** The Diagnostics tab: connection stats while shown, and the call recorder. */
@Composable
fun DiagnosticsTab(vm: SettingsViewModel) {
    SettingsHeading(t("Diagnostics"))
    SettingsBlurb(t("The only thing here that configures nothing: it measures."))
    CheckRow(t("Connection stats"), vm.showStats, vm::toggleStats, size = 11f)
    if (vm.showStats) {
        // `ConnectionStats` polls only while it is mounted: leaving the tab or the dialog stops it.
        DisposableEffect(vm) {
            vm.core.setStatsPolling(true)
            onDispose { vm.core.setStatsPolling(false) }
        }
        val stats by vm.core.mediaStats.collectAsStateWithLifecycle()
        ConnectionStats(stats)
    }
    CallRecording(vm)
}

/** `channels::ConnectionStats`. */
@Composable
private fun ConnectionStats(stats: MediaStats) {
    val colors = Ember.colors
    val i18n = LocalI18n.current
    Column(Modifier.padding(top = 4.dp)) {
        Box(Modifier.fillMaxWidth().height(1.dp).background(colors.border))
        if (stats.voice.isEmpty()) {
            Text(t("Waiting for the first reading — join a voice channel."), color = colors.textDim, fontSize = 10.sp, modifier = Modifier.padding(top = 6.dp))
        }
        for (track in stats.voice) {
            ChipLine(track.name, trackChips(track, i18n))
        }
        ScreenRow(stats.screenOut, outbound = true, nativeShare = stats.nativeScreenShare)
        ScreenRow(stats.screenIn, outbound = false, nativeShare = false)
    }
}

@OptIn(ExperimentalLayoutApi::class)
@Composable
private fun ChipLine(name: String, chips: List<StatChip>) {
    val colors = Ember.colors
    FlowRow(
        Modifier.fillMaxWidth().padding(vertical = 2.dp),
        horizontalArrangement = Arrangement.spacedBy(6.dp),
    ) {
        Text(name, color = colors.textMuted, fontFamily = MonoFamily, fontSize = 10.sp, maxLines = 1, overflow = TextOverflow.Ellipsis)
        for (chip in chips) {
            Text(chip.text, color = if (chip.warn) colors.warn else colors.textDim, fontFamily = MonoFamily, fontSize = 10.sp)
        }
    }
}

@OptIn(ExperimentalLayoutApi::class)
@Composable
private fun ScreenRow(stats: ScreenStats?, outbound: Boolean, nativeShare: Boolean) {
    val colors = Ember.colors
    val i18n = LocalI18n.current
    val direction = i18n.label(if (outbound) "outbound" else "inbound")
    Column(Modifier.padding(top = 4.dp)) {
        Box(Modifier.fillMaxWidth().height(1.dp).background(colors.border))
        if (stats == null) {
            Row(Modifier.padding(top = 6.dp), verticalAlignment = Alignment.Top) {
                Text(
                    t("Screen share {0}: ", direction) + i18n.label(screenWaiting(outbound, nativeShare)),
                    color = colors.textDim,
                    fontSize = 10.sp,
                )
            }
            return@Column
        }
        Text(t("Screen share {0}", direction), color = colors.textMuted, fontFamily = MonoFamily, fontSize = 10.sp, modifier = Modifier.padding(top = 6.dp))
        FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            for (chip in screenChips(stats, i18n)) Text(chip, color = colors.textDim, fontFamily = MonoFamily, fontSize = 10.sp)
        }
        if (!stats.outbound && decoderMode(stats.codecImplementation) == "Not reported") {
            Text(
                t("The browser did not identify the active decoder as hardware or software. Missing data does not mean CPU decoding."),
                color = colors.textMuted,
                fontSize = 10.sp,
            )
        }
        receptionLine(stats, i18n).takeIf { it.isNotEmpty() }?.let { Text(it, color = colors.textDim, fontFamily = MonoFamily, fontSize = 10.sp) }
        stats.error?.let { Text(t("Stats error: {0}", it), color = colors.warn, fontFamily = MonoFamily, fontSize = 10.sp) }
    }
}

/** `settings_dialog::CallRecording`: what it saves is said before it is turned on. */
@Composable
private fun CallRecording(vm: SettingsViewModel) {
    val colors = Ember.colors
    Column(Modifier.padding(top = 16.dp)) {
        CheckRow(t("Record calls"), vm.recordingFolder != null, vm::setRecording, size = 11f)
        SettingsNote(
            t("Saves your microphone before and after processing, every voice you hear, and network figures to a folder on this computer, until you turn it off or quit. Tell the people in the call."),
            indent = true,
        )
        vm.recordingFolder?.let { folder ->
            Row(
                Modifier.padding(start = 20.dp, top = 4.dp),
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.spacedBy(8.dp),
            ) {
                Text(folder, color = colors.textMuted, fontSize = 11.sp, maxLines = 1, overflow = TextOverflow.Ellipsis, modifier = Modifier.weight(1f))
                OutlineButton(t("Open folder"), vm::openRecordingFolder)
            }
        }
        vm.recordingError?.let { SettingsNote(it, indent = true, color = colors.danger) }
    }
}
