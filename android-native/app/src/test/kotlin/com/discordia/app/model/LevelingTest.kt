package com.discordia.app.model

import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Test

class LevelingTest {
    private fun ranks(enabled: Boolean) = Leveling(
        enabled = enabled,
        tiers = listOf(LevelTier(0, "Novato"), LevelTier(50, "Soldado"), LevelTier(100, "Cabo")),
    )

    @Test
    fun aRankedNameWearsTheRanksColour() {
        val rules = Leveling(tiers = listOf(LevelTier(0, "Novato"), LevelTier(50, "Soldado", color = 0xFFFF5500L)))
        assertEquals(0xFFFF5500L, rankColor(rules, 60))
        assertNull("a rank without a colour", rankColor(rules, 10))
        assertNull("leveling off", rankColor(rules.copy(enabled = false), 60))
    }

    @Test
    fun levelsStartAtFiveTimesLTimesLMinusOne() {
        assertEquals(LevelStep(1, 0, 10), levelProgress(0))
        assertEquals(LevelStep(1, 9, 10), levelProgress(9))
        assertEquals(LevelStep(2, 0, 20), levelProgress(10))
        assertEquals(3, levelProgress(30).level)
        assertEquals(10, levelProgress(450).level)
    }

    // `maximum_experience_has_no_unrepresentable_next_target`.
    @Test
    fun maximumExperienceHasNoUnrepresentableNextTarget() {
        val p = progress(Leveling(), Long.MAX_VALUE)
        assertEquals(Long.MAX_VALUE, p.xp)
        assertNull(p.target)
        assertNull(p.nextLevel)
    }

    // `a_ranked_bar_runs_to_the_next_rank`.
    @Test
    fun aRankedBarRunsToTheNextRank() {
        val p = progress(ranks(true), 34)
        assertEquals("Novato", p.rank)
        assertEquals(34L to 50L, p.xp to p.target)
        assertEquals("Soldado", p.nextRank)
        assertEquals(68, p.percent)
        val q = progress(ranks(true), 75)
        assertEquals(Triple("Soldado", 100L, 50), Triple(q.rank, q.target, q.percent))
    }

    // `the_last_rank_has_nowhere_to_go`.
    @Test
    fun theLastRankHasNowhereToGo() {
        val p = progress(ranks(true), 400)
        assertEquals("Cabo", p.rank)
        assertEquals(Triple(null, null, 100), Triple(p.target, p.nextRank, p.percent))
    }

    @Test
    fun turnedOffRanksFallBackToLevels() {
        val p = progress(ranks(false), 34)
        assertNull(p.rank)
        assertEquals(3, p.level)
        assertEquals(4, p.nextLevel)
        assertEquals(60L, p.target)
    }

    @Test
    fun theRowBadgeSeparatesSomeoneOrSaysNothing() {
        assertNull("Lv1 with no ranks separates nobody", memberLevelBadge(Leveling(), 5))
        assertEquals(2, memberLevelBadge(Leveling(), 10))
        assertNull("a ranked member wears no number", memberLevelBadge(ranks(true), 60))
        val below = Leveling(tiers = listOf(LevelTier(50, "Reader")))
        assertEquals("below every rank, even Lv1 is drawn", 1, memberLevelBadge(below, 5))
        assertNull(memberLevelBadge(Leveling(enabled = false), 400))
    }
}
