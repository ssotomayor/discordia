package com.discordia.app.ui

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.getValue
import androidx.compose.runtime.key
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalConfiguration
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import androidx.lifecycle.viewmodel.compose.viewModel
import com.discordia.app.i18n.Catalog
import com.discordia.app.i18n.I18n
import com.discordia.app.i18n.LocalI18n
import com.discordia.app.theme.DiscordiaTheme
import com.discordia.app.theme.Ember
import com.discordia.app.ui.chat.ImageViewer
import com.discordia.app.ui.chat.ImageViewerModel
import com.discordia.app.ui.home.HomeScreen
import com.discordia.app.ui.identity.IdentitySetupScreen
import com.discordia.app.ui.identity.IdentitySetupViewModel
import com.discordia.app.ui.settings.SettingsScreen
import com.discordia.app.ui.workspace.WorkspaceScreen

/** Which screen the core's state calls for: no key, setup; no session, home; else the workspace. */
@Composable
fun AppRoot(vm: AppViewModel, setup: IdentitySetupViewModel, catalog: Catalog?) {
    val viewer: ImageViewerModel = viewModel(factory = AppViewModel.Factory)
    val language by vm.language.collectAsStateWithLifecycle()
    val identity by vm.identity.collectAsStateWithLifecycle()
    val session by vm.session.collectAsStateWithLifecycle()
    val systemTag = LocalConfiguration.current.locales[0].toLanguageTag()
    val i18n = remember(catalog, language, systemTag) {
        catalog?.let { I18n(it, language.resolve(systemTag)) }
    }
    var settingsOpen by rememberSaveable { mutableStateOf(false) }

    DiscordiaTheme {
        Box(Modifier.fillMaxSize().background(Ember.colors.bg)) {
            if (i18n != null) {
                CompositionLocalProvider(LocalI18n provides i18n) {
                    val account = identity
                    val server = session
                    when {
                        account == null -> IdentitySetupScreen(setup, language, vm::setLanguage)
                        server == null -> key(account.pubkey) {
                            HomeScreen(vm, account, onOpenSettings = { settingsOpen = true })
                        }
                        else -> key(server.server.key) {
                            WorkspaceScreen(vm, server, onOpenSettings = { settingsOpen = true })
                        }
                    }
                    if (settingsOpen && account != null) {
                        SettingsScreen(language, vm::setLanguage, onClose = { settingsOpen = false })
                    }
                    ImageViewer(viewer)
                }
            }
        }
    }
}
