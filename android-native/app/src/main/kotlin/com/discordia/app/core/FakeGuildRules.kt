package com.discordia.app.core

import com.discordia.app.model.DEFAULT_LEVEL_UP_MESSAGE
import com.discordia.app.model.DEFAULT_TIER_EMOJI
import com.discordia.app.model.GuildSettingsDraft
import com.discordia.app.model.GuildTab
import com.discordia.app.model.LevelingDraft
import com.discordia.app.model.SettingsAbilities
import com.discordia.app.model.unsafeToDisplay

// What the core decides for guild settings, ported for [FakeCore]: the real ones are `guild_settings_form.rs`'s.

internal const val MAX_XP_PER_ACTION = 100
internal const val MAX_XP_COOLDOWN = 3600
internal const val MAX_TIERS = 20
internal const val MAX_TIER_NAME = 24
internal const val MAX_LEVEL_UP_MESSAGE = 200
internal const val MAX_TIER_EMOJI = 40
internal const val MAX_SHORTCODE = 32
internal const val BAD_SHORTCODE = "Name must be 2-32 characters of a-z, 0-9 or _."

/** `guild_settings_form::tabs`: Manage roles alone opens on Roles, and no form the server would refuse shows. */
internal fun settingsTabs(can: SettingsAbilities): List<GuildTab> = buildList {
    if (can.manage) addAll(listOf(GuildTab.Overview, GuildTab.Access, GuildTab.Moderation, GuildTab.Leveling))
    if (can.roles) add(GuildTab.Roles)
    if (can.emojis) add(GuildTab.Emoji)
    if (can.sounds) add(GuildTab.Soundboard)
}

/** `Changes`: what Save would write, group by group. */
internal class DraftChanges(
    val nameEmpty: Boolean,
    val profile: Boolean,
    val visibility: Boolean,
    val retention: Boolean,
    val gate: Boolean,
    val panic: Boolean,
    val leveling: Boolean,
) {
    val dirty: Boolean get() = profile || visibility || retention || gate || panic || leveling

    fun unsaved(tab: GuildTab): Boolean = when (tab) {
        GuildTab.Overview -> profile
        GuildTab.Access -> visibility || gate || panic
        GuildTab.Moderation -> retention
        GuildTab.Leveling -> leveling
        GuildTab.Files, GuildTab.Roles, GuildTab.Emoji, GuildTab.Soundboard -> false
    }
}

private fun trimmed(text: String): String? = text.trim().ifEmpty { null }

/** The retention field as Save sends it: days clamped to 1–3650, blank or unreadable as none. */
internal fun retentionDays(text: String): Int? =
    text.trim().toLongOrNull()?.takeIf { it in 0L..4_294_967_295L }?.coerceIn(1L, 3650L)?.toInt()

/** `changes`, against [saved] as the core's `Draft::of` built it; leveling compared as the server stores it. */
internal fun draftChanges(saved: GuildSettingsDraft, draft: GuildSettingsDraft): DraftChanges {
    val name = draft.name.trim()
    return DraftChanges(
        nameEmpty = name.isEmpty(),
        profile = (name.isNotEmpty() && name != saved.name) ||
            trimmed(draft.description) != trimmed(saved.description) ||
            draft.icon != saved.icon ||
            draft.banner != saved.banner,
        visibility = draft.`private` != saved.`private`,
        retention = retentionDays(draft.retention) != retentionDays(saved.retention),
        gate = draft.gate != saved.gate || trimmed(draft.rules) != trimmed(saved.rules),
        panic = draft.panicMode != saved.panicMode,
        leveling = sanitizeLeveling(draft.leveling) != sanitizeLeveling(saved.leveling),
    )
}

/** `is_hex_color`: `#rgb` or `#rrggbb`. */
internal fun isHexColor(raw: String): Boolean {
    if (!raw.startsWith("#")) return false
    val digits = raw.substring(1)
    return (digits.length == 3 || digits.length == 6) && digits.all { it in '0'..'9' || it in 'a'..'f' || it in 'A'..'F' }
}

/** `sanitize_leveling`: amounts capped, channels sorted once each, unnamed ranks dropped, one rank per threshold. */
internal fun sanitizeLeveling(raw: LevelingDraft): LevelingDraft {
    val tiers = raw.tiers
        .mapNotNull { tier ->
            val name = sanitizeLine(tier.name, MAX_TIER_NAME)
            if (name.isEmpty()) return@mapNotNull null
            tier.copy(
                name = name,
                color = tier.color?.trim()?.takeIf(::isHexColor),
                emoji = sanitizeLine(tier.emoji.trim(), MAX_TIER_EMOJI).ifEmpty { DEFAULT_TIER_EMOJI },
            )
        }
        .sortedBy { it.xp }
        .distinctBy { it.xp }
        .take(MAX_TIERS)
    return raw.copy(
        perMessage = raw.perMessage.coerceAtMost(MAX_XP_PER_ACTION),
        perReaction = raw.perReaction.coerceAtMost(MAX_XP_PER_ACTION),
        perVoiceMinute = raw.perVoiceMinute.coerceAtMost(MAX_XP_PER_ACTION),
        cooldownSecs = raw.cooldownSecs.coerceAtMost(MAX_XP_COOLDOWN),
        channels = raw.channels.distinct().sorted(),
        tiers = tiers,
        levelUpMessage = sanitizeLine(raw.levelUpMessage, MAX_LEVEL_UP_MESSAGE).ifEmpty { DEFAULT_LEVEL_UP_MESSAGE },
    )
}

/** `emoji_code`: `:Wave:` or `Wave` as the server takes it, or null for a name it would refuse. */
internal fun emojiCode(raw: String): String? {
    val code = raw.trim().trim(':').lowercase()
    val valid = code.length in 2..MAX_SHORTCODE && code.all { it in 'a'..'z' || it in '0'..'9' || it == '_' }
    return code.takeIf { valid }
}

/** `protocol::sanitize_line`. */
private fun sanitizeLine(raw: String, maxChars: Int): String {
    val kept = StringBuilder(raw.length)
    raw.codePoints().forEach { if (!unsafeToDisplay(it)) kept.appendCodePoint(it) }
    val trimmed = kept.toString().trim()
    val end = if (trimmed.codePointCount(0, trimmed.length) > maxChars) trimmed.offsetByCodePoints(0, maxChars) else trimmed.length
    return trimmed.substring(0, end).trim()
}
