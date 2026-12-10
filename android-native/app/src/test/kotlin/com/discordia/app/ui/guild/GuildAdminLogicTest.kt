package com.discordia.app.ui.guild

import com.discordia.app.model.DEFAULT_TIER_EMOJI
import com.discordia.app.model.GuildSettingsDraft
import com.discordia.app.model.GuildTab
import com.discordia.app.model.JoinGate
import com.discordia.app.model.LevelUpPost
import com.discordia.app.model.LevelingDraft
import com.discordia.app.model.MemberSort
import com.discordia.app.model.TierDraft
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

class GuildAdminLogicTest {
    @Test
    fun thePageAskedForShowsOnlyWhileIMayUseItElseTheIndex() {
        assertEquals(GuildTab.Roles, shownPage(listOf(GuildTab.Roles, GuildTab.Emoji), GuildTab.Roles))
        assertNull(shownPage(listOf(GuildTab.Roles), GuildTab.Overview))
        assertNull(shownPage(listOf(GuildTab.Roles), null))
        assertNull(shownPage(emptyList(), GuildTab.Overview))
    }

    @Test
    fun aNewRankIsFiftyAboveTheHighestUnnamedWithTheDefaultEmoji() {
        assertEquals(TierDraft(0, "", null, DEFAULT_TIER_EMOJI), nextTier(emptyList()))
        val tiers = listOf(TierDraft(200, "b", null, "x"), TierDraft(50, "a", null, "y"))
        assertEquals(250L, nextTier(tiers).xp)
    }

    @Test
    fun amountsReadAsParseU32ThenCap() {
        assertEquals(7, typedAmount(" 7 ", 100))
        assertEquals(100, typedAmount("250", 100))
        assertEquals(0, typedAmount("", 100))
        assertEquals(0, typedAmount("-3", 100))
        assertEquals(0, typedAmount("4294967296", 100))
        assertEquals(100, typedAmount("4294967295", 100))
        assertEquals(5, typedAmount("+5", 100))
        assertEquals(0L, typedThreshold("abc"))
        assertEquals(1200L, typedThreshold("1200"))
    }

    @Test
    fun movingARoleTakesTheTargetsSlotUpOrDown() {
        val ids = listOf("a", "b", "c", "d")
        assertEquals(listOf("b", "c", "a", "d"), movedOrder(ids, "a", "c"))
        assertEquals(listOf("a", "d", "b", "c"), movedOrder(ids, "d", "b"))
        assertNull(movedOrder(ids, "b", "b"))
        assertNull(movedOrder(ids, "z", "a"))
        assertEquals("a", moveTarget(ids, "b", up = true))
        assertEquals("c", moveTarget(ids, "b", up = false))
        assertNull(moveTarget(ids, "a", up = true))
        assertNull(moveTarget(ids, "d", up = false))
    }

    @Test
    fun aSoundNameIsTrimmedCleanedAndBounded() {
        assertEquals("airhorn", soundName("  airhorn ", 32))
        assertEquals("tada", soundName("ta\u0007da", 32))
        assertNull(soundName("   ", 32))
        assertNull(soundName("x".repeat(33), 32))
        assertEquals("🎺".repeat(32), soundName("🎺".repeat(32), 32))
    }

    @Test
    fun addNeedsEveryNameValidAndRoomForAll() {
        assertTrue(canAddStaged(listOf("a", "b"), room = 2, maxChars = 32, adding = false))
        assertFalse(canAddStaged(listOf("a", "b"), room = 1, maxChars = 32, adding = false))
        assertFalse(canAddStaged(listOf("a", " "), room = 5, maxChars = 32, adding = false))
        assertFalse(canAddStaged(listOf("a"), room = 5, maxChars = 32, adding = true))
        assertFalse(canAddStaged(emptyList(), room = 5, maxChars = 32, adding = false))
    }

    @Test
    fun anAccentStartsFromItsRgb() {
        assertEquals("#8fb0ff", argbHex(0xFF8FB0FF))
        assertEquals("#000000", argbHex(0xFF000000))
    }

    @Test
    fun aDraftSurvivesSavedState() {
        val draft = GuildSettingsDraft(
            name = "Book Club",
            description = "",
            icon = null,
            banner = "media:x.jpg",
            `private` = true,
            retention = "90",
            gate = JoinGate.Rules,
            rules = "1. Be kind.\n2. No spoilers.",
            leveling = LevelingDraft(
                enabled = true,
                perMessage = 5,
                perReaction = 1,
                perVoiceMinute = 2,
                cooldownSecs = 60,
                channels = listOf("c1", "c2"),
                tiers = listOf(TierDraft(50, "Reader", "#8fb0ff", "📖"), TierDraft(0, "", null, DEFAULT_TIER_EMOJI)),
                memberSort = MemberSort.Rank,
                levelUpPost = LevelUpPost.Channel("c2"),
                levelUpMessage = "GG {user}, level {level}",
            ),
            panicMode = false,
        )
        assertEquals(draft, DraftCodec.decode(DraftCodec.encode(draft)))
        val bare = draft.copy(leveling = draft.leveling.copy(channels = emptyList(), tiers = emptyList(), levelUpPost = LevelUpPost.Earned, levelUpMessage = ""))
        assertEquals(bare, DraftCodec.decode(DraftCodec.encode(bare)))
        assertNull(DraftCodec.decode(DraftCodec.encode(draft).dropLast(1)))
    }

    @Test
    fun changesAreCountedFieldByFieldAndTheMemberOrderIsNotOne() {
        val stored = GuildSettingsDraft(
            name = "Book Club",
            description = "",
            icon = null,
            banner = null,
            `private` = false,
            retention = "",
            gate = JoinGate.Open,
            rules = "",
            leveling = LevelingDraft(true, 1, 0, 0, 60, listOf("c1", "c2"), emptyList(), MemberSort.Name),
            panicMode = false,
        )
        assertEquals(0, countChanges(stored, stored))
        assertEquals(0, countChanges(stored, stored.copy(leveling = stored.leveling.copy(memberSort = MemberSort.Rank, channels = listOf("c2", "c1")))))
        assertEquals(1, countChanges(stored, stored.copy(`private` = true)))
        val moved = stored.copy(
            name = "Readers",
            retention = "30",
            panicMode = true,
            leveling = stored.leveling.copy(perMessage = 2, tiers = listOf(TierDraft(0, "New", null, DEFAULT_TIER_EMOJI))),
        )
        assertEquals(5, countChanges(stored, moved))
        assertEquals(1, countChanges(stored, stored.copy(leveling = stored.leveling.copy(levelUpPost = LevelUpPost.Earned))))
    }

    @Test
    fun aDraggedRoleLandsOnTheSlotItsOffsetReaches() {
        assertEquals(-1, dropSlot(-1, 40f, 60, 5))
        assertEquals(-1, dropSlot(2, 40f, 0, 5))
        assertEquals(2, dropSlot(2, 20f, 60, 5))
        assertEquals(3, dropSlot(2, 40f, 60, 5))
        assertEquals(1, dropSlot(2, -45f, 60, 5))
        assertEquals(0, dropSlot(2, -900f, 60, 5))
        assertEquals(4, dropSlot(2, 900f, 60, 5))
    }
}
