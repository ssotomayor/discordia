package com.discordia.app.ui.guild

import com.discordia.app.model.DEFAULT_TIER_EMOJI
import com.discordia.app.model.GuildSettingsDraft
import com.discordia.app.model.GuildTab
import com.discordia.app.model.JoinGate
import com.discordia.app.model.LevelUpPost
import com.discordia.app.model.LevelingDraft
import com.discordia.app.model.MemberSort
import com.discordia.app.model.TierDraft
import com.discordia.app.model.unsafeToDisplay

/** The page drawn: the section asked for while I may use it, else the index (null). */
fun shownPage(tabs: List<GuildTab>, wanted: GuildTab?): GuildTab? = wanted?.takeIf { it in tabs }

/** How many of Save's settings differ, field by field; the member order is not Save's. */
fun countChanges(stored: GuildSettingsDraft, draft: GuildSettingsDraft): Int {
    val a = stored.leveling
    val b = draft.leveling
    return listOf(
        stored.name != draft.name,
        stored.description != draft.description,
        stored.icon != draft.icon,
        stored.banner != draft.banner,
        stored.`private` != draft.`private`,
        stored.retention != draft.retention,
        stored.gate != draft.gate,
        stored.rules != draft.rules,
        stored.panicMode != draft.panicMode,
        a.enabled != b.enabled,
        a.perMessage != b.perMessage,
        a.perReaction != b.perReaction,
        a.perVoiceMinute != b.perVoiceMinute,
        a.cooldownSecs != b.cooldownSecs,
        a.channels.toSet() != b.channels.toSet(),
        a.tiers != b.tiers,
        a.levelUpPost != b.levelUpPost,
        a.levelUpMessage != b.levelUpMessage,
    ).count { it }
}

/** `next_tier`: "+ Rank" is 50 above the highest so far, unnamed, with the default emoji. */
fun nextTier(tiers: List<TierDraft>): TierDraft =
    TierDraft(xp = tiers.maxOfOrNull { it.xp }?.plus(50) ?: 0L, name = "", color = null, emoji = DEFAULT_TIER_EMOJI)

private const val U32_MAX = 4_294_967_295L

/** An amount field as `oninput` reads it: `parse::<u32>().unwrap_or(0)`, then `.min(max)`. */
fun typedAmount(text: String, max: Int): Int {
    val parsed = text.trim().toLongOrNull()?.takeIf { it in 0L..U32_MAX } ?: 0L
    return minOf(parsed, max.toLong()).toInt()
}

/** A rank's threshold as typed: `parse::<u64>().unwrap_or(0)`. */
fun typedThreshold(text: String): Long = text.trim().toLongOrNull()?.takeIf { it >= 0L } ?: 0L

/** `role_admin::moved_order`: the moved role takes the target's slot, up or down; null when nothing moves. */
fun movedOrder(ids: List<String>, moved: String, target: String): List<String>? {
    val from = ids.indexOf(moved)
    val to = ids.indexOf(target)
    if (from < 0 || to < 0 || from == to) return null
    return ids.toMutableList().apply { add(to, removeAt(from)) }
}

/** Move up and Move down, for TalkBack and the role's page: the neighbour whose slot it takes. */
fun moveTarget(ids: List<String>, id: String, up: Boolean): String? {
    val at = ids.indexOf(id)
    if (at < 0) return null
    return ids.getOrNull(if (up) at - 1 else at + 1)
}

/** The slot a role dragged [offset] px from [from] lands on, counting in rows of its own [height]; -1 while nothing is dragged. */
fun dropSlot(from: Int, offset: Float, height: Int, count: Int): Int {
    if (from < 0 || height <= 0 || count <= 0) return -1
    return (from + Math.round(offset / height)).coerceIn(0, count - 1)
}

/** `sanitize_name`, as `sound_name` calls it: the cleaned name, or null when it would be refused. */
fun soundName(raw: String, maxChars: Int): String? {
    val kept = buildString {
        var i = 0
        while (i < raw.length) {
            val codePoint = raw.codePointAt(i)
            if (!unsafeToDisplay(codePoint)) appendCodePoint(codePoint)
            i += Character.charCount(codePoint)
        }
    }.trim()
    val count = kept.codePointCount(0, kept.length)
    return kept.takeIf { count in 1..maxChars }
}

/** Add's button: every name valid and room for all, and not already adding. */
fun canAddStaged(names: List<String>, room: Int, maxChars: Int, adding: Boolean): Boolean =
    !adding && names.isNotEmpty() && names.size <= room && names.all { soundName(it, maxChars) != null }

/** A guild accent as the palette starts from it: ARGB to `#rrggbb`. */
fun argbHex(argb: Long): String = "#%06x".format(argb and 0xFFFFFF)

/** A draft as saved state holds it, so an Activity recreated mid-edit keeps every tab's edits. */
object DraftCodec {
    private const val FIELDS = 16

    fun encode(d: GuildSettingsDraft): ArrayList<String> {
        val l = d.leveling
        val out = arrayListOf(
            d.name, d.description, d.icon.orEmpty(), d.banner.orEmpty(), d.`private`.toString(), d.retention,
            d.gate.name, d.rules, d.panicMode.toString(),
            l.enabled.toString(), l.perMessage.toString(), l.perReaction.toString(), l.perVoiceMinute.toString(),
            l.cooldownSecs.toString(), l.memberSort.name, l.channels.size.toString(),
        )
        out += l.channels
        out += l.tiers.size.toString()
        for (t in l.tiers) out += listOf(t.xp.toString(), t.name, t.color.orEmpty(), t.emoji)
        out += when (val post = l.levelUpPost) {
            LevelUpPost.Off -> listOf("off", "")
            LevelUpPost.Earned -> listOf("earned", "")
            is LevelUpPost.Channel -> listOf("channel", post.channelId)
        }
        out += l.levelUpMessage
        return out
    }

    fun decode(parts: List<String>): GuildSettingsDraft? {
        if (parts.size < FIELDS + 1) return null
        val channelCount = parts[15].toIntOrNull() ?: return null
        val tierAt = FIELDS + channelCount
        val tierCount = parts.getOrNull(tierAt)?.toIntOrNull() ?: return null
        val postAt = tierAt + 1 + tierCount * 4
        if (parts.size != postAt + 3) return null
        val post = when (parts[postAt]) {
            "off" -> LevelUpPost.Off
            "earned" -> LevelUpPost.Earned
            "channel" -> LevelUpPost.Channel(parts[postAt + 1])
            else -> return null
        }
        val tiers = (0 until tierCount).map { i ->
            val at = tierAt + 1 + i * 4
            TierDraft(parts[at].toLongOrNull() ?: 0L, parts[at + 1], parts[at + 2].ifEmpty { null }, parts[at + 3])
        }
        return GuildSettingsDraft(
            name = parts[0],
            description = parts[1],
            icon = parts[2].ifEmpty { null },
            banner = parts[3].ifEmpty { null },
            `private` = parts[4].toBoolean(),
            retention = parts[5],
            gate = JoinGate.entries.firstOrNull { it.name == parts[6] } ?: return null,
            rules = parts[7],
            leveling = LevelingDraft(
                enabled = parts[9].toBoolean(),
                perMessage = parts[10].toIntOrNull() ?: 0,
                perReaction = parts[11].toIntOrNull() ?: 0,
                perVoiceMinute = parts[12].toIntOrNull() ?: 0,
                cooldownSecs = parts[13].toIntOrNull() ?: 0,
                channels = parts.subList(FIELDS, tierAt).toList(),
                tiers = tiers,
                memberSort = MemberSort.entries.firstOrNull { it.name == parts[14] } ?: return null,
                levelUpPost = post,
                levelUpMessage = parts[postAt + 2],
            ),
            panicMode = parts[8].toBoolean(),
        )
    }
}
