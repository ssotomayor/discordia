package com.discordia.app.ui.guild

import com.discordia.app.i18n.StringKey

/** What an audit entry's target names. */
enum class AuditTarget { Member, Channel, None }

/**
 * Every action the server records (`State::audit`), by the name it stores. In [sentence] `{0}` is
 * who did it and `{1}` the member or channel it was done to.
 */
enum class AuditKind(val action: String, val target: AuditTarget, val sentence: StringKey) {
    Kick("kick", AuditTarget.Member, StringKey("{0} kicked {1}")),
    Ban("ban", AuditTarget.Member, StringKey("{0} banned {1}")),
    Unban("unban", AuditTarget.Member, StringKey("{0} unbanned {1}")),
    DisconnectVoice("disconnect_voice", AuditTarget.Member, StringKey("{0} disconnected {1} from voice")),
    MoveVoice("move_voice", AuditTarget.Member, StringKey("{0} moved {1} to another voice channel")),
    ChannelAccess("channel_access", AuditTarget.Channel, StringKey("{0} changed who can see {1}")),
    JoinGate("set_join_gate", AuditTarget.None, StringKey("{0} changed what new members must do")),
    LockdownOn("set_panic_mode", AuditTarget.None, StringKey("{0} turned lockdown on")),
    LockdownOff("set_panic_mode", AuditTarget.None, StringKey("{0} turned lockdown off")),
    AutoLockdown("auto_panic", AuditTarget.None, StringKey("Lockdown turned itself on after a wave of joins")),
}

/**
 * The kind an entry is, or null for one this app does not know, which is then shown by its raw
 * name. The core hands the action over already through its catalog, so [label] (the same lookup)
 * is tried as well as the stored name.
 */
fun auditKind(action: String, detail: String, label: (String) -> String): AuditKind? {
    val stored = AuditKind.entries.firstOrNull { it.action == action || label(it.action) == action }?.action ?: return null
    if (stored != AuditKind.LockdownOn.action) return AuditKind.entries.first { it.action == stored }
    return when (detail) {
        "true" -> AuditKind.LockdownOn
        "false" -> AuditKind.LockdownOff
        else -> null
    }
}

/** A piece of a translated sentence: its own words, or the place an argument goes. */
sealed interface SentencePart {
    data class Words(val text: String) : SentencePart
    data class Slot(val index: Int) : SentencePart
}

/** A template cut at its `{n}` placeholders, so each argument can be drawn in its own style. */
fun sentenceParts(template: String): List<SentencePart> {
    val parts = mutableListOf<SentencePart>()
    var rest = 0
    var words = StringBuilder()
    while (rest < template.length) {
        val start = template.indexOf('{', rest)
        if (start < 0) break
        val end = template.indexOf('}', start)
        val index = if (end < 0) null else template.substring(start + 1, end).toIntOrNull()
        words.append(template, rest, start)
        if (index == null) {
            words.append('{')
            rest = start + 1
        } else {
            if (words.isNotEmpty()) parts += SentencePart.Words(words.toString())
            words = StringBuilder()
            parts += SentencePart.Slot(index)
            rest = end + 1
        }
    }
    words.append(template, rest, template.length)
    if (words.isNotEmpty()) parts += SentencePart.Words(words.toString())
    return parts
}

/** `move_voice` records "from -> to" as channel ids: the one moved to. */
fun moveDestination(detail: String): String? = detail.substringAfter(" -> ", "").trim().ifEmpty { null }

/** `channel_access` records "2 roles, 1 people" for a restricted channel: the two counts. */
fun accessCounts(detail: String): Pair<Int, Int>? {
    val match = Regex("""(\d+) roles, (\d+) people""").matchEntire(detail) ?: return null
    val roles = match.groupValues[1].toIntOrNull() ?: return null
    val people = match.groupValues[2].toIntOrNull() ?: return null
    return roles to people
}

/** `channel_access` records this for a channel opened to the whole guild. */
const val ACCESS_EVERYONE = "everyone"
