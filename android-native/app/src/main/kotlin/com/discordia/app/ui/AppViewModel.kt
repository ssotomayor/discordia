package com.discordia.app.ui

import androidx.lifecycle.ViewModel
import androidx.lifecycle.ViewModelProvider.AndroidViewModelFactory.Companion.APPLICATION_KEY
import androidx.lifecycle.createSavedStateHandle
import androidx.lifecycle.viewModelScope
import androidx.lifecycle.viewmodel.initializer
import androidx.lifecycle.viewmodel.viewModelFactory
import com.discordia.app.DiscordiaApp
import com.discordia.app.core.Core
import com.discordia.app.core.Platform
import com.discordia.app.i18n.Language
import com.discordia.app.ui.agents.AgentsViewModel
import com.discordia.app.ui.apps.IntegrationsViewModel
import com.discordia.app.ui.appearance.AppearanceViewModel
import com.discordia.app.ui.call.CallViewModel
import com.discordia.app.ui.chat.ChatViewModel
import com.discordia.app.ui.chat.ImageViewerModel
import com.discordia.app.ui.guild.GuildSettingsViewModel
import com.discordia.app.ui.home.AccountViewModel
import com.discordia.app.ui.home.HomeViewModel
import com.discordia.app.ui.identity.IdentitySetupViewModel
import com.discordia.app.ui.profile.ProfileViewModel
import com.discordia.app.ui.server.ServerSettingsViewModel
import com.discordia.app.ui.settings.SettingsViewModel
import com.discordia.app.ui.shell.ShellViewModel
import com.discordia.app.ui.tools.ToolsViewModel
import com.discordia.app.ui.voice.VoiceViewModel
import com.discordia.app.ui.workspace.WorkspaceViewModel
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
                val app = this[APPLICATION_KEY] as DiscordiaApp
                AppViewModel(app.core, app.platform)
            }
            initializer {
                IdentitySetupViewModel((this[APPLICATION_KEY] as DiscordiaApp).core, createSavedStateHandle())
            }
            initializer {
                val app = this[APPLICATION_KEY] as DiscordiaApp
                ChatViewModel(app.core, app.platform, createSavedStateHandle())
            }
            initializer {
                val app = this[APPLICATION_KEY] as DiscordiaApp
                WorkspaceViewModel(app.core, app.platform, createSavedStateHandle())
            }
            initializer { ImageViewerModel(createSavedStateHandle()) }
            initializer { ShellViewModel(createSavedStateHandle()) }
            initializer {
                val app = this[APPLICATION_KEY] as DiscordiaApp
                HomeViewModel(app.core, app.platform, createSavedStateHandle())
            }
            initializer { AccountViewModel((this[APPLICATION_KEY] as DiscordiaApp).core) }
            initializer {
                val app = this[APPLICATION_KEY] as DiscordiaApp
                CallViewModel(app.core, app.platform)
            }
            initializer {
                val app = this[APPLICATION_KEY] as DiscordiaApp
                SettingsViewModel(app.core, app.platform, createSavedStateHandle())
            }
            initializer {
                val app = this[APPLICATION_KEY] as DiscordiaApp
                AppearanceViewModel(app.core, app.platform, createSavedStateHandle())
            }
            initializer {
                val app = this[APPLICATION_KEY] as DiscordiaApp
                ProfileViewModel(app.core, app.platform, createSavedStateHandle())
            }
            initializer {
                val app = this[APPLICATION_KEY] as DiscordiaApp
                VoiceViewModel(app.core, app.platform, createSavedStateHandle())
            }
            initializer {
                val app = this[APPLICATION_KEY] as DiscordiaApp
                ToolsViewModel(app.core, app.platform, createSavedStateHandle())
            }
            initializer {
                val app = this[APPLICATION_KEY] as DiscordiaApp
                GuildSettingsViewModel(app.core, app.platform, createSavedStateHandle())
            }
            initializer { IntegrationsViewModel((this[APPLICATION_KEY] as DiscordiaApp).core, createSavedStateHandle()) }
            initializer {
                val app = this[APPLICATION_KEY] as DiscordiaApp
                AgentsViewModel(app.core, app.platform, createSavedStateHandle())
            }
            initializer { ServerSettingsViewModel((this[APPLICATION_KEY] as DiscordiaApp).core, createSavedStateHandle()) }
        }
    }
}
