package com.discordia.app.ui.workspace

import com.discordia.app.i18n.I18n
import com.discordia.app.model.GlobalXp
import com.discordia.app.model.LevelTier
import com.discordia.app.model.Leveling
import com.discordia.app.model.progress
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Test

class LevelFormatTest {
    private val en = I18n.English
    private val ranks = Leveling(tiers = listOf(LevelTier(0, "Novato"), LevelTier(50, "Soldado")))

    @Test
    fun aLevelIsNumberedAndARankNamed() {
        assertEquals("Lv 3", levelLabel(progress(Leveling(), 34), en))
        assertEquals("Novato", levelLabel(progress(ranks, 34), en))
    }

    @Test
    fun theCountRunsToTheTargetUntilThereIsNone() {
        assertEquals("34/60 XP", xpCount(progress(Leveling(), 34), en))
        assertEquals("70 XP", xpCount(progress(ranks, 70), en))
        assertEquals("26 XP to Lv 4", xpNext(progress(Leveling(), 34), en))
        assertEquals("16 XP to Soldado", xpNext(progress(ranks, 34), en))
        assertEquals("Highest rank", xpNext(progress(ranks, 70), en))
    }

    // `one_server_is_not_worth_saying` and `a_spread_total_says_how_far_it_spread`.
    @Test
    fun oneServerIsNotWorthSaying() {
        assertEquals("Lv 3", globalLabel(GlobalXp(30, 1), en))
        assertEquals("Lv 1", globalLabel(GlobalXp(0, 0), en))
        assertEquals("Lv 10 · 3 servers", globalLabel(GlobalXp(450, 3), en))
    }

    @Test
    fun theActivityClockDropsTheHourUnderAnHour() {
        assertEquals("04:12", elapsedSince(1_000, 1_000 + 252_000))
        assertEquals("1:04:12", elapsedSince(1_000, 1_000 + 3_852_000))
        assertNull(elapsedSince(0, 5_000))
        assertNull(elapsedSince(10_000, 5_000))
    }
}
