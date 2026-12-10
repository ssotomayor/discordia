package com.discordia.app.ui

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.WindowInsetsSides
import androidx.compose.foundation.layout.consumeWindowInsets
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.only
import androidx.compose.foundation.layout.safeDrawing
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.key
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalConfiguration
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import androidx.lifecycle.viewmodel.compose.viewModel
import com.discordia.app.i18n.Catalog
import com.discordia.app.i18n.I18n
import com.discordia.app.i18n.LocalI18n
import com.discordia.app.theme.DiscordiaTheme
import com.discordia.app.theme.Ember
import com.discordia.app.theme.ShellColors
import com.discordia.app.theme.UiSizes
import com.discordia.app.ui.agents.AgentsSheet
import com.discordia.app.ui.agents.AgentsViewModel
import com.discordia.app.ui.chat.ImageViewer
import com.discordia.app.ui.chat.ImageViewerModel
import com.discordia.app.ui.chat.ViewerTarget
import com.discordia.app.ui.components.AppBackground
import com.discordia.app.ui.components.PATTERNS
import com.discordia.app.ui.identity.IdentitySetupScreen
import com.discordia.app.ui.identity.IdentitySetupViewModel
import com.discordia.app.ui.settings.SettingsScreen
import com.discordia.app.ui.settings.SettingsTab
import com.discordia.app.ui.settings.SettingsViewModel
import com.discordia.app.ui.settings.UpdateBanner
import com.discordia.app.ui.settings.UpdateCommands
import com.discordia.app.ui.settings.UpdateDialog
import com.discordia.app.ui.settings.bannerTitle
import com.discordia.app.ui.shell.AppShell
import com.discordia.app.ui.tools.ToolDialogs
import com.discordia.app.ui.tools.ToolsViewModel

/**
 * Which screen the core's state calls for: no key, setup; else the shell, with or without a session.
 * The person's theme, accent and background wrap all of them; the update banner sits above.
 */
@OptIn(ExperimentalLayoutApi::class)
@Composable
fun AppRoot(vm: AppViewModel, setup: IdentitySetupViewModel, catalog: Catalog?) {
    val viewer: ImageViewerModel = viewModel(factory = AppViewModel.Factory)
    val settings: SettingsViewModel = viewModel(factory = AppViewModel.Factory)
    val tools: ToolsViewModel = viewModel(factory = AppViewModel.Factory)
    val agents: AgentsViewModel = viewModel(factory = AppViewModel.Factory)
    val language by vm.language.collectAsStateWithLifecycle()
    val identity by vm.identity.collectAsStateWithLifecycle()
    val identityRestored by vm.core.identityRestored.collectAsStateWithLifecycle()
    val session by vm.session.collectAsStateWithLifecycle()
    val appearance by vm.core.appearance.collectAsStateWithLifecycle()
    val updates by vm.core.updates.collectAsStateWithLifecycle()
    val systemTag = LocalConfiguration.current.locales[0].toLanguageTag()
    val i18n = remember(catalog, language, systemTag) {
        catalog?.let { I18n(it, language.resolve(systemTag)) }
    }
    var settingsOpen by rememberSaveable { mutableStateOf(false) }
    var updateDialog by rememberSaveable { mutableStateOf(false) }
    val core = vm.core
    val commands = remember(core) {
        UpdateCommands(core::checkForUpdate, core::downloadUpdate, core::cancelUpdateDownload, core::installUpdate, vm.platform::openExternal)
    }

    DiscordiaTheme(
        themeId = appearance.theme,
        accent = appearance.accent,
        textPercent = appearance.textSizePercent,
        sizes = UiSizes(appearance.emojiSizePercent, appearance.reactionSizePercent),
    ) {
        val root = Ember.colors
        Box(Modifier.fillMaxSize().background(root.bg)) {
            AppBackground(appearance, root)
            if (i18n != null) {
                CompositionLocalProvider(LocalI18n provides i18n) {
                    ShellColors(pattern = appearance.pattern in PATTERNS, picture = appearance.background != null) {
                        val account = identity
                        val server = session
                        val banner = bannerTitle(updates) != null
                        Column(Modifier.fillMaxSize()) {
                            fun viewUpdate() {
                                if (account == null) {
                                    updateDialog = true
                                    return
                                }
                                settings.showTab(SettingsTab.Updates)
                                settingsOpen = true
                            }
                            UpdateBanner(updates, onView = ::viewUpdate, onDismiss = core::dismissUpdate)
                            // The banner already stands clear of the status bar, so the screen under it need not.
                            val below = if (banner) Modifier.consumeWindowInsets(WindowInsets.safeDrawing.only(WindowInsetsSides.Top)) else Modifier
                            Box(Modifier.fillMaxWidth().weight(1f).then(below)) {
                                when {
                                    !identityRestored -> Box(Modifier.fillMaxSize(), contentAlignment = Alignment.Center) {
                                        CircularProgressIndicator()
                                    }
                                    account == null -> IdentitySetupScreen(setup, language, vm::setLanguage)
                                    else -> key(account.pubkey) {
                                        AppShell(vm, account, server, onOpenSettings = { settingsOpen = true })
                                    }
                                }
                            }
                        }
                        ToolDialogs(tools) { viewer.open(ViewerTarget.Media(it)) }
                        if (agents.open) {
                            if (account != null) AgentsSheet(agents) else LaunchedEffect(Unit) { agents.close() }
                        }
                        if (settingsOpen && account != null) {
                            SettingsScreen(settings, language, vm::setLanguage, commands, onClose = { settingsOpen = false })
                        }
                        if (updateDialog && account == null) {
                            UpdateDialog(updates, commands, onClose = { updateDialog = false })
                        }
                        ImageViewer(viewer)
                    }
                }
            }
        }
    }
}
