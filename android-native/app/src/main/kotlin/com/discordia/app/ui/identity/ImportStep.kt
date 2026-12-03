package com.discordia.app.ui.identity

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import com.discordia.app.i18n.LocalI18n
import com.discordia.app.i18n.t
import com.discordia.app.theme.Ember
import com.discordia.app.theme.MonoFamily
import com.discordia.app.ui.components.DxTextField
import com.discordia.app.ui.components.PrimaryButton
import com.discordia.app.ui.components.SectionLabel

/** A key brought from another app as its own text, which has no phrase behind it. */
@Composable
internal fun ImportStep(vm: IdentitySetupViewModel, error: String?) {
    val colors = Ember.colors
    val busy by vm.busy.collectAsStateWithLifecycle()
    StepPage(
        t("Import a private key"),
        onBack = vm::back,
        bottom = {
            PrimaryButton(
                t("Import key"),
                onClick = vm::importKey,
                enabled = !busy && vm.displayName.isNotBlank() && vm.privateKey.isNotBlank(),
            )
        },
    ) {
        error?.let { ErrorBox(LocalI18n.current.message(it)) }
        Column(verticalArrangement = Arrangement.spacedBy(6.dp)) {
            SectionLabel(t("Private key"))
            DxTextField(
                vm.privateKey,
                { vm.privateKey = it },
                placeholder = t("nsec1… or 64-char hex"),
                singleLine = false,
                minLines = 3,
                fontFamily = MonoFamily,
                fontSize = 12.5f,
                keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Password),
            )
            Text(t("Starts with nsec1, or is 64 letters and digits."), color = colors.textDim, fontSize = 12.sp, lineHeight = 17.sp)
        }
        NameField(vm, placeholder = t("your-handle"))
        WarningBox(t("A key brought in this way has no recovery words. Keep the key itself somewhere safe if you want to restore it later."))
    }
}
