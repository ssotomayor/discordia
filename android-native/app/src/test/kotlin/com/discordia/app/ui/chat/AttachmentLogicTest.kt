package com.discordia.app.ui.chat

import androidx.compose.ui.geometry.Rect
import androidx.compose.ui.unit.IntOffset
import androidx.compose.ui.unit.IntSize
import com.discordia.app.model.AttachmentDraft
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

class AttachmentLogicTest {
    private val picture = AttachmentDraft("/cache/document-1/cat.png", "cat.png", 1_000, image = true)
    private val file = AttachmentDraft("/cache/document-2/notes.pdf", "notes.pdf", 245_000, image = false)

    @Test
    fun aReadHoldsThePickOrSaysWhy() {
        val reading = AttachState().startReading()
        assertTrue(reading.reading)
        assertFalse(reading.canRead)
        val held = reading.read(reading.generation, Result.success(picture))
        assertEquals(picture, held.draft)
        assertFalse(held.reading)
        val refused = reading.read(reading.generation, Result.failure(Exception("Image too large (max 2 MiB / 2,097,152 bytes).")))
        assertNull(refused.draft)
        assertEquals("Image too large (max 2 MiB / 2,097,152 bytes).", refused.error)
    }

    // `generation`: a read that lands after a remove or a newer pick is dropped.
    @Test
    fun aStaleReadIsDropped() {
        val reading = AttachState().startReading()
        val removed = reading.remove()
        val late = removed.read(reading.generation, Result.success(picture))
        assertNull(late.draft)
        assertFalse(late.reading)
        val newer = reading.startReading()
        assertNull(newer.read(reading.generation, Result.success(file)).draft)
    }

    @Test
    fun aNewPickReplacesTheOldAndAFileCannotBeViewOnce() {
        val held = AttachState(draft = picture, viewOnce = true)
        val next = held.startReading()
        val replaced = next.read(next.generation, Result.success(file))
        assertEquals(file, replaced.draft)
        assertFalse(replaced.viewOnce)
        assertTrue(held.toggleViewOnce().toggleViewOnce().viewOnce)
    }

    @Test
    fun aSentAttachmentIsClearedAndAFailedOneKept() {
        val sending = AttachState(draft = picture, viewOnce = true).startSending()
        assertTrue(sending.sending)
        val sent = sending.sent(sending.generation, Result.success(Unit))
        assertNull(sent.draft)
        assertFalse(sent.viewOnce)
        assertTrue(sent.generation > sending.generation)
        val failed = sending.sent(sending.generation, Result.failure(Exception("No upload confirmation. Check the chat before sending again.")))
        assertEquals(picture, failed.draft)
        assertFalse(failed.sending)
        assertEquals("No upload confirmation. Check the chat before sending again.", failed.error)
    }

    // A picture's send can be abandoned by removing it; a file stays until the server takes it.
    @Test
    fun removingAPictureAbandonsItsSendButAFileWaits() {
        val picturing = AttachState(draft = picture).startSending()
        assertTrue(picturing.canRemove)
        val abandoned = picturing.remove()
        assertNull(abandoned.draft)
        assertEquals(abandoned, abandoned.sent(picturing.generation, Result.success(Unit)))
        assertFalse(AttachState(draft = file).startSending().canRemove)
        assertTrue(AttachState(draft = file).canRemove)
        assertFalse(AttachState().canRemove)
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
