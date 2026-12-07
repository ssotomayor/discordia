package com.discordia.app.model

import androidx.compose.runtime.Immutable

/** `protocol::MemberSort`. */
enum class MemberSort { Name, Level, Role, Rank }

/** `protocol::LevelTier`; [color] is ARGB, [emoji] a character or a guild emoji's `:code:`. */
@Immutable
data class LevelTier(
    val xp: Long,
    val name: String,
    val color: Long? = null,
    val emoji: String = DEFAULT_TIER_EMOJI,
    val emojiMedia: String? = null,
)

const val DEFAULT_TIER_EMOJI = "🏅"

/** The parts of `protocol::Leveling` a phone draws; [tiers] ascend by xp (`sanitize_leveling`). */
@Immutable
data class Leveling(
    val enabled: Boolean = true,
    val tiers: List<LevelTier> = emptyList(),
    val memberSort: MemberSort = MemberSort.Name,
) {
    fun tierAt(xp: Long): LevelTier? = tiers.lastOrNull { xp >= it.xp }

    /** `rposition`: how high a member's rank is, for sorting; null below the first. */
    fun tierIndex(xp: Long): Int? = tiers.indexOfLast { xp >= it.xp }.takeIf { it >= 0 }
}

/** `protocol::level_progress`: the level, the xp into it, and the level's span. */
data class LevelStep(val level: Int, val into: Long, val span: Long)

fun levelProgress(xp: Long): LevelStep {
    // Level L starts at 5·L·(L−1); xp·4/5 split so a huge total cannot overflow.
    val scaled = 1 + (xp / 5) * 4 + (xp % 5) * 4 / 5
    val root = isqrt(scaled)
    val level = (root + 1) / 2
    val base = level * (level - 1) * 5
    return LevelStep(level.toInt(), xp - base, level * 10)
}

private fun isqrt(n: Long): Long {
    var r = Math.sqrt(n.toDouble()).toLong()
    while (r > 0 && r > n / r) r--
    while (r + 1 <= n / (r + 1)) r++
    return r
}

/**
 * `leveling::Progress` as facts: [rank] is the reached tier's name, else the bar is on [level].
 * [nextRank] or [nextLevel] names what [target] reaches; both null past the last rank.
 */
@Immutable
data class LevelProgress(
    val level: Int,
    val rank: String?,
    val rankColor: Long?,
    val xp: Long,
    val target: Long?,
    val nextLevel: Int?,
    val nextRank: String?,
    val percent: Int,
)

/** `leveling::progress`: measured toward the next rank when the guild names them. */
fun progress(rules: Leveling, xp: Long): LevelProgress {
    val step = levelProgress(xp)
    fun pct(done: Long, of: Long) = (done.toDouble() / maxOf(of, 1L).toDouble() * 100.0).toInt()
    if (!rules.enabled || rules.tiers.isEmpty()) {
        val target = try {
            Math.addExact(xp - step.into, step.span)
        } catch (overflow: ArithmeticException) {
            null
        }
        return LevelProgress(step.level, null, null, xp, target, target?.let { step.level + 1 }, null, pct(step.into, step.span))
    }
    val current = rules.tierAt(xp)
    val next = rules.tiers.firstOrNull { it.xp > xp }
    val base = current?.xp ?: 0L
    return LevelProgress(
        level = step.level,
        rank = current?.name,
        rankColor = current?.color,
        xp = xp,
        target = next?.xp,
        nextLevel = null,
        nextRank = next?.name,
        percent = if (next == null) 100 else pct(xp - base, next.xp - base),
    )
}

/**
 * `MemberRow`'s `Lv{n}`: Lv1 is where everyone starts, so it is drawn only when it separates
 * someone; a ranked member wears no number.
 */
/** `chat_view::rank_of`'s colour: a ranked member's name wears it, as in chat. */
fun rankColor(rules: Leveling, xp: Long): Long? = rules.takeIf { it.enabled }?.tierAt(xp)?.color

fun memberLevelBadge(rules: Leveling, xp: Long): Int? {
    val level = levelProgress(xp).level
    val ranked = rules.tierAt(xp) != null
    return level.takeIf { rules.enabled && !ranked && (rules.tiers.isNotEmpty() || level > 1) }
}
