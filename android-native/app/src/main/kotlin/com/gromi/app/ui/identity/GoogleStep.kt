package com.gromi.app.ui.identity

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.size
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.Icon
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.key
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.semantics.LiveRegionMode
import androidx.compose.ui.semantics.liveRegion
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.em
import androidx.compose.ui.unit.sp
import com.gromi.app.i18n.LocalI18n
import com.gromi.app.i18n.t
import com.gromi.app.model.BackupSummary
import com.gromi.app.model.Fingerprint
import com.gromi.app.theme.Gromi
import com.gromi.app.theme.MonoFamily
import com.gromi.app.ui.components.Avatar
import com.gromi.app.ui.components.DxIcons
import com.gromi.app.ui.components.GroupedList
import com.gromi.app.ui.components.GroupedRow
import com.gromi.app.ui.components.PrimaryButton
import com.gromi.app.ui.components.RowChevron

/** `GoogleSignIn`: the setup screen's way back in from a Drive backup. */
@Composable
internal fun GoogleStep(vm: IdentitySetupViewModel, error: String?) {
    val colors = Gromi.colors
    val i18n = LocalI18n.current
    val phase = vm.google
    val bottom: (@Composable () -> Unit)? = when (phase) {
        is GooglePhase.Failed -> {
            { PrimaryButton(t("Try again"), onClick = vm::fetchBackups) }
        }
        is GooglePhase.Unlock -> {
            { PrimaryButton(t("Unlock"), onClick = { vm.unlockBackup(phase.backup) }, enabled = vm.backupPassword.isNotEmpty()) }
        }
        else -> null
    }
    StepPage(t("Sign in with Google"), onBack = vm::cancelGoogle, bottom = bottom) {
        error?.let { ErrorBox(i18n.message(it)) }
        when (phase) {
            GooglePhase.Working -> Waiting(t("Finish signing in with Google…"))
            GooglePhase.Opening -> Waiting(t("Opening your identity…"))
            GooglePhase.Creating -> Waiting(t("No identity is saved in that Google account yet. Creating one and saving it there…"))
            is GooglePhase.Choosing -> {
                Note(t("Choose the identity to sign in with."))
                GroupedList(dividerInset = 62.dp) {
                    for (backup in phase.found) {
                        key(backup.pubkey) { BackupRow(backup) { vm.chooseBackup(backup) } }
                    }
                }
            }
            is GooglePhase.Unlock -> {
                Note(t("{0} is protected with a backup password.", phase.backup.displayName))
                SecretField(vm.backupPassword, t("Backup password"), onDone = { vm.unlockBackup(phase.backup) }) { vm.backupPassword = it }
                vm.unlockError?.let {
                    Text(
                        i18n.message(it),
                        color = colors.danger,
                        fontSize = 12.5.sp,
                        lineHeight = 18.sp,
                        modifier = Modifier.semantics { liveRegion = LiveRegionMode.Polite },
                    )
                }
            }
            is GooglePhase.Failed -> ErrorBox(i18n.message(phase.message))
        }
    }
}

@Composable
private fun Note(text: String) {
    Text(text, color = Gromi.colors.textMuted, fontSize = 14.sp, lineHeight = 21.sp)
}

@Composable
private fun Waiting(text: String) {
    val colors = Gromi.colors
    Row(
        Modifier.semantics { liveRegion = LiveRegionMode.Polite },
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(10.dp),
    ) {
        CircularProgressIndicator(Modifier.size(18.dp), color = colors.accentStrong, strokeWidth = 2.dp)
        Text(text, color = colors.textMuted, fontSize = 14.sp, lineHeight = 21.sp)
    }
}

@Composable
private fun BackupRow(backup: BackupSummary, onClick: () -> Unit) {
    val colors = Gromi.colors
    GroupedRow(
        backup.displayName,
        subtitle = "#" + Fingerprint.discriminator(backup.pubkey),
        minHeight = 60.dp,
        onClick = onClick,
        leading = { Avatar(null, backup.displayName, size = 36.dp, key = backup.pubkey, corner = 10.dp) },
    ) {
        if (backup.protected) {
            Icon(DxIcons.Lock, contentDescription = null, tint = colors.textDim, modifier = Modifier.size(14.dp))
            Text(
                t("password").uppercase(),
                color = colors.textDim,
                fontFamily = MonoFamily,
                fontWeight = FontWeight.Medium,
                fontSize = 9.5.sp,
                letterSpacing = 0.08.em,
                maxLines = 1,
            )
        }
        RowChevron()
    }
}
