package com.discordia.app.ui.workspace

import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.compose.ui.geometry.Offset
import androidx.lifecycle.SavedStateHandle
import androidx.lifecycle.ViewModel
import androidx.lifecycle.viewModelScope
import com.discordia.app.core.Core
import com.discordia.app.core.Platform
import com.discordia.app.model.GuildTab
import kotlinx.coroutines.launch

/** A menu or dialog over the whole workspace: mounted at its root, never inside a page (trap 22). */
sealed interface Overlay {
    /** [at] is where the long press landed, in root coordinates. */
    data class ChannelMenu(val channelId: String, val at: Offset, val mode: Mode) : Overlay {
        enum class Mode { Menu, Edit, ConfirmDelete }
    }

    data class MemberMenu(val pubkey: String, val at: Offset, val mode: Mode) : Overlay {
        enum class Mode { Menu, Kick, Ban, AdjustXp }
    }

    /** The guild sheet and its confirm steps. */
    data class GuildMenu(val guildId: String, val mode: Mode) : Overlay {
        enum class Mode { Menu, Delete, Leave, Transfer }
    }

    /** The server chip's menu. */
    data object ServerMenu : Overlay

    /** The guild sheet's New channel. */
    data class NewChannel(val guildId: String) : Overlay

    data class ChannelAccess(val channelId: String) : Overlay

    /** `DmMenuPopover`, at a conversation's long press. */
    data class DmMenu(val channelId: String, val at: Offset) : Overlay

    /** `VoiceMenuPopover` on someone in a call. */
    data class VoiceMenu(val pubkey: String, val at: Offset) : Overlay

    /** The diagnostics a tap on someone's signal bars shows. */
    data class VoiceDiagnostics(val pubkey: String, val at: Offset) : Overlay

    data class VoiceInvite(val channelId: String) : Overlay

    /** [channelId] is the call the camera button was pressed in; another call starts nothing. */
    data class CameraSetup(val channelId: String) : Overlay

    /** `GuildDialog::Invite`. */
    data class Invite(val guildId: String) : Overlay

    /** `GuildDialog::AddGuild`, from the rail's dashed tile. */
    data object AddGuild : Overlay

    /** `AddServerDialog`, from the rail's Add server tile. */
    data object AddServer : Overlay

    /** Guild settings on its index, or on one page: the soundboard's Add sounds, a chat's Files & retention. */
    data class Settings(val guildId: String, val openOn: GuildTab?) : Overlay

    /** `GuildDialog::Accent`. */
    data class Accent(val guildId: String) : Overlay

    /** `GuildDialog::Integrations`, from the guild menu. */
    data class Integrations(val guildId: String) : Overlay
}

/** The pages' reads and commands, and which overlay is up, kept across process death. */
class WorkspaceViewModel(
    val core: Core,
    private val platform: Platform,
    private val saved: SavedStateHandle,
) : ViewModel() {

    var overlay by mutableStateOf(restore())
        private set

    fun show(next: Overlay?) {
        overlay = next
        saved[OVERLAY] = next?.let { encode(it) }
    }

    fun copy(text: String) = platform.copyText(text)

    /** Out of the dialog's scope: Apply closes it before the core has answered. */
    fun setGuildAccent(guildId: String, hex: String?) {
        viewModelScope.launch { core.setGuildAccent(guildId, hex) }
    }

    private fun restore(): Overlay? = saved.get<ArrayList<String>>(OVERLAY)?.let { decode(it) }

    private companion object {
        const val OVERLAY = "overlay"

        fun encode(overlay: Overlay): ArrayList<String> = when (overlay) {
            is Overlay.ChannelMenu -> arrayListOf("channel", overlay.channelId, overlay.at.x.toString(), overlay.at.y.toString(), overlay.mode.name)
            is Overlay.MemberMenu -> arrayListOf("member", overlay.pubkey, overlay.at.x.toString(), overlay.at.y.toString(), overlay.mode.name)
            is Overlay.GuildMenu -> arrayListOf("guild", overlay.guildId, overlay.mode.name)
            Overlay.ServerMenu -> arrayListOf("serverMenu", "")
            is Overlay.NewChannel -> arrayListOf("newChannel", overlay.guildId)
            is Overlay.ChannelAccess -> arrayListOf("access", overlay.channelId)
            is Overlay.DmMenu -> arrayListOf("dm", overlay.channelId, overlay.at.x.toString(), overlay.at.y.toString(), "")
            is Overlay.VoiceMenu -> arrayListOf("voice", overlay.pubkey, overlay.at.x.toString(), overlay.at.y.toString(), "")
            is Overlay.VoiceDiagnostics -> arrayListOf("signal", overlay.pubkey, overlay.at.x.toString(), overlay.at.y.toString(), "")
            is Overlay.VoiceInvite -> arrayListOf("invite", overlay.channelId)
            is Overlay.CameraSetup -> arrayListOf("camera", overlay.channelId)
            is Overlay.Invite -> arrayListOf("guildInvite", overlay.guildId)
            Overlay.AddGuild -> arrayListOf("addGuild", "")
            Overlay.AddServer -> arrayListOf("addServer", "")
            is Overlay.Settings -> arrayListOf("settings", overlay.guildId, overlay.openOn?.name.orEmpty())
            is Overlay.Accent -> arrayListOf("accent", overlay.guildId)
            is Overlay.Integrations -> arrayListOf("integrations", overlay.guildId)
        }

        fun decode(parts: List<String>): Overlay? {
            val id = parts.getOrNull(1) ?: return null
            when (parts[0]) {
                "access" -> return Overlay.ChannelAccess(id)
                "invite" -> return Overlay.VoiceInvite(id)
                "camera" -> return Overlay.CameraSetup(id)
                "guildInvite" -> return Overlay.Invite(id)
                "addGuild" -> return Overlay.AddGuild
                "addServer" -> return Overlay.AddServer
                "serverMenu" -> return Overlay.ServerMenu
                "newChannel" -> return Overlay.NewChannel(id)
                "guild" -> return Overlay.GuildMenu.Mode.entries.firstOrNull { it.name == parts.getOrNull(2) }?.let { Overlay.GuildMenu(id, it) }
                "accent" -> return Overlay.Accent(id)
                "integrations" -> return Overlay.Integrations(id)
                "settings" -> return Overlay.Settings(id, GuildTab.entries.firstOrNull { it.name == parts.getOrNull(2) })
            }
            val x = parts.getOrNull(2)?.toFloatOrNull() ?: return null
            val y = parts.getOrNull(3)?.toFloatOrNull() ?: return null
            val mode = parts.getOrNull(4) ?: return null
            val at = Offset(x, y)
            return when (parts[0]) {
                "dm" -> Overlay.DmMenu(id, at)
                "voice" -> Overlay.VoiceMenu(id, at)
                "signal" -> Overlay.VoiceDiagnostics(id, at)
                "channel" -> Overlay.ChannelMenu.Mode.entries.firstOrNull { it.name == mode }?.let { Overlay.ChannelMenu(id, at, it) }
                "member" -> Overlay.MemberMenu.Mode.entries.firstOrNull { it.name == mode }?.let { Overlay.MemberMenu(id, at, it) }
                else -> null
            }
        }
    }
}
