package com.gromi.app.platform

import com.gromi.app.core.AlertKind
import com.gromi.app.core.CallAction
import com.gromi.app.core.ColdContext
import com.gromi.app.core.ColdVault
import com.gromi.app.core.DmAction
import com.gromi.app.core.MentionAlert
import com.gromi.app.core.MentionTap
import com.gromi.app.core.PlatformEvents
import com.gromi.app.core.PushAlert
import com.gromi.app.core.PushPlatform
import com.gromi.app.ffi.AlertKind as FfiAlertKind
import com.gromi.app.ffi.CallAction as FfiCallAction
import com.gromi.app.ffi.ColdContext as FfiColdContext
import com.gromi.app.ffi.ColdVault as FfiColdVault
import com.gromi.app.ffi.DmAction as FfiDmAction
import com.gromi.app.ffi.MentionTap as FfiMentionTap
import com.gromi.app.ffi.PushAlert as FfiPushAlert
import com.gromi.app.ffi.PushPlatform as FfiPushPlatform
import com.gromi.app.ffi.handleDmAction as ffiHandleDmAction
import com.gromi.app.ffi.handlePush as ffiHandlePush
import com.gromi.app.ffi.onAppVisibilityChanged
import com.gromi.app.ffi.onAudioInterrupted as ffiOnAudioInterrupted
import com.gromi.app.ffi.onCallAction as ffiOnCallAction
import com.gromi.app.ffi.onDmAction as ffiOnDmAction
import com.gromi.app.ffi.onDmNotificationOpened as ffiOnDmNotificationOpened
import com.gromi.app.ffi.onMentionNotificationOpened as ffiOnMentionNotificationOpened
import com.gromi.app.ffi.onNotificationSettingsChanged as ffiOnNotificationSettingsChanged
import com.gromi.app.ffi.onProcessEnding as ffiOnProcessEnding
import com.gromi.app.ffi.onPushPlatform as ffiOnPushPlatform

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

    // `GromiApp` tells the running core itself; without one no socket is open to wake.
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
