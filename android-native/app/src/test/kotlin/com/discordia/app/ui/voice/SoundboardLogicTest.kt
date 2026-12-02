package com.discordia.app.ui.voice

import com.discordia.app.i18n.StringKey
import com.discordia.app.model.SoundboardSound
import com.discordia.app.model.VoicePhase
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

class SoundboardLogicTest {
    private fun sound(name: String, favorite: Boolean = false) = SoundboardSound("id-$name", name, null, ready = true, favorite = favorite)

    @Test
    fun aPlayHoldsEveryButtonForOneSecond() {
        assertFalse(coolingDown(null, 5_000))
        assertTrue(coolingDown(5_000, 5_000))
        assertTrue(coolingDown(5_000, 5_999))
        assertFalse(coolingDown(5_000, 6_000))
    }

    @Test
    fun favoritesAreSeparateAndSearchCoversBothGroups() {
        val sounds = listOf(sound("Airhorn", favorite = true), sound("Applause"), sound("Crickets", favorite = true))
        val (favorites, others) = soundGroups(sounds, "")
        assertEquals(listOf("Airhorn", "Crickets"), favorites.map { it.name })
        assertEquals(listOf("Applause"), others.map { it.name })
        val (found, rest) = soundGroups(sounds, "  A ")
        assertEquals(listOf("Airhorn"), found.map { it.name })
        assertEquals(listOf("Applause"), rest.map { it.name })
    }

    @Test
    fun soundsWaitForTheCallAndAreSilentWhileDeafened() {
        assertEquals(StringKey("Waiting for voice to connect…"), soundsBlocked(VoicePhase.Connecting, deafened = true))
        assertEquals(StringKey("You're deafened"), soundsBlocked(VoicePhase.Connected, deafened = true))
        assertNull(soundsBlocked(VoicePhase.Connected, deafened = false))
    }

    @Test
    fun theEmptyLineTellsManagersWhereToAddSounds() {
        assertEquals(StringKey("No sounds yet — add them in guild settings, under Soundboard."), soundboardEmpty(0, 0, canManage = true))
        assertEquals(StringKey("This guild has no sounds yet."), soundboardEmpty(0, 0, canManage = false))
        assertEquals(StringKey("No sounds match your search."), soundboardEmpty(3, 0, canManage = false))
        assertNull(soundboardEmpty(3, 1, canManage = false))
    }

    @Test
    fun otherSoundsAreHeadedOnlyUnderFavorites() {
        assertEquals(StringKey("Favorite sounds"), soundHeading(favorites = true, hasFavorites = true))
        assertEquals(StringKey("Other sounds"), soundHeading(favorites = false, hasFavorites = true))
        assertNull(soundHeading(favorites = false, hasFavorites = false))
    }

    @Test
    fun theButtonOpensItsOwnViewAndClosesItAgain() {
        assertTrue(soundboardOpenAfter(open = false, adjusting = false, volumePress = false))
        assertFalse(soundboardOpenAfter(open = true, adjusting = false, volumePress = false))
        assertTrue(soundboardOpenAfter(open = true, adjusting = true, volumePress = false))
        assertTrue(soundboardOpenAfter(open = false, adjusting = false, volumePress = true))
        assertFalse(soundboardOpenAfter(open = true, adjusting = true, volumePress = true))
        assertTrue(soundboardOpenAfter(open = true, adjusting = false, volumePress = true))
    }
}
