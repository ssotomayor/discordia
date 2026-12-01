package com.discordia.app.ui

import androidx.lifecycle.ViewModel
import androidx.lifecycle.ViewModelProvider.AndroidViewModelFactory.Companion.APPLICATION_KEY
import androidx.lifecycle.createSavedStateHandle
import androidx.lifecycle.viewModelScope
import androidx.lifecycle.viewmodel.initializer
import androidx.lifecycle.viewmodel.viewModelFactory
import com.discordia.app.DiscordiaApp
import com.discordia.app.core.Core
import com.discordia.app.i18n.Language
import com.discordia.app.ui.chat.ChatViewModel
import com.discordia.app.ui.identity.IdentitySetupViewModel
import kotlinx.coroutines.launch

/** The session-wide reads and commands; screens with state of their own have their own model. */
class AppViewModel(val core: Core) : ViewModel() {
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
    val error = core.error

    fun setLanguage(language: Language) = core.setLanguage(language)
    fun connect(serverKey: String) = core.connect(serverKey)
    fun joinByCode(code: String) = core.joinByCode(code)

    /** The join field takes a code or, as the desktop's URL field, an address. */
    fun join(typed: String) = if (joinsByAddress(typed)) core.connectAddress(typed.trim()) else core.joinByCode(typed)
    fun disconnect() = core.disconnect()
    fun dismissError() = core.dismissError()

    /** [picked] hears the channel the guild opened on, once the core has picked it. */
    fun selectGuild(guildId: String, picked: (String?) -> Unit) {
        viewModelScope.launch { picked(core.selectGuild(guildId)) }
    }
    fun selectChannel(channelId: String) = core.selectChannel(channelId)

    companion object {
        /** A scheme makes it an address; a code or a server name has none. */
        fun joinsByAddress(typed: String): Boolean = typed.trim().contains("://")

        val Factory = viewModelFactory {
            initializer { AppViewModel((this[APPLICATION_KEY] as DiscordiaApp).core) }
            initializer {
                IdentitySetupViewModel((this[APPLICATION_KEY] as DiscordiaApp).core, createSavedStateHandle())
            }
            initializer {
                val app = this[APPLICATION_KEY] as DiscordiaApp
                ChatViewModel(app.core, app.platform, createSavedStateHandle())
            }
        }
    }
}
