package com.gromi.app.ui.chat

import androidx.compose.ui.geometry.Rect
import androidx.compose.ui.unit.IntOffset
import androidx.compose.ui.unit.IntSize
import com.gromi.app.model.AttachmentDraft
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

class AttachmentLogicTest {
    private val picture = AttachmentDraft("/cache/document-1/cat.png", "cat.png", 1_000, image = true)
    private val file = AttachmentDraft("/cache/document-2/notes.pdf", "notes.pdf", 245_000, image = false)

    @Test
    fun aReadAddsWhatTheCoreAcceptedAndSaysWhyForTheRest() {
        val reading = AttachState().startReading()
        assertTrue(reading.reading)
        assertFalse(reading.canRead)
        val refusal = "Image too large (max 2 MiB / 2,097,152 bytes)."
        val held = reading.read(reading.generation, listOf(Result.success(picture), Result.failure(Exception(refusal)), Result.success(file)))
        assertEquals(listOf(picture, file), held.drafts)
        assertFalse(held.reading)
        assertEquals(refusal, held.error)
        val more = held.startReading()
        val again = more.read(more.generation, listOf(Result.success(picture.copy(path = "/cache/document-3/dog.png"))))
        assertEquals(3, again.drafts.size)
        assertNull(again.error)
    }

    @Test
    fun noMoreThanTenAndTheRestIsSaid() {
        val nine = AttachState(drafts = List(9) { picture.copy(path = "/cache/document-$it/p.png") })
        assertEquals(1, nine.room)
        val reading = nine.startReading()
        val full = reading.read(reading.generation, listOf(Result.success(file), Result.success(picture)))
        assertEquals(MAX_ATTACHMENTS, full.drafts.size)
        assertEquals(TOO_MANY_ATTACHMENTS, full.error)
        assertFalse(full.canRead)
        val picked = AttachState().startReading()
        assertEquals(TOO_MANY_ATTACHMENTS, picked.read(picked.generation, listOf(Result.success(file)), leftOut = true).error)
    }

    // `generation`: a read that lands after the composer was cleared is dropped.
    @Test
    fun aStaleReadIsDropped() {
        val reading = AttachState().startReading()
        val cleared = AttachState(generation = reading.generation + 1)
        val late = cleared.read(reading.generation, listOf(Result.success(picture)))
        assertTrue(late.drafts.isEmpty())
        assertFalse(late.reading)
        assertTrue(cleared.startReading().read(reading.generation, emptyList()).reading)
    }

    @Test
    fun viewOnceHoldsOnlyWhileAPictureIs() {
        val both = AttachState(drafts = listOf(picture, file), viewOnce = true)
        assertTrue(both.remove(file.path).viewOnce)
        assertFalse(both.remove(picture.path).viewOnce)
        assertTrue(AttachState(drafts = listOf(picture)).toggleViewOnce().viewOnce)
    }

    @Test
    fun aBatchLeavesOneByOneAndAFailureKeepsTheRest() {
        val sending = AttachState(drafts = listOf(picture, file), viewOnce = true).startSending()
        assertEquals(Sending(0, 2), sending.sending)
        assertFalse(sending.canRemove)
        assertFalse(sending.canRead)
        val first = sending.sentOne(picture.path).progress(1)
        assertEquals(listOf(file), first.drafts)
        assertEquals(Sending(1, 2), first.sending)
        val failed = first.failed("No upload confirmation. Check the chat before sending again.")
        assertEquals(listOf(file), failed.drafts)
        assertNull(failed.sending)
        assertTrue(failed.canRemove)
        assertEquals("No upload confirmation. Check the chat before sending again.", failed.error)
        val done = first.sentOne(file.path).finished()
        assertTrue(done.drafts.isEmpty())
        assertFalse(done.viewOnce)
        assertNull(done.sending)
    }

    @Test
    fun theListSurvivesSavedStateAndAnOlderSingleOneReadsAsOne() {
        val state = AttachState(drafts = listOf(picture, file), viewOnce = true)
        val restored = unpackAttachments(packAttachments(state))
        assertEquals(state.drafts, restored.drafts)
        assertTrue(restored.viewOnce)
        assertNull(packAttachments(AttachState()))
        val single = arrayListOf(picture.path, picture.name.orEmpty(), picture.bytes.toString(), "true", "false")
        assertEquals(listOf(picture), unpackAttachments(single).drafts)
        assertTrue(unpackAttachments(listOf("a", "b")).drafts.isEmpty())
    }

    @Test
    fun aFileChipRoundsUpToWholeKilobytes() {
        assertEquals(1L, kilobytes(1))
        assertEquals(1L, kilobytes(1_000))
        assertEquals(2L, kilobytes(1_001))
        assertEquals(245L, kilobytes(245_000))
    }

    @Test
    fun twoGifColumnsSplitInOrderAsEvenlyAsTheyCan() {
        assertEquals(2, splitColumns(listOf(1f, 1f, 1f, 1f)))
        assertEquals(1, splitColumns(listOf(3f, 1f, 1f)))
        assertEquals(2, splitColumns(listOf(1f, 1f, 2f)))
        assertEquals(1, splitColumns(listOf(1f)))
        assertEquals(0, splitColumns(emptyList()))
    }

    // `voice-tooltip.js` `place`.
    @Test
    fun aPopoverSitsAboveItsAnchorWhenItFitsElseBelow() {
        val bounds = IntSize(400, 800)
        val size = IntSize(300, 200)
        assertEquals(IntOffset(80, 294), popoverOrigin(Rect(350f, 500f, 380f, 530f), size, bounds, margin = 8, gap = 6))
        assertEquals(IntOffset(80, 136), popoverOrigin(Rect(350f, 100f, 380f, 130f), size, bounds, margin = 8, gap = 6))
        assertEquals(IntOffset(8, 592), popoverOrigin(Rect(0f, 100f, 40f, 700f), size, bounds, margin = 8, gap = 6))
    }
}
