package com.discordia.app.core

import com.discordia.app.model.DEFAULT_TIER_EMOJI
import com.discordia.app.model.GuildSettingsDraft
import com.discordia.app.model.GuildTab
import com.discordia.app.model.JoinGate
import com.discordia.app.model.LevelingDraft
import com.discordia.app.model.MemberSort
import com.discordia.app.model.SettingsAbilities
import com.discordia.app.model.TierDraft
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

/** `guild_settings_form.rs`'s and `protocol::sanitize_leveling`'s tests, against the fake's ports. */
class FakeGuildRulesTest {
    private val saved = GuildSettingsDraft(
        name = "Club",
        description = "",
        icon = null,
        banner = null,
        `private` = false,
        retention = "",
        gate = JoinGate.Open,
        rules = "",
        leveling = LevelingDraft(true, 5, 1, 2, 60, emptyList(), emptyList(), MemberSort.Name),
        panicMode = false,
    )

    @Test
    fun tabsFollowWhatTheMemberMayDo() {
        val none = SettingsAbilities()
        assertTrue(settingsTabs(none).isEmpty())
        assertEquals(listOf(GuildTab.Roles), settingsTabs(none.copy(roles = true)))
        assertEquals(5, settingsTabs(none.copy(manage = true, sounds = true)).size)
        // Files is this app's own page, never one of the core's tabs.
        assertEquals(GuildTab.entries - GuildTab.Files, settingsTabs(SettingsAbilities(true, true, true, true, true, true)))
    }

    @Test
    fun saveSendsOnlyWhatMoved() {
        assertFalse(draftChanges(saved, saved).dirty)
        val edited = saved.copy(description = "  readers  ", panicMode = true)
        val moved = draftChanges(saved, edited)
        assertTrue(moved.unsaved(GuildTab.Overview) && moved.unsaved(GuildTab.Access))
        assertFalse(moved.unsaved(GuildTab.Moderation) || moved.unsaved(GuildTab.Leveling))
        assertFalse(moved.unsaved(GuildTab.Roles))
        assertTrue(draftChanges(saved, edited.copy(name = "   ")).nameEmpty)
        assertFalse(draftChanges(saved, saved.copy(description = "   ")).dirty)
    }

    @Test
    fun levelingIsComparedAsTheServerWillStoreIt() {
        val huge = saved.copy(leveling = saved.leveling.copy(perMessage = Int.MAX_VALUE))
        assertTrue(draftChanges(saved, huge).leveling)
        assertEquals(MAX_XP_PER_ACTION, sanitizeLeveling(huge.leveling).perMessage)
        val far = saved.copy(retention = "99999")
        assertTrue(draftChanges(saved, far).retention && !draftChanges(saved, far).leveling)
        assertEquals(3650, retentionDays("99999"))
        assertEquals(1, retentionDays("0"))
        assertNull(retentionDays(""))
    }

    @Test
    fun ranksAreSortedNamedAndOnePerThreshold() {
        val tiers = listOf(
            TierDraft(200, "Critic", "#zzzzzz", ""),
            TierDraft(50, "Reader", "#8FB0FF", "📖"),
            TierDraft(50, "Second", null, "x"),
            TierDraft(10, "", null, "y"),
        )
        val clean = sanitizeLeveling(saved.leveling.copy(tiers = tiers, channels = listOf("b", "a", "b"))).tiers
        assertEquals(listOf("Reader", "Critic"), clean.map { it.name })
        assertEquals("#8FB0FF", clean[0].color)
        assertNull(clean[1].color)
        assertEquals(DEFAULT_TIER_EMOJI, clean[1].emoji)
        assertEquals(listOf("a", "b"), sanitizeLeveling(saved.leveling.copy(channels = listOf("b", "a", "b"))).channels)
        val ranks = listOf(TierDraft(50, "Reader", null, "📖"), TierDraft(200, "Critic", null, "🖋️"))
        val stored = saved.copy(leveling = saved.leveling.copy(tiers = ranks))
        val reordered = stored.copy(leveling = stored.leveling.copy(tiers = ranks.reversed()))
        assertFalse(draftChanges(stored, reordered).leveling)
    }

    @Test
    fun anEmojiNameIsTakenAsTheServerTakesIt() {
        assertEquals("wave", emojiCode(" :Wave: "))
        assertNull(emojiCode("x"))
        assertNull(emojiCode("no spaces"))
    }
}
