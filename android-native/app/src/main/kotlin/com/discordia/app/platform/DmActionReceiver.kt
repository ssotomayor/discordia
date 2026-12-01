package com.discordia.app.platform

import android.app.RemoteInput
import android.content.BroadcastReceiver
import android.content.Context
import android.content.Intent
import android.util.Log
import com.discordia.app.DiscordiaApp
import com.discordia.app.core.DmAction
import java.io.File

/** A DM notification's Reply and Mark as read. The process may have no Activity. */
class DmActionReceiver : BroadcastReceiver() {
    override fun onReceive(context: Context, intent: Intent) {
        val parts = intent.data?.pathSegments ?: return
        if (intent.data?.scheme != "discordia" || parts.size != 2 || !parts.all { NotificationRules.validKey(it) }) return
        val (account, peer) = parts
        val reply = when (intent.action) {
            REPLY -> RemoteInput.getResultsFromIntent(intent)?.getCharSequence(REPLY_TEXT)?.toString()?.trim()
                ?.takeIf { it.isNotEmpty() } ?: return Notifier.settleDm(context, account, peer)
            READ -> null
            else -> return
        }
        val action = DmAction(account, peer, reply)
        val events = (context.applicationContext as DiscordiaApp).events
        if (Notifier.liveAccount == account) {
            events.onDmAction(action)
            Notifier.dismissDm(context, account, peer)
            return
        }
        // Opening the key and reaching a relay take seconds: off the main thread, inside goAsync's window.
        val pending = goAsync()
        Thread {
            try {
                val directory = File(context.noBackupFilesDir, "discordia")
                if (events.handleDmAction(directory.absolutePath, action, KeystoreColdVault(directory))) {
                    Notifier.dismissDm(context, account, peer)
                } else {
                    Notifier.settleDm(context, account, peer)
                }
            } catch (error: Throwable) {
                Log.w(TAG, "Notification action not handled: ${error.javaClass.simpleName}")
                Notifier.settleDm(context, account, peer)
            } finally {
                pending.finish()
            }
        }.start()
    }

    companion object {
        const val REPLY = "com.discordia.app.DM_REPLY"
        const val READ = "com.discordia.app.DM_READ"
        const val REPLY_TEXT = "discordia-reply"
    }
}
