package com.discordia.app.ui.chat

import com.discordia.app.i18n.StringKey
import com.discordia.app.model.DmImage
import com.discordia.app.model.DmImageStatus
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

class DmImageLogicTest {
    private fun image(status: DmImageStatus, viewOnce: Boolean = false, mine: Boolean = false, accepted: Boolean = true, upload: Boolean = false, error: String? = null) =
        DmImage(viewOnce, status, mine, accepted, upload, error)

    @Test
    fun aDownloadThatFailedOrWasDroppedOffersItsAction() {
        assertEquals(StringKey("Load image"), encryptedLook(image(DmImageStatus.Evicted)).action)
        val failed = encryptedLook(image(DmImageStatus.Failed, error = "Couldn't decrypt this image."))
        assertEquals(StringKey("Retry"), failed.action)
        assertEquals(DmImageText.Error("Couldn't decrypt this image."), failed.text)
        assertNull(encryptedLook(image(DmImageStatus.Loading)).action)
        assertNull(encryptedLook(image(DmImageStatus.Waiting)).action)
    }

    @Test
    fun loadingAndUploadingShimmerAndOnlyAnUploadSpinsOrCancels() {
        assertTrue(encryptedLook(image(DmImageStatus.Loading)).skeleton)
        assertFalse(encryptedLook(image(DmImageStatus.Loading)).spinner)
        val uploading = encryptedLook(image(DmImageStatus.Uploading, mine = true, upload = true))
        assertTrue(uploading.skeleton && uploading.spinner && uploading.cancel)
        assertFalse(encryptedLook(image(DmImageStatus.Waiting)).skeleton)
    }

    @Test
    fun aRequestsPictureWaitsForTheConversationToBeAccepted() {
        assertEquals(
            DmImageText.Key(StringKey("Encrypted image — accept this conversation to load it.")),
            encryptedLook(image(DmImageStatus.Waiting, accepted = false)).text,
        )
    }

    @Test
    fun anUploadIsRetriedBySendingAgain() {
        assertTrue(retriesUpload(image(DmImageStatus.UploadFailed, mine = true, upload = true)))
        assertFalse(retriesUpload(image(DmImageStatus.Failed)))
    }

    @Test
    fun myViewOnceNeverOpensAndSaysHowItIsGoingOut() {
        val sending = viewOnceLook(image(DmImageStatus.Uploading, viewOnce = true, mine = true, upload = true), opening = false)
        assertEquals(ViewOnceLook.Mine(DmImageText.Key(StringKey("Sending a view-once picture…")), spinner = true, retry = false, cancel = true), sending)
        val sent = viewOnceLook(image(DmImageStatus.Ready, viewOnce = true, mine = true), opening = false)
        assertEquals(ViewOnceLook.Mine(DmImageText.Key(StringKey("View-once picture · not opened yet")), spinner = false, retry = false, cancel = false), sent)
        val failed = viewOnceLook(image(DmImageStatus.UploadFailed, viewOnce = true, mine = true, upload = true, error = "upload refused"), opening = false)
        assertEquals(ViewOnceLook.Mine(DmImageText.Error("upload refused"), spinner = false, retry = true, cancel = true), failed)
    }

    @Test
    fun theirViewOnceOpensOnlyOnceAcceptedAndNotTwiceAtOnce() {
        val closed = image(DmImageStatus.Waiting, viewOnce = true)
        assertEquals(ViewOnceLook.Theirs(StringKey("View-once picture · press to open"), enabled = true, spinner = false), viewOnceLook(closed, opening = false))
        assertEquals(ViewOnceLook.Theirs(StringKey("Opening…"), enabled = false, spinner = true), viewOnceLook(closed, opening = true))
        assertEquals(
            ViewOnceLook.Theirs(StringKey("View-once picture — accept this conversation to open it."), enabled = false, spinner = false),
            viewOnceLook(closed.copy(accepted = false), opening = false),
        )
    }

    @Test
    fun anOpenUnderwayRefusesASecondPress() {
        val started = ViewOnceOpen().start("m1")!!
        assertNull(started.start("m1"))
        assertEquals(setOf("m1", "m2"), started.start("m2")!!.opening)
        assertTrue(started.finish("m1").opening.isEmpty())
    }
}
