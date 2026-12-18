package com.gromi.app.ui.settings

import androidx.compose.animation.core.LinearEasing
import androidx.compose.animation.core.RepeatMode
import androidx.compose.animation.core.animateFloat
import androidx.compose.animation.core.infiniteRepeatable
import androidx.compose.animation.core.rememberInfiniteTransition
import androidx.compose.animation.core.tween
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.WindowInsetsSides
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.only
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.safeDrawing
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.windowInsetsPadding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Icon
import androidx.compose.material3.LinearProgressIndicator
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.rotate
import androidx.compose.ui.semantics.LiveRegionMode
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.liveRegion
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.gromi.app.i18n.LocalI18n
import com.gromi.app.i18n.t
import com.gromi.app.model.UpdateCheck
import com.gromi.app.model.UpdatePhase
import com.gromi.app.model.UpdateState
import com.gromi.app.nav.BackEntry
import com.gromi.app.nav.BackPriority
import com.gromi.app.theme.Gromi
import com.gromi.app.theme.colorMix
import com.gromi.app.ui.components.Disclosure
import com.gromi.app.ui.components.DxIcons
import com.gromi.app.ui.components.GromiMark
import com.gromi.app.ui.components.IconAction
import com.gromi.app.ui.components.MarkKind
import com.gromi.app.ui.components.ModalCard
import java.text.SimpleDateFormat
import java.util.Date
import java.util.Locale

/** What the update card's buttons do; the core does the work. */
class UpdateCommands(
    val check: () -> Unit,
    val download: () -> Unit,
    val cancel: () -> Unit,
    val install: () -> Unit,
    val openNotes: (String) -> Unit,
)

/** `UpdateStatusIcon`: a filled circle, red for an error, turning while busy. */
@Composable
private fun StatusIcon(icon: UpdateIcon, size: Dp) {
    val colors = Gromi.colors
    val vector = when (icon) {
        UpdateIcon.Available -> DxIcons.UpdateAvailable
        UpdateIcon.Busy -> DxIcons.UpdateBusy
        UpdateIcon.Success -> DxIcons.UpdateSuccess
        UpdateIcon.Error -> DxIcons.UpdateError
        UpdateIcon.Local -> DxIcons.UpdateLocal
    }
    val turn = if (icon == UpdateIcon.Busy) {
        val spin = rememberInfiniteTransition(label = "update")
        spin.animateFloat(0f, 360f, infiniteRepeatable(tween(2_000, easing = LinearEasing), RepeatMode.Restart), label = "spin").value
    } else {
        0f
    }
    Box(
        Modifier.size(size).clip(CircleShape).background(if (icon == UpdateIcon.Error) colors.danger else colors.accent),
        contentAlignment = Alignment.Center,
    ) {
        Icon(vector, contentDescription = null, tint = colors.onAccent, modifier = Modifier.size(size * 0.54f).rotate(turn))
    }
}

/** `UpdatePanel`: the App tab's Updates, and the pre-sign-in dialog's body. */
@Composable
fun UpdatesPanel(state: UpdateState, commands: UpdateCommands) {
    val colors = Gromi.colors
    val i18n = LocalI18n.current
    val actions = updateActions(state)
    GromiMark(MarkKind.Lockup, Modifier.padding(bottom = 18.dp).height(96.dp))
    SettingsHeading(t("Updates"))
    val shape = RoundedCornerShape(12.dp)
    Column(
        Modifier
            .padding(top = 20.dp)
            .fillMaxWidth()
            .clip(shape)
            .background(colors.panel2)
            .border(1.dp, colors.border, shape)
            .padding(16.dp),
    ) {
        Row(
            Modifier.padding(bottom = 18.dp).semantics(mergeDescendants = true) { liveRegion = LiveRegionMode.Polite },
            horizontalArrangement = Arrangement.spacedBy(16.dp),
        ) {
            StatusIcon(updateIcon(state), 48.dp)
            Column(Modifier.weight(1f)) {
                Text(t(updateTitle(state)), color = colors.text, fontSize = 18.sp, fontWeight = FontWeight.SemiBold, modifier = Modifier.padding(bottom = 4.dp))
                Text(t(updateDetail(state)), color = colors.textMuted, fontSize = 13.sp, lineHeight = 21.sp)
            }
        }
        Column(Modifier.padding(bottom = 12.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
            VersionChip(t("Installed version: {0}", com.gromi.app.BuildConfig.VERSION_NAME))
            state.availableVersion?.let { VersionChip(t("Available version: {0}", it)) }
        }
        if (state.phase == UpdatePhase.Downloading) Progress(state)
        state.phaseError?.takeIf { state.phase == UpdatePhase.Failed }?.let { ErrorLine(i18n.message(it)) }
        state.installError?.let { ErrorLine(i18n.message(it)) }
        if (state.offered) {
            ButtonRow {
                when (actions.primary) {
                    UpdatePrimary.Install -> FilledButton(t("Install update"), commands.install, enabled = actions.primaryEnabled)
                    UpdatePrimary.Download -> FilledButton(t("Download update"), commands.download, enabled = actions.primaryEnabled)
                    null -> Unit
                }
                if (actions.cancel) OutlineButton(t("Cancel download"), commands.cancel)
                state.releaseUrl?.let { url -> OutlineButton(t("View release notes"), { commands.openNotes(url) }) }
            }
        }
        if (actions.callNote) {
            Text(t("Finish your call before installing. The download is ready."), color = colors.textMuted, fontSize = 13.sp, modifier = Modifier.padding(top = 12.dp))
        }
        if (state.check == UpdateCheck.Failed) {
            ErrorLine(t("Could not check for updates. Try again."))
            Disclosure(summary = { Text(t("Details"), color = colors.textMuted, fontSize = 13.sp) }) {
                Text(i18n.message(state.checkError.orEmpty()), color = colors.textMuted, fontSize = 12.sp)
            }
        }
        Box(Modifier.padding(top = 20.dp).fillMaxWidth().height(1.dp).background(colors.border))
        Column(Modifier.padding(top = 18.dp), verticalArrangement = Arrangement.spacedBy(12.dp)) {
            val checked = state.lastChecked?.let { SimpleDateFormat("yyyy-MM-dd · HH:mm", Locale.ROOT).format(Date(it)) }
            Text(if (checked != null) t("Last checked: {0}", checked) else t("No checks yet"), color = colors.textMuted, fontSize = 12.sp)
            OutlineButton(
                if (state.check == UpdateCheck.Searching) t("Checking for updates…") else t("Check for updates"),
                commands.check,
                Modifier.fillMaxWidth(),
                enabled = actions.checkEnabled,
            )
        }
    }
}

@Composable
private fun VersionChip(text: String) {
    val colors = Gromi.colors
    val shape = RoundedCornerShape(6.dp)
    Text(
        text,
        color = colors.textMuted,
        fontSize = 12.sp,
        modifier = Modifier.clip(shape).background(colors.bg).border(1.dp, colors.border, shape).padding(horizontal = 9.dp, vertical = 5.dp),
    )
}

@Composable
private fun ErrorLine(text: String) {
    Text(
        text,
        color = Gromi.colors.danger,
        fontSize = 13.sp,
        modifier = Modifier.padding(top = 8.dp).semantics { liveRegion = LiveRegionMode.Assertive },
    )
}

@Composable
private fun Progress(state: UpdateState) {
    val colors = Gromi.colors
    val label = t("Update download progress")
    val percent = downloadPercent(state)
    val bar = Modifier.padding(top = 4.dp).fillMaxWidth().height(12.dp).semantics { contentDescription = label }
    if (percent != null) {
        LinearProgressIndicator(progress = { percent / 100f }, color = colors.accentStrong, trackColor = colors.border, modifier = bar)
        Text("$percent% · ${mib(state.downloaded)} / ${mib(state.total ?: 0L)}", color = colors.textMuted, fontSize = 13.sp, modifier = Modifier.padding(top = 6.dp))
    } else {
        LinearProgressIndicator(color = colors.accentStrong, trackColor = colors.border, modifier = bar)
        Text(t("{0} downloaded", mib(state.downloaded)), color = colors.textMuted, fontSize = 13.sp, modifier = Modifier.padding(top = 6.dp))
    }
}

/**
 * `UpdateBanner` at phone width: the heading only, View update and dismiss, in an accent-tinted card
 * above the screen it pushes down.
 */
@Composable
fun UpdateBanner(state: UpdateState, onView: () -> Unit, onDismiss: () -> Unit) {
    val title = bannerTitle(state) ?: return
    val colors = Gromi.colors
    val shape = RoundedCornerShape(12.dp)
    Row(
        Modifier
            .windowInsetsPadding(WindowInsets.safeDrawing.only(WindowInsetsSides.Top + WindowInsetsSides.Horizontal))
            .padding(start = 8.dp, end = 8.dp, top = 6.dp)
            .fillMaxWidth()
            .clip(shape)
            .background(colorMix(colors.accent, 0.12f, colors.panelSolid, 0.88f))
            .border(1.dp, colors.accent, shape)
            .padding(12.dp)
            .semantics(mergeDescendants = false) { liveRegion = LiveRegionMode.Polite },
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(10.dp),
    ) {
        StatusIcon(UpdateIcon.Available, 34.dp)
        Text(t(title), color = colors.text, fontSize = 14.sp, fontWeight = FontWeight.Bold, modifier = Modifier.weight(1f))
        FilledButton(t("View update"), onView)
        IconAction(DxIcons.Close, t("Dismiss update notice"), onDismiss, tint = colors.textMuted)
    }
}

/** `app.rs`'s update dialog before sign-in: the same panel over a scrim. */
@Composable
fun UpdateDialog(state: UpdateState, commands: UpdateCommands, onClose: () -> Unit) {
    BackEntry(BackPriority.SETTINGS, onBack = onClose)
    ModalCard(onDismiss = onClose, maxWidth = 840.dp) {
        Row(Modifier.fillMaxWidth().padding(start = 16.dp, end = 4.dp), horizontalArrangement = Arrangement.End) {
            IconAction(DxIcons.Close, t("Close"), onClose, tint = Gromi.colors.textMuted)
        }
        Column(Modifier.verticalScroll(rememberScrollState()).padding(start = 20.dp, end = 20.dp, bottom = 20.dp)) {
            UpdatesPanel(state, commands)
        }
    }
}
