package com.discordia.app.core

/** What Android tells the core; the UniFFI core (#566) implements it. Callable from any thread. */
interface PlatformEvents {
    fun onDmNotificationOpened(account: String, peer: String)
    fun onMentionNotificationOpened(tap: MentionTap)

    /** False may be the last word: Android can end the process any time after a pause. */
    fun onAppVisibility(resumed: Boolean)
    fun onNotificationSettingsChanged()
    fun onNetworkChanged()
    fun onProcessEnding(restarting: Boolean)
    fun onCallAction(token: String, action: CallAction)

    /** Android took a call's audio for a while (a phone call, an alarm), or gave it back. */
    fun onAudioInterrupted(interrupted: Boolean)
    fun onPushPlatform(platform: PushPlatform)

    /** A notification's Reply or Mark as read while this account runs. */
    fun onDmAction(action: DmAction)

    /**
     * Trap 40: may run in a process whose Activity never started, on a worker thread, and may block.
     * Everything comes as arguments; [vault] is asked only after every check that needs no key.
     */
    fun handlePush(context: ColdContext, data: Map<String, String>, vault: ColdVault): PushAlert?

    /** [handlePush]'s rules, for a notification button with no account running. True when done. */
    fun handleDmAction(configDir: String, action: DmAction, vault: ColdVault): Boolean
}

/** Reads the Keystore key and never creates one (trap 23): null when it is missing. */
interface ColdVault {
    fun passphrase(): ByteArray?
}

data class ColdContext(val configDir: String, val language: String)

enum class CallAction { Mute, Unmute, Deafen, Undeafen, Hangup }

data class PushPlatform(val token: String, val packageName: String, val enabled: Boolean)

data class DmAction(val account: String, val peer: String, val reply: String?)

data class MentionTap(
    val account: String,
    val origin: String,
    val guild: String,
    val channel: String,
    val message: String,
)

enum class AlertKind { Dm, Mention, Ping }

/** [dm] is set for [AlertKind.Dm], [mention] for [AlertKind.Mention]. */
data class PushAlert(val kind: AlertKind, val dm: DmAlert?, val mention: MentionAlert?)

data class MentionAlert(
    val account: String,
    val origin: String,
    val guild: String,
    val channel: String,
    val messageId: String,
    val author: String,
    val authorName: String,
    val guildName: String,
    val channelName: String,
    val text: String,
    val silent: Boolean,
    val at: Long,
)

object NoopPlatformEvents : PlatformEvents {
    override fun onDmNotificationOpened(account: String, peer: String) = Unit
    override fun onMentionNotificationOpened(tap: MentionTap) = Unit
    override fun onAppVisibility(resumed: Boolean) = Unit
    override fun onNotificationSettingsChanged() = Unit
    override fun onNetworkChanged() = Unit
    override fun onProcessEnding(restarting: Boolean) = Unit
    override fun onCallAction(token: String, action: CallAction) = Unit
    override fun onAudioInterrupted(interrupted: Boolean) = Unit
    override fun onPushPlatform(platform: PushPlatform) = Unit
    override fun onDmAction(action: DmAction) = Unit
    override fun handlePush(context: ColdContext, data: Map<String, String>, vault: ColdVault): PushAlert? = null
    override fun handleDmAction(configDir: String, action: DmAction, vault: ColdVault): Boolean = false
}
