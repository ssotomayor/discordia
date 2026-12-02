package com.discordia.app.ui.profile

import com.discordia.app.model.CropRect
import com.discordia.app.model.CropShape
import com.discordia.app.model.CropSource
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

class CropMathTest {
    private val square = 260.0 to 260.0

    /** `a_sticker_opens_on_the_whole_picture_and_an_avatar_fills_its_frame`. */
    @Test
    fun aStickerShowsTheWholePictureAndAnAvatarFillsItsFrame() {
        val wide = CropSource(520, 130, animated = false)
        assertEquals(0.5, leastZoom(CropShape.Sticker, square, wide), 1e-9)
        assertEquals(2.0, leastZoom(CropShape.Square, square, wide), 1e-9)
    }

    @Test
    fun outputsAreThoseOfTheDioxusEditor() {
        assertEquals(512 to 512, CropShape.Square.output())
        assertEquals(160 to 160, CropShape.Sticker.output())
        assertEquals(1024 to 341, CropShape.Banner.output())
        assertEquals(3.0, CropShape.Banner.aspect(), 0.0)
        assertEquals(360.0 to 120.0, frameSize(CropShape.Banner, 1000.0))
        assertEquals(300.0 to 100.0, frameSize(CropShape.Banner, 300.0))
    }

    @Test
    fun zoomStaysBetweenFillingAndFiveTimesThat() {
        val photo = CropSource(800, 400, animated = false)
        val least = leastZoom(CropShape.Square, square, photo)
        assertEquals(least, clampView(CropView(0.01, 0.0, 0.0), CropShape.Square, square, photo).zoom, 1e-9)
        assertEquals(least * 5, clampView(CropView(100.0, 0.0, 0.0), CropShape.Square, square, photo).zoom, 1e-9)
    }

    /** A larger picture moves only as far as its edges; a smaller one moves inside the frame. */
    @Test
    fun panningStopsAtTheSlack() {
        val photo = CropSource(800, 400, animated = false)
        val least = leastZoom(CropShape.Square, square, photo)
        val pushed = clampView(CropView(least, 10_000.0, -10_000.0), CropShape.Square, square, photo)
        assertEquals((800 * least - 260) / 2, pushed.dx, 1e-9)
        assertEquals(0.0, pushed.dy, 1e-9)
        val small = CropSource(100, 50, animated = false)
        val sticker = clampView(CropView(2.6, 0.0, 1_000.0), CropShape.Sticker, square, small)
        assertEquals(65.0, sticker.dy, 1e-9)
    }

    @Test
    fun theCentredFillCropsTheMiddleSquare() {
        val photo = CropSource(800, 400, animated = false)
        val view = CropView(leastZoom(CropShape.Square, square, photo), 0.0, 0.0)
        val rect = cropRect(view, square, photo)
        assertEquals(CropRect(200.0, 0.0, 400.0, 400.0).x, rect.x, 1e-9)
        assertEquals(0.0, rect.y, 1e-9)
        assertEquals(400.0, rect.width, 1e-9)
        assertEquals(400.0, rect.height, 1e-9)
        val right = cropRect(view.copy(dx = -65.0), square, photo)
        assertEquals(300.0, right.x, 1e-9)
    }

    @Test
    fun theSliderMapsLinearly() {
        assertEquals(0, zoomPercent(1.0, 1.0, 5.0))
        assertEquals(100, zoomPercent(5.0, 1.0, 5.0))
        assertEquals(3.0, zoomAt(50f, 1.0, 5.0), 1e-9)
        assertEquals(0, zoomPercent(2.0, 2.0, 2.0))
    }

    @Test
    fun useAsIsNeedsAFitAndTheLimit() {
        val small = CropSource(150, 150, animated = false)
        assertTrue(offersOriginal(CropShape.Sticker, small, bytes = 100_000, limit = 512_000))
        assertFalse(offersOriginal(CropShape.Sticker, small, bytes = 600_000, limit = 512_000))
        assertFalse(offersOriginal(CropShape.Sticker, CropSource(161, 100, animated = false), bytes = 1, limit = 512_000))
    }
}
