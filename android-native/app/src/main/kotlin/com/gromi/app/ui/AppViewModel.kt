package com.gromi.app.ui

import androidx.lifecycle.ViewModel
import androidx.lifecycle.ViewModelProvider.AndroidViewModelFactory.Companion.APPLICATION_KEY
import androidx.lifecycle.createSavedStateHandle
import androidx.lifecycle.viewModelScope
import androidx.lifecycle.viewmodel.initializer
import androidx.lifecycle.viewmodel.viewModelFactory
import com.gromi.app.GromiApp
import com.gromi.app.core.Core
import com.gromi.app.core.Platform
import com.gromi.app.i18n.Language
import com.gromi.app.ui.agents.AgentsViewModel
import com.gromi.app.ui.apps.IntegrationsViewModel
import com.gromi.app.ui.appearance.AppearanceViewModel
import com.gromi.app.ui.call.CallViewModel
import com.gromi.app.ui.chat.ChatViewModel
import com.gromi.app.ui.chat.ImageViewerModel
import com.gromi.app.ui.guild.GuildSettingsViewModel
import com.gromi.app.ui.home.AccountViewModel
import com.gromi.app.ui.home.HomeViewModel
import com.gromi.app.ui.identity.IdentitySetupViewModel
import com.gromi.app.ui.profile.ProfileViewModel
import com.gromi.app.ui.server.ServerSettingsViewModel
import com.gromi.app.ui.settings.SettingsViewModel
import com.gromi.app.ui.shell.ShellViewModel
import com.gromi.app.ui.tools.ToolsViewModel
import com.gromi.app.ui.voice.VoiceViewModel
import com.gromi.app.ui.workspace.WorkspaceViewModel
import kotlinx.coroutines.launch

/** The session-wide reads and commands; screens with state of their own have their own model. */
class AppViewModel(val core: Core, val platform: Platform) : ViewModel() {
    val language = core.language
    val identity = core.activeIdentity
    val session = core.session
    val connection = core.connection
    val relays = core.relays
    val knownServers = core.knownServers
    val guilds = core.guilds
    val channels = core.channels
    val members = core.members
    val selection = core.selection

    fun setLanguage(language: Language) = core.setLanguage(language)
    fun connect(serverKey: String) = core.connect(serverKey)
    fun disconnect() = core.disconnect()

    /** [picked] hears the channel the guild opened on, once the core has picked it. */
    fun selectGuild(guildId: String, picked: (String?) -> Unit) {
        viewModelScope.launch { picked(core.selectGuild(guildId)) }
    }
    fun selectChannel(channelId: String) = core.selectChannel(channelId)

    companion object {
        val Factory = viewModelFactory {
            initializer {
                val app = this[APPLICATION_KEY] as GromiApp
                AppViewModel(app.core, app.platform)
            }
            initializer {
                IdentitySetupViewModel((this[APPLICATION_KEY] as GromiApp).core, createSavedStateHandle())
            }
            initializer {
                val app = this[APPLICATION_KEY] as GromiApp
                ChatViewModel(app.core, app.platform, createSavedStateHandle())
            }
            initializer {
                val app = this[APPLICATION_KEY] as GromiApp
                WorkspaceViewModel(app.core, app.platform, createSavedStateHandle())
            }
            initializer { ImageViewerModel(createSavedStateHandle()) }
            initializer { ShellViewModel(createSavedStateHandle()) }
            initializer {
                val app = this[APPLICATION_KEY] as GromiApp
                HomeViewModel(app.core, app.platform, createSavedStateHandle())
            }
            initializer { AccountViewModel((this[APPLICATION_KEY] as GromiApp).core) }
            initializer {
                val app = this[APPLICATION_KEY] as GromiApp
                CallViewModel(app.core, app.platform)
            }
            initializer {
                val app = this[APPLICATION_KEY] as GromiApp
                SettingsViewModel(app.core, app.platform, createSavedStateHandle())
            }
            initializer {
                val app = this[APPLICATION_KEY] as GromiApp
                AppearanceViewModel(app.core, app.platform, createSavedStateHandle())
            }
            initializer {
                val app = this[APPLICATION_KEY] as GromiApp
                ProfileViewModel(app.core, app.platform, createSavedStateHandle())
            }
            initializer {
                val app = this[APPLICATION_KEY] as GromiApp
                VoiceViewModel(app.core, app.platform, createSavedStateHandle())
            }
            initializer {
                val app = this[APPLICATION_KEY] as GromiApp
                ToolsViewModel(app.core, app.platform, createSavedStateHandle())
            }
            initializer {
                val app = this[APPLICATION_KEY] as GromiApp
                GuildSettingsViewModel(app.core, app.platform, createSavedStateHandle())
            }
            initializer { IntegrationsViewModel((this[APPLICATION_KEY] as GromiApp).core, createSavedStateHandle()) }
            initializer {
                val app = this[APPLICATION_KEY] as GromiApp
                AgentsViewModel(app.core, app.platform, createSavedStateHandle())
            }
            initializer { ServerSettingsViewModel((this[APPLICATION_KEY] as GromiApp).core, createSavedStateHandle()) }
        }
    }
}
