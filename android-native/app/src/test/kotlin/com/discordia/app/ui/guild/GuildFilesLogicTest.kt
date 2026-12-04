package com.discordia.app.ui.guild

import com.discordia.app.model.FileLimits
import com.discordia.app.model.GuildTab
import com.discordia.app.model.TabInfo
import com.discordia.app.ui.tools.FileLimitValues
import org.junit.Assert.assertArrayEquals
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

class GuildFilesLogicTest {
    private val limits = FileLimits(10_000, 2_097, 2_097, 7, 25_000, 10_000, 10_000, 365, true)

    @Test
    fun kilobytesReadAsMegabytesExactly() {
        assertEquals("10", mbText(10_000))
        assertEquals("2.097", mbText(2_097))
        assertEquals("2.1", mbText(2_100))
        assertEquals("0.005", mbText(5))
        assertEquals("0", mbText(0))
    }

    @Test
    fun megabytesTypedBecomeWholeKilobytes() {
        assertEquals(10_000L, kbOfMb("10"))
        assertEquals(2_097L, kbOfMb(" 2.097 "))
        assertEquals(2_100L, kbOfMb("2,1"))
        assertEquals(500L, kbOfMb(".5"))
        assertEquals(1_000L, kbOfMb("1."))
        assertEquals(2_100L, kbOfMb("2.1000"))
        assertNull(kbOfMb(""))
        assertNull(kbOfMb("."))
        assertNull(kbOfMb("2.0971"))
        assertNull(kbOfMb("1.2.3"))
        assertNull(kbOfMb("-1"))
        assertNull(kbOfMb("ten"))
    }

    @Test
    fun aValueThatIsNotAWholeMegabyteSurvivesUntouched() {
        for (kb in listOf(1L, 999L, 1_000L, 2_097L, 10_000L, 123_456L, 4_294_967L)) {
            assertEquals(kb, kbOfMb(mbText(kb)))
        }
        val stored = storedValues(limits)
        assertEquals(stored, filesFormValues(FilesForm.of(stored)))
        assertEquals(0, countLimitChanges(stored, FilesForm.of(stored)))
    }

    @Test
    fun theFormSendsKilobytesAndRefusesWhatIsNoNumber() {
        assertEquals(FileLimitValues(12_500, 2_097, 512, 30), filesFormValues(FilesForm("12.5", "2.097", "0.512", " 30 ")))
        assertNull(filesFormValues(FilesForm("12.5", "", "0.5", "30")))
        assertNull(filesFormValues(FilesForm("12.5", "2", "0.5", "a month")))
    }

    @Test
    fun valuesAreHeldToTheServersCeilingsAndToOne() {
        assertTrue(withinCeilings(FileLimitValues(25_000, 1, 10_000, 365), limits))
        assertFalse(withinCeilings(FileLimitValues(25_001, 1, 1, 1), limits))
        assertFalse(withinCeilings(FileLimitValues(1, 0, 1, 1), limits))
        assertFalse(withinCeilings(FileLimitValues(1, 1, 1, 366), limits))
        assertFalse(withinCeilings(FileLimitValues(1, 1, 1, 0), limits))
        assertArrayEquals(arrayOf("25", "10", "10", "365"), ceilingArguments(limits))
    }

    @Test
    fun changedFieldsAreCounted() {
        val stored = storedValues(limits)
        assertEquals(1, countLimitChanges(stored, FilesForm("10.0", "2.097", "2.097", "8")))
        assertEquals(2, countLimitChanges(stored, FilesForm("", "2.1", "2.097", "7")))
    }

    @Test
    fun theFormSurvivesSavedStateWithWhatItWasFilledFrom() {
        val stored = storedValues(limits)
        val form = FilesForm("12,5", "", "2.097", "7")
        assertEquals(stored to form, unpackLimits(packLimits(stored, form)))
        assertNull(unpackLimits(null))
        assertNull(unpackLimits(packLimits(stored, form).dropLast(1)))
    }

    @Test
    fun filesSitsAfterAccessForWhoeverManagesTheGuild() {
        val files = TabInfo(GuildTab.Files, "Files", "")
        val tabs = listOf(GuildTab.Overview, GuildTab.Access, GuildTab.Moderation).map { TabInfo(it, it.name, "") }
        assertEquals(listOf(GuildTab.Overview, GuildTab.Access, GuildTab.Files, GuildTab.Moderation), withFilesPage(tabs, files, manage = true).map { it.tab })
        assertEquals(listOf(GuildTab.Files), withFilesPage(emptyList(), files, manage = true).map { it.tab })
        val roles = listOf(TabInfo(GuildTab.Roles, "Roles", ""))
        assertEquals(roles, withFilesPage(roles, files, manage = false))
    }

    @Test
    fun retentionIsMarkedOnFilesAndSoAreTheLimits() {
        assertEquals(listOf(GuildTab.Overview, GuildTab.Files), unsavedPages(listOf(GuildTab.Overview, GuildTab.Moderation), limitsDirty = false))
        assertEquals(listOf(GuildTab.Files), unsavedPages(listOf(GuildTab.Moderation), limitsDirty = true))
        assertEquals(listOf(GuildTab.Access, GuildTab.Files), unsavedPages(listOf(GuildTab.Access), limitsDirty = true))
        assertEquals(emptyList<GuildTab>(), unsavedPages(emptyList(), limitsDirty = false))
    }
}
