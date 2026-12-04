package com.discordia.app.ui.you

import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.selection.SelectionContainer
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.semantics.LiveRegionMode
import androidx.compose.ui.semantics.liveRegion
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.discordia.app.i18n.LocalI18n
import com.discordia.app.i18n.t
import com.discordia.app.theme.Ember
import com.discordia.app.theme.MonoFamily
import com.discordia.app.ui.components.ButtonTone
import com.discordia.app.ui.components.DxIcons
import com.discordia.app.ui.components.GroupedRow
import com.discordia.app.ui.components.SwitchRow
import com.discordia.app.ui.components.ToneButton
import com.discordia.app.ui.home.AccountViewModel
import com.discordia.app.ui.home.Backup
import com.discordia.app.ui.home.LinkButton
import com.discordia.app.ui.home.MIN_BACKUP_PASSWORD_CHARS
import com.discordia.app.ui.home.PasswordField
import com.discordia.app.ui.home.Reveal

private val Inset = Modifier.padding(start = 46.dp, end = 14.dp, bottom = 12.dp)

/** `RecoveryPhrase`: two presses to show, and it hides by itself after a minute (trap 23). */
@Composable
internal fun RecoveryPhrase(vm: AccountViewModel, hasPhrase: Boolean, connected: Boolean) {
    val colors = Ember.colors
    if (!hasPhrase || vm.phraseMissing) {
        GroupedRow(
            t("Recovery phrase"),
            icon = DxIcons.Key,
            subtitle = t("Imported from a private key, so there is no recovery phrase. Keep the key string itself."),
        )
        return
    }
    if (connected) {
        GroupedRow(
            t("Recovery phrase"),
            icon = DxIcons.Key,
            subtitle = t("Shown only while you are not connected to a server. Disconnect to see it."),
        )
        return
    }
    val reveal = vm.reveal.reveal
    Column {
        GroupedRow(
            t("Recovery phrase"),
            icon = DxIcons.Key,
            subtitle = if (reveal == Reveal.Hidden) t("Twelve words that restore this identity on any device.") else null,
        ) {
            when (reveal) {
                Reveal.Hidden -> LinkButton(t("Reveal"), onClick = vm::askReveal)
                Reveal.Confirming -> LinkButton(t("Cancel"), colors.textMuted, onClick = vm::cancelReveal)
                Reveal.Shown -> LinkButton(t("Hide"), onClick = vm::hidePhrase)
            }
        }
        when (reveal) {
            Reveal.Hidden -> Unit
            Reveal.Confirming -> Column(Inset, verticalArrangement = Arrangement.spacedBy(10.dp)) {
                Text(
                    t("Anyone who sees these words owns this identity, and any wallet that shares the phrase. Make sure nobody is looking or recording."),
                    color = colors.warn,
                    fontSize = 12.5.sp,
                    lineHeight = 18.sp,
                )
                ToneButton(t("Show the phrase"), vm::showPhrase, Modifier.fillMaxWidth())
            }
            Reveal.Shown -> Column(Inset, verticalArrangement = Arrangement.spacedBy(8.dp)) {
                val shape = RoundedCornerShape(12.dp)
                SelectionContainer {
                    Text(
                        vm.phrase.orEmpty(),
                        color = colors.text,
                        fontFamily = MonoFamily,
                        fontSize = 14.sp,
                        lineHeight = 22.sp,
                        modifier = Modifier
                            .fillMaxWidth()
                            .clip(shape)
                            .background(colors.bg2)
                            .border(1.dp, colors.edge, shape)
                            .padding(12.dp),
                    )
                }
                Text(t("Hides by itself after a minute."), color = colors.textDim, fontSize = 12.sp)
            }
        }
    }
}

/** `GoogleBackup`: the plain backup is one press; the switch is for whoever wants a password too. */
@Composable
internal fun GoogleBackup(vm: AccountViewModel, hasPhrase: Boolean) {
    val colors = Ember.colors
    val phase = vm.backup
    Column {
        GroupedRow(
            t("Google Drive backup"),
            icon = DxIcons.Cloud,
            subtitle = when (phase) {
                Backup.Idle -> t("Keep a copy in your Google Drive, in a folder only Discordia can see. Sign in with Google on another device to get it back.")
                else -> null
            },
        ) {
            if (phase == Backup.Idle || phase == Backup.Done) LinkButton(t("Back up"), onClick = vm::openBackupForm)
        }
        when (phase) {
            Backup.Idle -> Unit
            Backup.Form -> BackupForm(vm, hasPhrase)
            Backup.Working -> Row(Inset, verticalAlignment = androidx.compose.ui.Alignment.CenterVertically) {
                Text(
                    t("Finish signing in with Google…"),
                    color = colors.textMuted,
                    fontSize = 12.5.sp,
                    modifier = Modifier.weight(1f).semantics { liveRegion = LiveRegionMode.Polite },
                )
                LinkButton(t("Cancel"), colors.textMuted, onClick = vm::cancelBackup)
            }
            Backup.Done -> Text(
                t("Backed up to Google Drive."),
                color = colors.up,
                fontSize = 12.5.sp,
                modifier = Inset.semantics { liveRegion = LiveRegionMode.Polite },
            )
            is Backup.Failed -> Row(Inset, verticalAlignment = androidx.compose.ui.Alignment.CenterVertically) {
                Text(
                    LocalI18n.current.message(phase.message),
                    color = colors.danger,
                    fontSize = 12.5.sp,
                    lineHeight = 18.sp,
                    modifier = Modifier.weight(1f).semantics { liveRegion = LiveRegionMode.Assertive },
                )
                LinkButton(t("Try again"), onClick = vm::openBackupForm)
            }
        }
    }
}

@Composable
private fun BackupForm(vm: AccountViewModel, hasPhrase: Boolean) {
    val colors = Ember.colors
    val form = vm.backupForm
    Column(Modifier.padding(start = 14.dp, end = 14.dp, bottom = 12.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
        SwitchRow(
            t("Add extra password protection"),
            checked = form.protect,
            onCheckedChange = { vm.editBackup(form.copy(protect = it)) },
            modifier = Modifier.clip(RoundedCornerShape(12.dp)).background(colors.bg2),
        )
        if (form.protect) {
            PasswordField(form.password, t("Backup password")) { vm.editBackup(form.copy(password = it)) }
            PasswordField(form.confirm, t("Repeat the password")) { vm.editBackup(form.copy(confirm = it)) }
            if (form.tooShort) Text(t("At least {0} characters.", MIN_BACKUP_PASSWORD_CHARS.toString()), color = colors.danger, fontSize = 12.sp)
            if (form.mismatch) Text(t("The passwords don't match."), color = colors.danger, fontSize = 12.sp)
            Text(
                if (hasPhrase) {
                    t("You'll need this password to restore from Google. If you forget it, your recovery phrase still works.")
                } else {
                    t("You'll need this password to restore from Google. If you forget it, this backup can't be opened.")
                },
                color = colors.textDim,
                fontSize = 12.sp,
                lineHeight = 17.sp,
            )
        } else {
            Text(t("Without it, anyone who gets into this Google account can sign in as you."), color = colors.warn, fontSize = 12.sp, lineHeight = 17.sp)
        }
        Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            ToneButton(t("Cancel"), vm::cancelBackup, Modifier.weight(1f))
            ToneButton(t("Back up"), vm::backUp, Modifier.weight(1f), tone = ButtonTone.Soft, enabled = form.ready)
        }
    }
}
