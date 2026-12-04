package com.discordia.app.ui.identity

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.safeDrawing
import androidx.compose.foundation.layout.windowInsetsPadding
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.key
import androidx.compose.ui.Modifier
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import com.discordia.app.i18n.Language
import com.discordia.app.theme.Ember

@Composable
fun IdentitySetupScreen(vm: IdentitySetupViewModel, language: Language, onLanguage: (Language) -> Unit) {
    val colors = Ember.colors
    val step by vm.step.collectAsStateWithLifecycle()
    val error by vm.error.collectAsStateWithLifecycle()
    Box(
        Modifier
            .fillMaxSize()
            .background(colors.bg)
            .windowInsetsPadding(WindowInsets.safeDrawing),
    ) {
        key(step) {
            when (step) {
                SetupStep.Choose -> ChooseStep(vm, error, language, onLanguage)
                SetupStep.Create -> CreateStep(vm, error)
                SetupStep.RestorePhrase -> RestoreStep(vm, error)
                SetupStep.ImportKey -> ImportStep(vm, error)
                SetupStep.Google -> GoogleStep(vm, error)
            }
        }
    }
}
