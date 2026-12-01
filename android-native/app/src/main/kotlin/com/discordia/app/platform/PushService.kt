package com.discordia.app.platform

import android.util.Log
import com.discordia.app.DiscordiaApp
import com.discordia.app.core.ColdContext
import com.google.firebase.messaging.FirebaseMessagingService
import com.google.firebase.messaging.RemoteMessage
import java.io.File

/** Trap 40: may run in a process whose Activity never started, so it touches nothing the UI owns. */
class PushService : FirebaseMessagingService() {
    override fun onNewToken(token: String) {
        Notifier.storeToken(this, token)
        Notifier.reportPlatform(this, (application as DiscordiaApp).events)
    }

    override fun onMessageReceived(message: RemoteMessage) {
        try {
            // A resumed app shows its own DMs; a server pushes a mention only when
            // nobody is looking at that server, so one that arrives is still news.
            val shownLive = Notifier.resumed && message.data["t"] == "dm"
            if (shownLive || !Notifier.allowed(this)) return
            val directory = File(noBackupFilesDir, "discordia")
            val context = ColdContext(directory.absolutePath, resources.configuration.locales[0].toLanguageTag())
            val alert = (application as DiscordiaApp).events.handlePush(context, message.data, KeystoreColdVault(directory)) ?: return
            Notifier.post(this, alert)
        } catch (error: Throwable) {
            Log.w(TAG, "Push not handled: ${error.javaClass.simpleName}")
        }
    }
}
