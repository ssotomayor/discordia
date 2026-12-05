package com.discordia.app.platform

import com.discordia.app.core.AlertKind
import com.discordia.app.core.CallAction
import com.discordia.app.core.ColdContext
import com.discordia.app.core.ColdVault
import com.discordia.app.core.DmAction
import com.discordia.app.core.MentionAlert
import com.discordia.app.core.MentionTap
import com.discordia.app.core.PlatformEvents
import com.discordia.app.core.PushAlert
import com.discordia.app.core.PushPlatform
import com.discordia.app.ffi.AlertKind as FfiAlertKind
import com.discordia.app.ffi.CallAction as FfiCallAction
import com.discordia.app.ffi.ColdContext as FfiColdContext
import com.discordia.app.ffi.ColdVault as FfiColdVault
import com.discordia.app.ffi.DmAction as FfiDmAction
import com.discordia.app.ffi.MentionTap as FfiMentionTap
import com.discordia.app.ffi.PushAlert as FfiPushAlert
import com.discordia.app.ffi.PushPlatform as FfiPushPlatform
import com.discordia.app.ffi.handleDmAction as ffiHandleDmAction
import com.discordia.app.ffi.handlePush as ffiHandlePush
import com.discordia.app.ffi.onAppVisibilityChanged
import com.discordia.app.ffi.onAudioInterrupted as ffiOnAudioInterrupted
import com.discordia.app.ffi.onCallAction as ffiOnCallAction
import com.discordia.app.ffi.onDmAction as ffiOnDmAction
import com.discordia.app.ffi.onDmNotificationOpened as ffiOnDmNotificationOpened
import com.discordia.app.ffi.onMentionNotificationOpened as ffiOnMentionNotificationOpened
import com.discordia.app.ffi.onNotificationSettingsChanged as ffiOnNotificationSettingsChanged
import com.discordia.app.ffi.onProcessEnding as ffiOnProcessEnding
import com.discordia.app.ffi.onPushPlatform as ffiOnPushPlatform

/**
 * [PlatformEvents] on the Rust core's free functions: each writes
 * process state, so none creates the core, and a push-started process stays without one (trap 40).
 */
object CoreEvents : PlatformEvents {
    override fun onDmNotificationOpened(account: String, peer: String) = ffiOnDmNotificationOpened(account, peer)

    override fun onMentionNotificationOpened(tap: MentionTap) =
        ffiOnMentionNotificationOpened(FfiMentionTap(tap.account, tap.origin, tap.guild, tap.channel, tap.message))

    override fun onAppVisibility(resumed: Boolean) = onAppVisibilityChanged(resumed)

    override fun onNotificationSettingsChanged() = ffiOnNotificationSettingsChanged()

    // `DiscordiaApp` tells the running core itself; without one no socket is open to wake.
    override fun onNetworkChanged() = Unit

    override fun onProcessEnding(restarting: Boolean) = ffiOnProcessEnding(restarting)

    override fun onAudioInterrupted(interrupted: Boolean) = ffiOnAudioInterrupted(interrupted)

    override fun onCallAction(token: String, action: CallAction) = ffiOnCallAction(
        token,
        when (action) {
            CallAction.Mute -> FfiCallAction.MUTE
            CallAction.Unmute -> FfiCallAction.UNMUTE
            CallAction.Deafen -> FfiCallAction.DEAFEN
            CallAction.Undeafen -> FfiCallAction.UNDEAFEN
            CallAction.Hangup -> FfiCallAction.HANGUP
        },
    )

    override fun onPushPlatform(platform: PushPlatform) =
        ffiOnPushPlatform(FfiPushPlatform(platform.token, platform.packageName, platform.enabled))

    override fun onDmAction(action: DmAction) = ffiOnDmAction(action.ffi())

    override fun handlePush(context: ColdContext, data: Map<String, String>, vault: ColdVault): PushAlert? =
        ffiHandlePush(FfiColdContext(context.configDir, context.language), data, vault.ffi())?.app()

    override fun handleDmAction(configDir: String, action: DmAction, vault: ColdVault): Boolean =
        ffiHandleDmAction(configDir, action.ffi(), vault.ffi())

    private fun DmAction.ffi() = FfiDmAction(account, peer, reply)

    private fun ColdVault.ffi(): FfiColdVault {
        val vault = this
        return object : FfiColdVault {
            override fun passphrase(): ByteArray? = vault.passphrase()
        }
    }

    private fun FfiPushAlert.app() = PushAlert(
        when (kind) {
            FfiAlertKind.DM -> AlertKind.Dm
            FfiAlertKind.MENTION -> AlertKind.Mention
            FfiAlertKind.PING -> AlertKind.Ping
        },
        dm?.app(),
        mention?.let {
            MentionAlert(
                it.account, it.origin, it.guild, it.channel, it.messageId, it.author, it.authorName,
                it.guildName, it.channelName, it.text, it.silent, it.at,
            )
        },
    )
}
