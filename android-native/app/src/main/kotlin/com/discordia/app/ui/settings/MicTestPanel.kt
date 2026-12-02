package com.discordia.app.ui.settings

import androidx.compose.animation.core.animateFloatAsState
import androidx.compose.animation.core.tween
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.Icon
import androidx.compose.material3.LinearProgressIndicator
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.getValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.alpha
import androidx.compose.ui.draw.clip
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.semantics.LiveRegionMode
import androidx.compose.ui.semantics.ProgressBarRangeInfo
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.liveRegion
import androidx.compose.ui.semantics.progressBarRangeInfo
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.em
import androidx.compose.ui.unit.sp
import com.discordia.app.core.Core
import com.discordia.app.i18n.LocalI18n
import com.discordia.app.i18n.t
import com.discordia.app.model.MicRecommendation
import com.discordia.app.model.MicStatus
import com.discordia.app.model.MicTest
import com.discordia.app.model.MicTestMode
import com.discordia.app.theme.Ember
import com.discordia.app.theme.colorMix
import com.discordia.app.ui.components.DxIcons

private val Good = Color(0xFF72C986)
private val Caution = Color(0xFFE7B85B)
private val Loud = Color(0xFFE27B74)

/**
 * `MicrophoneTestPanel`: the local test, the 15 s adjustment and its comparison. The audio and the
 * mode's own progress are the core's; the panel only asks for a mode.
 */
@Composable
fun MicTestPanel(core: Core, test: MicTest, onRemedy: (MicRemedy) -> Unit) {
    val colors = Ember.colors
    val mode = test.mode
    val adjusting = mode.adjusting()
    val tone = test.status.tone()
    val toneColor = when (tone) {
        MicTone.Good -> Good
        MicTone.Warning -> colors.accent
        MicTone.Neutral -> colors.textDim
    }
    val shape = RoundedCornerShape(10.dp)
    val step = { next: MicTestStep -> core.setMicTestMode(next.mode, next.clearError) }
    // The test is the panel's: leaving the section or the dialog stops it, as dropping the component does.
    DisposableEffect(core) {
        core.setMicTestOpen(true)
        onDispose {
            core.setMicTestMode(MicTestMode.Idle, clearError = false)
            core.setMicTestOpen(false)
        }
    }
    Column(
        Modifier
            .padding(bottom = 16.dp)
            .fillMaxWidth()
            .heightIn(min = 226.dp)
            .clip(shape)
            .background(colors.panel2)
            .border(1.dp, colorMix(colors.text, 0.25f, colors.border, 0.75f), shape)
            .padding(18.dp),
    ) {
        Text(t(micEyebrow(test)).uppercase(), color = colors.textMuted, fontSize = 11.sp, letterSpacing = 0.08.em)
        if (!adjusting) {
            Row(
                Modifier.padding(top = 10.dp).semantics(mergeDescendants = true) { liveRegion = LiveRegionMode.Polite },
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.spacedBy(12.dp),
            ) {
                StatusDot(test.status, toneColor)
                Text(
                    t(test.status.title()),
                    color = if (tone == MicTone.Warning) toneColor else colors.text,
                    fontSize = 24.sp,
                    lineHeight = 31.sp,
                    fontWeight = FontWeight.SemiBold,
                    modifier = Modifier.semantics { heading() },
                )
            }
            Text(
                t(test.status.detail()),
                color = colors.textMuted,
                fontSize = 14.sp,
                lineHeight = 21.sp,
                modifier = Modifier.padding(top = 6.dp).heightIn(min = 42.dp),
            )
        }
        if (!adjusting || mode == MicTestMode.Record) {
            Meter(meterLevel(test), active = mode == MicTestMode.Monitor || mode == MicTestMode.Record || test.inCall)
        }
        when {
            test.inCall -> Text(t("Leave your voice call to test the microphone."), color = colors.textDim, fontSize = 12.sp, modifier = Modifier.padding(top = 8.dp))
            mode == MicTestMode.Record -> Recording(test.elapsedMs)
            mode == MicTestMode.Analyze -> Text(
                t("Comparing voice profiles on this device…"),
                color = colors.textMuted,
                fontSize = 12.sp,
                modifier = Modifier.padding(top = 8.dp).semantics { liveRegion = LiveRegionMode.Polite },
            )
            else -> test.recommendation?.let { Recommendation(it, mode, step, core::applyMicRecommendation) }
        }
        Column(Modifier.padding(top = 16.dp), verticalArrangement = Arrangement.spacedBy(10.dp)) {
            if (!adjusting && !test.inCall) {
                Text(
                    if (mode == MicTestMode.Monitor) {
                        t("Only you hear this test. Use headphones to avoid feedback.")
                    } else {
                        t("Only you hear the test. The 15-second adjustment applies after you confirm.")
                    },
                    color = colors.textDim,
                    fontSize = 12.sp,
                )
            }
            ButtonRow {
                OutlineButton(
                    if (mode == MicTestMode.Monitor) t("Stop test") else t("Test microphone"),
                    onClick = { step(testPressed(mode)) },
                    enabled = !test.inCall && !adjusting,
                )
                val remedy = test.status.action()
                if (!adjusting && remedy != null) {
                    FilledButton(t(remedy), onClick = { remedyPressed(core, test.status, onRemedy) })
                } else {
                    FilledButton(t("Adjust my microphone"), onClick = { step(adjustPressed()) }, enabled = !test.inCall && !adjusting)
                }
            }
        }
        if (adjusting) {
            OutlineButton(t("Keep my settings"), onClick = { step(keepPressed()) }, modifier = Modifier.padding(top = 8.dp), color = colors.textMuted)
        }
        test.error?.let {
            Text(
                LocalI18n.current.message(it),
                color = colors.danger,
                fontSize = 12.sp,
                modifier = Modifier.padding(top = 8.dp).semantics { liveRegion = LiveRegionMode.Assertive },
            )
        }
    }
}

private fun remedyPressed(core: Core, status: MicStatus, onRemedy: (MicRemedy) -> Unit) {
    when (status.remedy()) {
        MicRemedy.Unmute -> if (status == MicStatus.Deafened) core.toggleDeafen() else core.toggleMute()
        MicRemedy.Volume, MicRemedy.Input -> onRemedy(status.remedy())
    }
}

@Composable
private fun StatusDot(status: MicStatus, color: Color) {
    Box(Modifier.size(20.dp).clip(CircleShape).background(color), contentAlignment = Alignment.Center) {
        when {
            status.tone() == MicTone.Warning -> Text("!", color = Ember.colors.panelSolid, fontSize = 13.sp, fontWeight = FontWeight.Bold)
            status == MicStatus.Muted || status == MicStatus.Deafened ->
                Icon(DxIcons.MicOff, contentDescription = null, tint = Ember.colors.panelSolid, modifier = Modifier.size(14.dp))
        }
    }
}

/**
 * `.dxf-mic-meter`: a green-to-red bar covered from the right by the unused part, cut into
 * thirty segments, with a marker at the level.
 */
@Composable
private fun Meter(level: Int, active: Boolean) {
    val colors = Ember.colors
    val label = t("Microphone level")
    val shown by animateFloatAsState(level / 100f, tween(100), label = "meter")
    val cover = colorMix(colors.text, 0.13f, colors.panel2, 0.87f)
    Canvas(
        Modifier
            .padding(top = 10.dp, bottom = 16.dp)
            .fillMaxWidth()
            .height(15.dp)
            .alpha(if (active) 1f else 0.5f)
            .semantics {
                contentDescription = label
                progressBarRangeInfo = ProgressBarRangeInfo(level.toFloat(), 0f..100f)
            },
    ) {
        val width = size.width
        drawRect(
            Brush.horizontalGradient(0f to Good, 0.7f to Good, 0.88f to Caution, 1f to Loud),
            size = size,
        )
        val covered = width * (1f - shown)
        drawRect(cover, topLeft = Offset(width - covered, 0f), size = Size(covered, size.height))
        val segment = width / 30f
        val gap = 3.dp.toPx()
        for (i in 1..30) {
            drawRect(colors.panel2, topLeft = Offset(i * segment - gap, 0f), size = Size(gap, size.height))
        }
        if (level > 0) {
            val marker = 3.dp.toPx()
            val reach = 4.dp.toPx()
            drawRect(colors.text, topLeft = Offset(width * shown - marker, -reach), size = Size(marker, size.height + reach * 2))
        }
    }
}

/** What to read, the sentence while it is still read aloud, and the time. */
@Composable
private fun Recording(elapsedMs: Long) {
    val colors = Ember.colors
    val at = calibrationElapsed(elapsedMs)
    Text(
        t(calibrationInstruction(at)),
        color = colors.text,
        fontSize = 13.sp,
        modifier = Modifier.padding(top = 8.dp).semantics { liveRegion = LiveRegionMode.Polite },
    )
    if (showsCalibrationText(at)) {
        val shape = RoundedCornerShape(4.dp)
        Text(
            t("I am testing my microphone. My voice should sound clear, complete, and without interruptions."),
            color = colors.text,
            fontSize = 14.sp,
            modifier = Modifier
                .padding(top = 12.dp, bottom = 8.dp)
                .fillMaxWidth()
                .border(1.dp, colors.border, shape)
                .padding(12.dp),
        )
    }
    val progress = t("Microphone adjustment progress")
    LinearProgressIndicator(
        progress = { at.toFloat() / CALIBRATION_MS },
        color = colors.accent,
        trackColor = colors.border,
        modifier = Modifier.padding(top = 8.dp).fillMaxWidth().semantics { contentDescription = progress },
    )
    Text("${at / 1000} / ${CALIBRATION_MS / 1000} s", color = colors.textDim, fontSize = 11.sp)
}

@Composable
private fun Recommendation(
    found: MicRecommendation,
    mode: MicTestMode,
    step: (MicTestStep) -> Unit,
    onApply: () -> Unit,
) {
    val colors = Ember.colors
    if (found.keepCurrent) {
        Text(
            t("No automatic adjustment reduced background noise while preserving speech. Your settings have not changed."),
            color = colors.text,
            fontSize = 12.sp,
            modifier = Modifier.padding(top = 8.dp).semantics { liveRegion = LiveRegionMode.Polite },
        )
    } else {
        Text(
            t("Recommended: {0} · volume {1}% · sensitivity {2}", t(found.profile.label()), found.volume.toString(), peakToDbLabel(found.threshold)),
            color = colors.text,
            fontSize = 12.sp,
            modifier = Modifier.padding(top = 8.dp),
        )
    }
    if (found.limitedGain) {
        Text(t("Your input is quiet. Moving the microphone closer can improve it further."), color = colors.textDim, fontSize = 11.sp, modifier = Modifier.padding(top = 4.dp))
    }
    if (found.backgroundNoise) {
        Text(
            t("Some background noise remains to preserve quiet words. Compare both samples before applying."),
            color = colors.textMuted,
            fontSize = 12.sp,
            modifier = Modifier.padding(top = 4.dp),
        )
    }
    ButtonRow {
        OutlineButton(t("Listen to current"), onClick = { step(listenPressed(mode, after = false)) }, pressed = mode == MicTestMode.Before)
        if (!found.keepCurrent) {
            OutlineButton(t("Listen to recommended"), onClick = { step(listenPressed(mode, after = true)) }, pressed = mode == MicTestMode.After)
        }
        OutlineButton(t("Repeat adjustment"), onClick = { step(adjustPressed()) })
        if (!found.keepCurrent) OutlineButton(t("Apply recommendation"), onClick = onApply)
    }
    val playing = mode == MicTestMode.Before || mode == MicTestMode.After
    if (playing || !found.keepCurrent) {
        Text(
            if (playing) t("Playing your sample. Tap the same button to stop.") else t("Compare both samples before applying. Listen for clear, steady speech."),
            color = colors.textDim,
            fontSize = 11.sp,
            modifier = Modifier.padding(top = 8.dp).semantics { liveRegion = LiveRegionMode.Polite },
        )
    }
}
