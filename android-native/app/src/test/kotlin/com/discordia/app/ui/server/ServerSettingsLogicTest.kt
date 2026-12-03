package com.discordia.app.ui.server

import com.discordia.app.model.ServerSettingsChanges
import com.discordia.app.model.ServerSettingsForm
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

class ServerSettingsLogicTest {
    private val saved = ServerSettingsForm(
        name = "purple-fox-42", description = "", listedPublic = true, lat = "", lon = "", mediaMb = "2048",
        uploadKb = "10000", avatarKb = "2000", stickerKb = "2000", fileDays = "30", messageDays = "365",
        maxGuilds = "5", maxTotalGuilds = "", operatorsOnly = false,
    )

    @Test
    fun saveIsOfferedEverywhereButAppsAndOnGuildsOnlyOnceSomethingMoved() {
        assertTrue(saveShown(ServerSection.Identity, dirty = false))
        assertTrue(saveShown(ServerSection.Storage, dirty = false))
        assertFalse(saveShown(ServerSection.Guilds, dirty = false))
        assertTrue(saveShown(ServerSection.Guilds, dirty = true))
        assertFalse(saveShown(ServerSection.Apps, dirty = true))
    }

    @Test
    fun aShorterHistoryAsksBeforeItIsSent() {
        assertEquals(SaveStep.Confirm(30), saveStep(ServerSettingsChanges(dirty = true, shortensHistory = 30)))
        assertEquals(SaveStep.Send, saveStep(ServerSettingsChanges(dirty = true, shortensHistory = null)))
    }

    @Test
    fun theFormStartsAgainOnlyWhenWhatTheServerHoldsMoves() {
        val typed = saved.copy(name = "typed")
        assertEquals(saved, adoptSaved(null, saved, null))
        assertEquals("a recreated sheet keeps what was typed", typed, adoptSaved(null, saved, typed))
        assertEquals(typed, adoptSaved(saved, saved, typed))
        val elsewhere = saved.copy(fileDays = "7")
        assertEquals(elsewhere, adoptSaved(saved, elsewhere, typed))
        assertEquals(typed, adoptSaved(saved, null, typed))
        assertNull(adoptSaved(null, null, null))
    }

    @Test
    fun theFormSurvivesRecreation() {
        assertEquals(saved, ServerFormCodec.decode(ServerFormCodec.encode(saved)))
        assertNull(ServerFormCodec.decode(listOf("x")))
    }
}
