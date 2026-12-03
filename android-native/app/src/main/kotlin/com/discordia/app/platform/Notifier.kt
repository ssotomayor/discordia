package com.discordia.app.platform

import android.Manifest
import android.app.Notification
import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.PendingIntent
import android.app.Person
import android.app.RemoteInput
import android.content.Context
import android.content.Intent
import android.content.SharedPreferences
import android.content.pm.PackageManager
import android.graphics.BitmapFactory
import android.graphics.drawable.Icon
import android.net.Uri
import android.os.Build
import android.os.Bundle
import android.util.Log
import com.discordia.app.R
import com.discordia.app.core.AlertKind
import com.discordia.app.core.DmAlert
import com.discordia.app.core.MentionAlert
import com.discordia.app.core.NotificationLabels
import com.discordia.app.core.PlatformEvents
import com.discordia.app.core.PushAlert
import com.discordia.app.core.PushPlatform
import com.discordia.app.platform.NotificationRules.DM_PREFIX
import com.discordia.app.platform.NotificationRules.MENTION_PREFIX
import com.discordia.app.platform.NotificationRules.dmTag
import com.discordia.app.platform.NotificationRules.label
import com.google.firebase.FirebaseApp
import com.google.firebase.messaging.FirebaseMessaging
import java.io.File

// Context only: a push may start a process in which no Activity ever runs.
object Notifier {
    // A channel's vibration is fixed once created, so a new pattern needs new ids.
    const val DM_CHANNEL = "discordia-dm-v2"
    const val QUIET_CHANNEL = "discordia-dm-quiet-v1"
    const val MENTION_CHANNEL = "discordia-mention-v2"
    const val QUIET_MENTION_CHANNEL = "discordia-mention-quiet-v1"
    const val READ_TIME = "discordia-dm-at"
    private const val LINE_TIMES = "discordia-dm-line-times"
    private const val LINE_TEXTS = "discordia-dm-line-texts"
    private const val PING_TAG = "discordia-ping"
    private const val SHOWN_LIMIT = 20
    private val RETIRED = mapOf("discordia-dm-v1" to DM_CHANNEL, "discordia-mention-v1" to MENTION_CHANNEL)
    // Two long pulses; the default's two short taps went unnoticed in a pocket.
    private val VIBRATION = longArrayOf(0, 400, 200, 400)
    private const val BRAND = 0xFFFFD21A.toInt()
    private const val AVATAR_BYTES = 256 * 1024

    @Volatile var resumed = false

    // The account the core runs; its buttons go to that, not to a headless send.
    @Volatile var liveAccount: String? = null

    @Volatile var viewedPeer: String? = null

    private fun manager(context: Context) = context.getSystemService(Context.NOTIFICATION_SERVICE) as NotificationManager

    // These names and keys are what installed builds already wrote; renaming one forgets the person's choice.
    fun preferences(context: Context): SharedPreferences = context.getSharedPreferences("dm-notifications", Context.MODE_PRIVATE)
    private fun labels(context: Context) = context.getSharedPreferences("notification-labels", Context.MODE_PRIVATE)
    private fun alerted(context: Context) = context.getSharedPreferences("notification-alerted", Context.MODE_PRIVATE)
    private fun push(context: Context) = context.getSharedPreferences("push", Context.MODE_PRIVATE)

    fun granted(context: Context): Boolean =
        Build.VERSION.SDK_INT < 33 || context.checkSelfPermission(Manifest.permission.POST_NOTIFICATIONS) == PackageManager.PERMISSION_GRANTED

    fun appEnabled(context: Context): Boolean = manager(context).areNotificationsEnabled()

    fun dmChannelOn(context: Context): Boolean =
        manager(context).getNotificationChannel(DM_CHANNEL)?.importance != NotificationManager.IMPORTANCE_NONE

    fun allowed(context: Context): Boolean {
        if (!NotificationRules.wanted(preferences(context))) return false
        if (!granted(context)) return false
        return appEnabled(context)
    }

    fun saveLabels(context: Context, value: NotificationLabels) {
        val editor = labels(context).edit()
        val given = mapOf("dm" to value.dm, "mention" to value.mention, "ping" to value.ping, "reply" to value.reply, "read" to value.read)
        for ((key, text) in given) text.takeIf { it.isNotBlank() }?.let { editor.putString(key, it.take(200)) }
        editor.apply()
    }

    fun ensureChannels(context: Context) {
        val manager = manager(context)
        val dm = label(labels(context), "dm")
        val mention = label(labels(context), "mention")
        // A channel the person switched off stays off under its new id.
        val off = RETIRED.filter { (old, _) -> manager.getNotificationChannel(old)?.importance == NotificationManager.IMPORTANCE_NONE }.values.toSet()
        manager.createNotificationChannel(loud(DM_CHANNEL, dm, DM_CHANNEL in off))
        manager.createNotificationChannel(quiet(QUIET_CHANNEL, dm))
        manager.createNotificationChannel(loud(MENTION_CHANNEL, mention, MENTION_CHANNEL in off))
        manager.createNotificationChannel(quiet(QUIET_MENTION_CHANNEL, mention))
        RETIRED.keys.forEach { manager.deleteNotificationChannel(it) }
    }

    private fun loud(id: String, name: String, off: Boolean) =
        NotificationChannel(id, name, if (off) NotificationManager.IMPORTANCE_NONE else NotificationManager.IMPORTANCE_HIGH).apply {
            enableVibration(true)
            vibrationPattern = VIBRATION
        }

    private fun quiet(id: String, name: String) = NotificationChannel(id, name, NotificationManager.IMPORTANCE_LOW).apply {
        setSound(null, null)
        enableVibration(false)
    }

    private fun brand(context: Context, channel: String): Notification.Builder =
        Notification.Builder(context, channel).setSmallIcon(R.drawable.ic_notification).setColor(BRAND)

    // Written by the core (`push::avatars`), so a cold push finds it too.
    private fun avatar(context: Context, peer: String): Icon? {
        val file = File(context.noBackupFilesDir, "discordia/notification-avatars/$peer.png")
        if (!file.isFile || file.length() > AVATAR_BYTES) return null
        return BitmapFactory.decodeFile(file.path)?.let { Icon.createWithBitmap(it) }
    }

    private fun launch(context: Context, uri: Uri?): PendingIntent? {
        val launch = context.packageManager.getLaunchIntentForPackage(context.packageName) ?: return null
        if (uri != null) {
            launch.action = Intent.ACTION_VIEW
            launch.data = uri
            launch.addFlags(Intent.FLAG_ACTIVITY_SINGLE_TOP or Intent.FLAG_ACTIVITY_CLEAR_TOP)
        }
        return PendingIntent.getActivity(context, 0, launch, PendingIntent.FLAG_IMMUTABLE or PendingIntent.FLAG_UPDATE_CURRENT)
    }

    private fun dmAction(context: Context, action: String, owner: String, peer: String, label: String, mutable: Boolean): PendingIntent {
        val intent = Intent(context, DmActionReceiver::class.java).setAction(action)
            .setData(Uri.Builder().scheme("discordia").authority("dm").appendPath(owner).appendPath(peer).build())
        // A reply's text is written into the intent, so only that one may be mutable.
        val flags = if (mutable && Build.VERSION.SDK_INT >= 31) PendingIntent.FLAG_MUTABLE else PendingIntent.FLAG_IMMUTABLE
        return PendingIntent.getBroadcast(context, label.hashCode(), intent, flags or PendingIntent.FLAG_UPDATE_CURRENT)
    }

    private fun dmActions(context: Context, owner: String, peer: String): List<Notification.Action> {
        val names = labels(context)
        val replyLabel = label(names, "reply")
        val input = RemoteInput.Builder(DmActionReceiver.REPLY_TEXT).setLabel(replyLabel).build()
        val reply = Notification.Action.Builder(
            Icon.createWithResource(context, android.R.drawable.ic_menu_send), replyLabel,
            dmAction(context, DmActionReceiver.REPLY, owner, peer, "reply", true),
        ).addRemoteInput(input)
        val read = Notification.Action.Builder(
            Icon.createWithResource(context, android.R.drawable.ic_menu_view), label(names, "read"),
            dmAction(context, DmActionReceiver.READ, owner, peer, "read", false),
        )
        if (Build.VERSION.SDK_INT >= 28) {
            reply.setSemanticAction(Notification.Action.SEMANTIC_ACTION_REPLY)
            read.setSemanticAction(Notification.Action.SEMANTIC_ACTION_MARK_AS_READ)
        }
        return listOf(reply.build(), read.build())
    }

    fun dismissDm(context: Context, owner: String, peer: String) {
        manager(context).cancel(dmTag(owner, peer), 0)
    }

    // A reply that could not go leaves the notification as it was, minus the field's spinner.
    fun settleDm(context: Context, owner: String, peer: String) {
        val tag = dmTag(owner, peer)
        val manager = manager(context)
        val shown = manager.activeNotifications.firstOrNull { it.tag == tag }?.notification ?: return
        val again = Notification.Builder.recoverBuilder(context, shown).setOnlyAlertOnce(true).build()
        try {
            manager.notify(tag, 0, again)
        } catch (error: SecurityException) {
            Log.w(TAG, "Notification permission changed", error)
        }
    }

    fun dismissRead(context: Context, owner: String, peer: String, at: Long) {
        val tag = dmTag(owner, peer)
        val manager = manager(context)
        val shown = manager.activeNotifications.firstOrNull { it.tag == tag } ?: return
        val extras = shown.notification.extras
        if (extras.containsKey(READ_TIME) && extras.getLong(READ_TIME) <= at) manager.cancel(tag, 0)
    }

    private fun publish(context: Context, tag: String, prefix: String, notification: Notification) {
        val manager = manager(context)
        try {
            manager.notify(tag, 0, notification)
            manager.activeNotifications.filter { it.tag?.startsWith(prefix) == true }
                .sortedByDescending { it.postTime }.drop(SHOWN_LIMIT)
                .forEach { manager.cancel(it.tag, it.id) }
        } catch (error: SecurityException) {
            Log.w(TAG, "Notification permission changed", error)
        }
    }

    fun cancel(context: Context, prefix: String) {
        val manager = manager(context)
        manager.activeNotifications.filter { it.tag?.startsWith(prefix) == true }
            .forEach { manager.cancel(it.tag, it.id) }
    }

    fun cancelAll(context: Context) {
        cancel(context, DM_PREFIX)
        cancel(context, MENTION_PREFIX)
    }

    fun post(context: Context, alert: PushAlert) {
        when (alert.kind) {
            AlertKind.Dm -> alert.dm?.let { showDm(context, it) }
            AlertKind.Mention -> alert.mention?.let { showMention(context, it) }
            AlertKind.Ping -> showPing(context)
        }
    }

    @Suppress("DEPRECATION")
    fun showDm(context: Context, value: DmAlert) {
        val owner = value.account
        val peer = value.peer
        if (!NotificationRules.validKey(owner) || !NotificationRules.validKey(peer)) return
        val at = value.at
        val tag = dmTag(owner, peer)
        val pending = launch(context, Uri.Builder().scheme("discordia").authority("dm").appendPath(owner).appendPath(peer).build()) ?: return
        if (!NotificationRules.remember(alerted(context), tag, at)) return
        ensureChannels(context)
        val text = value.message.take(301)
        val sender = value.sender.take(100)
        val channel = if (value.silent) QUIET_CHANNEL else DM_CHANNEL
        val shown = try {
            manager(context).activeNotifications.firstOrNull { it.tag == tag }?.notification?.extras
        } catch (_: Exception) {
            null
        }
        val lines = NotificationRules.unseen(shown?.getLongArray(LINE_TIMES), shown?.getStringArray(LINE_TEXTS), at, text)
        val picture = avatar(context, peer)
        // `Person`, which carries the picture, needs API 28; this runs from 26.
        val style = if (Build.VERSION.SDK_INT >= 28) {
            val them = Person.Builder().setName(sender).setKey(peer).setIcon(picture).build()
            Notification.MessagingStyle(Person.Builder().setName(context.getString(R.string.app_name)).build()).also { style ->
                for ((time, line) in lines) style.addMessage(Notification.MessagingStyle.Message(line, time * 1000, them))
            }
        } else {
            Notification.MessagingStyle(context.getString(R.string.app_name)).also { style ->
                for ((time, line) in lines) style.addMessage(line, time * 1000, sender)
            }
        }
        // `message` may be the message itself; a locked screen gets the line that never is.
        val publicVersion = brand(context, channel)
            .setContentTitle(context.getString(R.string.app_name))
            .setContentText(value.publicText.ifBlank { label(labels(context), "dm") })
            .build()
        val notification = brand(context, channel)
            .setContentTitle(sender)
            .setContentText(text)
            .setStyle(style)
            .apply { if (Build.VERSION.SDK_INT < 28 && picture != null) setLargeIcon(picture) }
            .setCategory(Notification.CATEGORY_MESSAGE)
            .setVisibility(Notification.VISIBILITY_PRIVATE)
            .setPublicVersion(publicVersion)
            .setContentIntent(pending)
            .setAutoCancel(true)
            .setActions(*dmActions(context, owner, peer).toTypedArray())
            .setExtras(Bundle().apply {
                putLong(READ_TIME, at)
                putLongArray(LINE_TIMES, lines.map { it.first }.toLongArray())
                putStringArray(LINE_TEXTS, lines.map { it.second }.toTypedArray())
            })
            .setOnlyAlertOnce(false)
            .build()
        publish(context, tag, DM_PREFIX, notification)
    }

    fun showMention(context: Context, value: MentionAlert) {
        val account = value.account
        val origin = value.origin
        val guild = value.guild
        val channel = value.channel
        val message = value.messageId
        if (!NotificationRules.validKey(account) || !NotificationRules.validOrigin(origin) ||
            !listOf(guild, channel, message).all { NotificationRules.validId(it) }
        ) {
            return
        }
        val tag = NotificationRules.mentionTag(account, origin, channel)
        // appendPath percent-encodes the origin's `/`, `:` and `@`; pathSegments decodes them.
        val uri = Uri.Builder().scheme("discordia").authority("mention").appendPath(account).appendPath(origin)
            .appendPath(guild).appendPath(channel).appendPath(message).build()
        val pending = launch(context, uri) ?: return
        if (!NotificationRules.remember(alerted(context), tag, value.at)) return
        ensureChannels(context)
        val notificationChannel = if (value.silent) QUIET_MENTION_CHANNEL else MENTION_CHANNEL
        val publicVersion = brand(context, notificationChannel)
            .setContentTitle(context.getString(R.string.app_name))
            .setContentText(label(labels(context), "mention"))
            .build()
        val notification = brand(context, notificationChannel)
            .setContentTitle("${value.guildName} · ${value.channelName}".take(200))
            .setContentText(value.text.take(300))
            .setCategory(Notification.CATEGORY_MESSAGE)
            .setVisibility(Notification.VISIBILITY_PRIVATE)
            .setPublicVersion(publicVersion)
            .setContentIntent(pending)
            .setAutoCancel(true)
            .build()
        publish(context, tag, MENTION_PREFIX, notification)
    }

    private fun showPing(context: Context) {
        ensureChannels(context)
        val notification = brand(context, DM_CHANNEL)
            .setContentTitle(context.getString(R.string.app_name))
            .setContentText(label(labels(context), "ping"))
            .setContentIntent(launch(context, null))
            .setAutoCancel(true)
            .build()
        publish(context, PING_TAG, PING_TAG, notification)
    }

    fun storeToken(context: Context, token: String) {
        push(context).edit().putString("token", token).commit()
    }

    fun reportPlatform(context: Context, events: PlatformEvents) {
        val token = push(context).getString("token", null).orEmpty()
        try {
            events.onPushPlatform(PushPlatform(token, context.packageName, allowed(context)))
        } catch (error: Exception) {
            Log.w(TAG, "Push platform report failed", error)
        }
    }

    // False in a build without the `FIREBASE_*` values: Firebase never started.
    fun pushAvailable(context: Context): Boolean = try {
        FirebaseApp.getApps(context).isNotEmpty()
    } catch (_: Throwable) {
        false
    }

    fun requestToken(context: Context, events: () -> PlatformEvents) {
        val app = context.applicationContext
        reportPlatform(app, events())
        if (!pushAvailable(app)) return
        try {
            FirebaseMessaging.getInstance().token.addOnCompleteListener { task ->
                if (task.isSuccessful) {
                    task.result?.let { token ->
                        storeToken(app, token)
                        reportPlatform(app, events())
                    }
                }
            }
        } catch (error: Exception) {
            Log.w(TAG, "Push token unavailable", error)
        }
    }
}
