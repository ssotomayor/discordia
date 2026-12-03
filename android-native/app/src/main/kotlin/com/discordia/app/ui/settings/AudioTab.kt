package com.discordia.app.ui.settings

import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.alpha
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.semantics.LiveRegionMode
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.liveRegion
import androidx.compose.ui.semantics.selected
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextDecoration
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import com.discordia.app.core.Core
import com.discordia.app.i18n.t
import com.discordia.app.model.AudioState
import com.discordia.app.model.MicConfig
import com.discordia.app.model.MicProfile
import com.discordia.app.theme.Ember
import com.discordia.app.theme.colorMix
import com.discordia.app.ui.components.Disclosure
import com.discordia.app.ui.components.TouchTarget

/**
 * `MicrophoneSettings` on Android: Microphone and Sound as two sections. [mark] tags the controls a
 * test's remedy scrolls to, and [onRemedy] does the scrolling.
 */
@Composable
fun AudioTab(vm: SettingsViewModel, mark: (MicRemedy) -> Modifier, onRemedy: (MicRemedy) -> Unit) {
    val core = vm.core
    val settings by core.settings.collectAsStateWithLifecycle()
    val audio by core.audio.collectAsStateWithLifecycle()
    val config by core.micConfig.collectAsStateWithLifecycle()
    val test by core.micTest.collectAsStateWithLifecycle()
    val disabled = test.mode.adjusting() || audio.reconnecting
    SettingsHeading(t("Voice and audio"))
    SettingsBlurb(t("Choose your devices, check your voice and make yourself heard."))
    SubTabs(
        listOf(AudioSection.Microphone to t("Microphone"), AudioSection.Sound to t("Sound")),
        vm.audio,
        label = t("Voice and audio"),
        onSelect = vm::showAudio,
    )
    when (vm.audio) {
        AudioSection.Microphone -> {
            Column(Modifier.alpha(if (disabled) 0.6f else 1f)) {
                InputDevice(core, audio, settings.selectedInputDevice, !disabled, mark(MicRemedy.Input))
                VoiceProfiles(core, config, !disabled)
            }
            MicTestPanel(core, test, onRemedy)
            Column(Modifier.alpha(if (disabled) 0.6f else 1f)) {
                MicVolume(core, config, !disabled, mark(MicRemedy.Volume))
                VoiceQuality(core, settings.voiceBitrateKbps, !disabled)
                AdvancedVoice(core, config, audio, !disabled)
            }
        }
        AudioSection.Sound -> Column(Modifier.alpha(if (disabled) 0.6f else 1f)) {
            OutputDevice(core, audio, settings.selectedOutputDevice, !disabled)
            AppSounds(core, settings.sfxVolume, settings.soundboardVolume, !disabled)
        }
    }
}

/** The device list with the saved one first when it is gone (`{0} (unavailable)`). */
@Composable
private fun deviceOptions(devices: List<String>, selected: String?): List<Pair<String?, String>> {
    val options = mutableListOf<Pair<String?, String>>(null to t("System default"))
    if (selected != null && selected !in devices) options += selected to t("{0} (unavailable)", selected)
    options += devices.map { it to it }
    return options
}

@Composable
private fun InputDevice(core: Core, audio: AudioState, selected: String?, enabled: Boolean, anchor: Modifier) {
    val colors = Ember.colors
    val options = deviceOptions(audio.inputs, selected)
    Column(Modifier.padding(bottom = 8.dp)) {
        FieldCaption(t("Microphone"))
        SelectField(
            t("Microphone"),
            options.firstOrNull { it.first == selected }?.second ?: t("System default"),
            options,
            core::setInputDevice,
            modifier = anchor,
            enabled = enabled,
        )
        val note = if (audio.inUse) {
            t("In use: {0}", audio.activeInput ?: t("Unavailable"))
        } else {
            t("Start a test to see which microphone is in use.")
        }
        Text(note, color = colors.textDim, fontSize = 12.sp, modifier = Modifier.padding(vertical = 6.dp))
        val fallback = audio.activeInput?.takeIf { audio.inUse && selected != null && it != selected }
        if (fallback != null) {
            Text(t("Selected microphone unavailable. Using {0}.", fallback), color = colors.accent, fontSize = 12.sp)
        }
    }
}

/** `.dxf-mic-profiles`: two columns of presets on a phone. */
@Composable
private fun VoiceProfiles(core: Core, config: MicConfig, enabled: Boolean) {
    val colors = Ember.colors
    Text(
        t("Voice profile"),
        color = colors.text,
        fontSize = 13.sp,
        fontWeight = FontWeight.SemiBold,
        modifier = Modifier.padding(top = 16.dp),
    )
    Column(Modifier.padding(top = 12.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
        for (row in MicProfile.entries.chunked(2)) {
            Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                for (profile in row) {
                    ProfileButton(t(profile.label()), config.profile == profile, enabled, Modifier.weight(1f)) {
                        core.selectMicProfile(profile)
                    }
                }
            }
        }
    }
    Text(t(config.profile.description()), color = colors.textDim, fontSize = 12.sp, lineHeight = 18.sp, modifier = Modifier.padding(top = 6.dp))
    if (!config.headphones && config.echo) {
        SettingsNote(t("Echo cancellation is enabled for speakers. Use headphones for the most natural voice."))
    }
}

@Composable
private fun ProfileButton(label: String, pressed: Boolean, enabled: Boolean, modifier: Modifier, onClick: () -> Unit) {
    val colors = Ember.colors
    val shape = RoundedCornerShape(8.dp)
    Box(
        modifier
            .heightIn(min = TouchTarget)
            .clip(shape)
            .background(if (pressed) colorMix(colors.accent, 0.12f, Color.Transparent, 0f) else Color.Transparent)
            .border(1.dp, if (pressed) colors.accent else colors.border, shape)
            .clickable(enabled = enabled, role = Role.Button, onClick = onClick)
            .semantics { selected = pressed }
            .padding(horizontal = 6.dp, vertical = 9.dp),
        contentAlignment = Alignment.Center,
    ) {
        Text(label, color = if (pressed) colors.text else colors.textMuted, fontSize = 14.sp, lineHeight = 18.sp, textAlign = TextAlign.Center)
    }
}

/** `.dxf-mic-volume-row`: the label and its line, then the slider and its value. */
@Composable
private fun MicVolume(core: Core, config: MicConfig, enabled: Boolean, anchor: Modifier) {
    val colors = Ember.colors
    val label = t("Microphone Volume")
    Column(anchor.padding(top = 8.dp)) {
        Text(label, color = colors.text, fontWeight = FontWeight.SemiBold, fontSize = 14.sp)
        Text(t("Changes how loud your voice sounds to others."), color = colors.textMuted, fontSize = 12.sp, modifier = Modifier.padding(top = 3.dp))
        Row(verticalAlignment = Alignment.CenterVertically) {
            SettingsSlider(
                label,
                config.volume,
                0..200,
                "${config.volume}%",
                onChange = { core.applyMicrophone(config.copy(volume = it).manual(), persist = false) },
                modifier = Modifier.weight(1f),
                enabled = enabled,
                onFinished = { core.applyMicrophone(core.micConfig.value, persist = true) },
            )
            Text("${config.volume}%", color = colors.text, fontSize = 14.sp, textAlign = TextAlign.End, modifier = Modifier.width(48.dp))
        }
    }
}

@Composable
private fun VoiceQuality(core: Core, kbps: Int, enabled: Boolean) {
    val label = t("Voice quality")
    val options = VOICE_BITRATES.map { (value, key) -> value to t(key) }
    Column(Modifier.padding(top = 8.dp)) {
        FieldCaption(label)
        SelectField(
            label,
            options.firstOrNull { it.first == normalizeVoiceBitrate(kbps) }?.second.orEmpty(),
            options,
            { core.setVoiceBitrate(normalizeVoiceBitrate(it)) },
            enabled = enabled,
        )
        SettingsNote(t("Higher sounds better on low voices and background music, and costs more upload."))
    }
}

/** `.dxf-mic-advanced`: everything a preset sets, by hand; each change makes the profile Custom. */
@Composable
private fun AdvancedVoice(core: Core, config: MicConfig, audio: AudioState, enabled: Boolean) {
    val colors = Ember.colors
    val commit = { next: MicConfig -> core.applyMicrophone(next, persist = true) }
    FoldCard(t("Advanced voice settings")) {
        Column(Modifier.padding(vertical = 12.dp)) {
            FieldCaption(t("Listening with"))
            val options = listOf(true to t("Headphones"), false to t("Speakers"))
            SelectField(
                t("Listening with"),
                if (config.headphones) t("Headphones") else t("Speakers"),
                options,
                { commit(config.listeningWith(it)) },
                enabled = enabled,
            )
        }
        SliderControl(
            t("Sensitivity"),
            peakToMeterPct(config.threshold),
            0..100,
            peakToDbLabel(config.threshold),
            onChange = { core.applyMicrophone(config.copy(threshold = meterPctToPeak(it)).manual(), persist = false) },
            enabled = enabled && config.gate,
            onFinished = { core.applyMicrophone(core.micConfig.value, persist = true) },
        )
        CheckRow(t("Transmit only when I speak"), config.gate, { commit(config.copy(gate = it).manual()) }, enabled = enabled, size = 13f)
        CheckRow(
            t("Use voice detection (experimental)"),
            config.gate && config.voiceDetection,
            { commit(config.withVoiceDetection(it)) },
            enabled = enabled,
        )
        if (config.gate && config.voiceDetection) {
            SettingsNote(t("Detects speech and keeps a short lead-in to preserve word beginnings. Check the result with the microphone test."))
        }
        CheckRow(t("Automatic gain control"), config.agc, { commit(config.copy(agc = it).manual()) }, enabled = enabled)
        CheckRow(t("Noise cancellation"), config.denoise, { commit(config.copy(denoise = it).manual()) }, enabled = enabled)
        if (config.denoise) {
            SettingsNote(t("Noise filter: RNNoise"), size = 12f)
            SliderControl(
                t("Suppression strength"),
                config.suppression,
                6..60,
                t("{0} dB max", config.suppression.toString()),
                onChange = { core.applyMicrophone(config.copy(suppression = it).manual(), persist = false) },
                enabled = enabled,
                onFinished = { core.applyMicrophone(core.micConfig.value, persist = true) },
            )
            SettingsNote(t("Lower keeps more of your voice, and more of the room with it."), size = 12f)
            SettingsNote(t("Strength blends filtered audio with the time-aligned original; it does not change microphone volume."))
            if (audio.denoisePaused) {
                Row(
                    Modifier.fillMaxWidth().padding(top = 6.dp).semantics { liveRegion = LiveRegionMode.Polite },
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.spacedBy(12.dp),
                ) {
                    Text(
                        t("Noise cancellation paused because no filter could run smoothly."),
                        color = colors.warn,
                        fontSize = 12.sp,
                        modifier = Modifier.weight(1f),
                    )
                    OutlineButton(t("Retry"), onClick = core::retryNoiseCancellation)
                }
            }
        }
        CheckRow(t("Echo cancellation"), config.echo, { commit(config.copy(echo = it).manual()) }, enabled = enabled)
        CheckRow(t("Reduce low-frequency rumble"), config.highPass, { commit(config.copy(highPass = it).manual()) }, enabled = enabled)
    }
}

/** `settings_audio::OutputDevice`, which a phone keeps under Sound. */
@Composable
private fun OutputDevice(core: Core, audio: AudioState, selected: String?, enabled: Boolean) {
    val options = deviceOptions(audio.outputs, selected)
    Column(Modifier.padding(bottom = 8.dp)) {
        FieldCaption(t("Audio output"))
        SelectField(
            t("Audio output"),
            options.firstOrNull { it.first == selected }?.second ?: t("System default"),
            options,
            core::setOutputDevice,
            enabled = enabled,
        )
    }
}

/** `settings_audio::AppSounds` on Android: borderless, open, without the soundboard in its title. */
@Composable
private fun AppSounds(core: Core, sfx: Int, soundboard: Int, enabled: Boolean) {
    val colors = Ember.colors
    Disclosure(
        initiallyOpen = true,
        summary = { Text(t("App sounds"), color = colors.text, fontSize = 14.sp, fontWeight = FontWeight.Medium) },
    ) {
        Column {
            Text(t("Adjust the volume of what you hear in the app."), color = colors.textMuted, fontSize = 12.sp, modifier = Modifier.padding(top = 4.dp, bottom = 12.dp))
            SoundRow(t("App sounds"), t("App sounds volume"), sfx, enabled, core::setSfxVolume)
            SoundRow(t("Soundboard volume"), t("Soundboard playback volume"), soundboard, enabled, core::setSoundboardVolume)
            Text(
                t("Do Not Disturb silences incoming alerts. Sounds for your own actions remain available."),
                color = colors.textMuted,
                fontSize = 12.sp,
                modifier = Modifier.padding(top = 4.dp, bottom = 12.dp),
            )
            Box(
                Modifier
                    .heightIn(min = TouchTarget)
                    .clickable(role = Role.Button, onClick = core::previewAppSound),
                contentAlignment = Alignment.CenterStart,
            ) {
                Text(t("Test app sound"), color = colors.textMuted, fontSize = 12.sp, textDecoration = TextDecoration.Underline)
            }
        }
    }
}

/** `.dxf-audio-sound-row` at phone width: the label above its slider and value. */
@Composable
private fun SoundRow(label: String, description: String, value: Int, enabled: Boolean, onChange: (Int) -> Unit) {
    val colors = Ember.colors
    Column(Modifier.padding(vertical = 4.dp)) {
        Text(label, color = colors.text, fontSize = 14.sp)
        Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            SettingsSlider(description, value, 0..100, "$value%", onChange, Modifier.weight(1f), enabled = enabled)
            Text("$value%", color = colors.text, fontSize = 12.sp, textAlign = TextAlign.End, modifier = Modifier.width(40.dp))
        }
    }
}
