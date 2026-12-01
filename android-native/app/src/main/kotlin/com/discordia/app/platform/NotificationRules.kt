package com.discordia.app.platform

import android.content.SharedPreferences
import com.discordia.app.core.CallAction
import com.discordia.app.core.MentionTap
import com.discordia.app.core.NotificationState

sealed interface Tap {
    data class Dm(val account: String, val peer: String) : Tap
    data class Mention(val tap: MentionTap) : Tap
}

/** Notifier decisions with no Android object in them, so the JVM tests can pin them. */
object NotificationRules {
    const val DEDUP_CAP = 64
    const val SEEN = "seen"
    const val DM_LINES = 5
    const val DM_PREFIX = "discordia-dm:"
    const val MENTION_PREFIX = "discordia-mention:"
    val FALLBACK = mapOf(
        "dm" to "Private messages",
        "mention" to "Mentions",
        "ping" to "Notifications are working",
        "reply" to "Reply",
        "read" to "Mark as read",
    )
    private val ID = Regex("[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}")

    fun validKey(value: String) = value.length == 64 && value.all { it in '0'..'9' || it in 'a'..'f' }
    fun validOrigin(value: String) = value.isNotEmpty() && value.length <= 512 && value.none { it.isISOControl() }
    fun validId(value: String) = ID.matches(value)
    fun dmTag(account: String, peer: String) = "$DM_PREFIX$account:$peer"
    fun mentionTag(account: String, origin: String, channel: String) = "$MENTION_PREFIX$account:$origin:$channel"

    // On until the person turns it off: what is stored is only a choice they made.
    fun wanted(preferences: SharedPreferences) = preferences.getBoolean("enabled", true)

    // Android 13 grants nothing until asked and lets an app ask twice; one of those is spent unprompted.
    fun asksUnprompted(wanted: Boolean, asked: Boolean, sdk: Int, granted: Boolean) = wanted && !asked && sdk >= 33 && !granted

    fun state(pending: Boolean, wanted: Boolean, granted: Boolean, appEnabled: Boolean, channelOn: Boolean): NotificationState = when {
        pending -> NotificationState.Pending
        !wanted -> NotificationState.Disabled
        granted && appEnabled && channelOn -> NotificationState.Enabled
        else -> NotificationState.Blocked
    }

    fun label(preferences: SharedPreferences, key: String): String =
        preferences.getString(key, null)?.takeIf { it.isNotBlank() } ?: FALLBACK.getValue(key)

    fun decodeSeen(text: String?): LinkedHashMap<String, Long> {
        val seen = LinkedHashMap<String, Long>()
        for (line in text.orEmpty().split('\n')) {
            val space = line.indexOf(' ')
            if (space <= 0) continue
            val at = line.substring(0, space).toLongOrNull() ?: continue
            seen[line.substring(space + 1)] = at
        }
        return seen
    }

    fun encodeSeen(seen: Map<String, Long>): String = seen.entries.joinToString("\n") { "${it.value} ${it.key}" }

    fun admit(seen: LinkedHashMap<String, Long>, tag: String, at: Long): Boolean {
        val last = seen[tag]
        if (last != null && at <= last) return false
        seen.remove(tag)
        seen[tag] = at
        while (seen.size > DEDUP_CAP) seen.remove(seen.keys.first())
        return true
    }

    // A DM can arrive both live and by push; the last alerted `at` per tag makes it alert once.
    @Synchronized
    fun remember(preferences: SharedPreferences, tag: String, at: Long): Boolean {
        if (tag.contains('\n')) return false
        val seen = decodeSeen(preferences.getString(SEEN, null))
        if (!admit(seen, tag, at)) return false
        preferences.edit().putString(SEEN, encodeSeen(seen)).commit()
        return true
    }

    // The notification on screen is the memory: read or swiped away, the next one starts over.
    fun unseen(times: LongArray?, texts: Array<String>?, at: Long, text: String): List<Pair<Long, String>> {
        val earlier = if (times != null && texts != null && times.size == texts.size) times.toList().zip(texts.toList()) else emptyList()
        return (earlier + (at to text)).takeLast(DM_LINES)
    }

    fun tap(scheme: String?, authority: String?, parts: List<String>): Tap? {
        if (scheme != "discordia") return null
        return when (authority) {
            "dm" -> if (parts.size == 2 && parts.all { validKey(it) }) Tap.Dm(parts[0], parts[1]) else null
            "mention" -> if (parts.size == 5 && validKey(parts[0]) && validOrigin(parts[1]) && parts.drop(2).all { validId(it) }) {
                Tap.Mention(MentionTap(parts[0], parts[1], parts[2], parts[3], parts[4]))
            } else {
                null
            }
            else -> null
        }
    }

    // The codes ride in the PendingIntent; `call_notifications.rs` pinned the same numbers.
    fun callAction(code: Int): CallAction? = when (code) {
        1 -> CallAction.Mute
        2 -> CallAction.Unmute
        3 -> CallAction.Deafen
        4 -> CallAction.Undeafen
        5 -> CallAction.Hangup
        else -> null
    }

    fun callCode(action: CallAction): Int = when (action) {
        CallAction.Mute -> 1
        CallAction.Unmute -> 2
        CallAction.Deafen -> 3
        CallAction.Undeafen -> 4
        CallAction.Hangup -> 5
    }
}
