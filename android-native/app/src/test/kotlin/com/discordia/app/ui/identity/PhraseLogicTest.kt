package com.discordia.app.ui.identity

import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Test

class PhraseLogicTest {
    private val phrase = "ember violin tunnel orbit harbor mango pistol glide quartz mellow spice noble"
    private val words = phrase.split(" ")

    @Test
    fun aRestoreStartsWithTwelveEmptySlots() {
        assertEquals(12, emptySlots().size)
        assertEquals(0, filledSlots(emptySlots()))
        assertEquals("", joinSlots(emptySlots()))
    }

    @Test
    fun theCoreReceivesTheSlotsJoinedBySingleSpaces() {
        assertEquals(phrase, joinSlots(words))
        assertEquals("ember tunnel", joinSlots(listOf(" ember ", "", "tunnel") + List(9) { "" }))
    }

    @Test
    fun typingStaysInItsSlot() {
        val edit = typeInSlot(emptySlots(), 3, "orb")
        assertEquals("orb", edit.slots[3])
        assertNull(edit.focus)
        assertEquals(1, filledSlots(edit.slots))
    }

    @Test
    fun aSpaceEndsTheWordAndMovesOn() {
        val edit = typeInSlot(emptySlots(), 0, "ember ")
        assertEquals("ember", edit.slots[0])
        assertEquals(1, edit.focus)
        assertNull(typeInSlot(emptySlots(), 11, "noble ").focus)
    }

    @Test
    fun clearingASlotEmptiesIt() {
        val edit = typeInSlot(words, 4, "")
        assertEquals("", edit.slots[4])
        assertEquals(11, filledSlots(edit.slots))
        assertNull(edit.focus)
        assertEquals("", typeInSlot(emptySlots(), 2, "  ").slots[2])
    }

    @Test
    fun aWholePhrasePastedAnywhereFillsEverySlot() {
        val edit = typeInSlot(emptySlots(), 7, " ember  violin\ttunnel orbit\nharbor mango pistol glide quartz mellow spice noble ")
        assertEquals(words, edit.slots)
        assertNull(edit.focus)
        assertEquals(phrase, joinSlots(edit.slots))
    }

    @Test
    fun aWholePhraseReplacesWhatWasTyped() {
        val typed = typeInSlot(emptySlots(), 5, "wrong").slots
        assertEquals(words, typeInSlot(typed, 0, phrase).slots)
    }

    @Test
    fun aPhrasePastedAfterTypedLettersDropsThem() {
        val typed = typeInSlot(emptySlots(), 3, "orb").slots
        assertEquals(words, typeInSlot(typed, 3, "orb$phrase", inserted = phrase).slots)
        val same = typeInSlot(emptySlots(), 0, "ember").slots
        assertEquals(words, typeInSlot(same, 0, "ember$phrase", inserted = phrase).slots)
    }

    @Test
    fun aPhrasePastedOverASelectionKeepsItsFirstWord() {
        val held = typeInSlot(emptySlots(), 0, "e").slots
        assertEquals("e", held[0])
        assertEquals(words, typeInSlot(held, 0, phrase, inserted = insertedText("e", 0, 1, phrase)).slots)
    }

    @Test
    fun whatWentInIsTheFieldLessWhatStoodAroundTheSelection() {
        assertEquals("violin", insertedText("ember", 5, 5, "emberviolin"))
        assertEquals("violin", insertedText("ember", 0, 5, "violin"))
        assertEquals("x", insertedText("ember", 2, 3, "emxer"))
        assertEquals("", insertedText("ember", 4, 5, "embe"))
        assertEquals("b", insertedText("ember", 3, 1, "eber"))
        assertNull(insertedText("ember", 5, 5, "amber!"))
    }

    @Test
    fun aFewWordsFillForwardFromTheirSlot() {
        val start = typeInSlot(emptySlots(), 0, "ember").slots
        val edit = typeInSlot(start, 1, "violin tunnel orbit")
        assertEquals(listOf("ember", "violin", "tunnel", "orbit"), edit.slots.take(4))
        assertEquals(4, edit.focus)
        assertEquals(12, edit.slots.size)
    }

    @Test
    fun aLongerPhraseGrowsTheGridButNotPastTwentyFour() {
        val long = (words + words).joinToString(" ")
        val edit = typeInSlot(emptySlots(), 0, long)
        assertEquals(24, edit.slots.size)
        assertEquals(long, joinSlots(edit.slots))
        assertEquals(24, fillSlots("$long extra words").size)
        assertEquals(15, fillSlots((words + words.take(3)).joinToString(" ")).size)
    }

    @Test
    fun pasteAllWithFewerWordsLeavesTheRestEmpty() {
        val slots = fillSlots("ember violin")
        assertEquals(12, slots.size)
        assertEquals(2, filledSlots(slots))
    }

    @Test
    fun anEditOutsideTheGridChangesNothing() {
        assertEquals(SlotEdit(words, null), typeInSlot(words, 40, "x"))
    }

    @Test
    fun theGridIsThreeWideOnAPhoneAndNarrowerAtLargeText() {
        assertEquals(3, phraseColumns(324f, 1f))
        assertEquals(2, phraseColumns(324f, 1.3f))
        assertEquals(4, phraseColumns(484f, 1f))
        assertEquals(6, phraseColumns(700f, 1f))
        assertEquals(2, phraseColumns(120f, 1f))
    }

    @Test
    fun slotNumbersLineUp() {
        assertEquals("01", slotNumber(1))
        assertEquals("12", slotNumber(12))
        assertEquals("24", slotNumber(24))
    }
}
