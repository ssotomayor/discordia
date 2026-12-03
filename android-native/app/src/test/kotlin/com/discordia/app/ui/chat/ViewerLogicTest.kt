package com.discordia.app.ui.chat

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

class ViewerLogicTest {
    private fun assertZoom(expected: Zoom, actual: Zoom) {
        assertEquals("scale", expected.scale, actual.scale, 0.001f)
        assertEquals("x", expected.x, actual.x, 0.001f)
        assertEquals("y", expected.y, actual.y, 0.001f)
    }

    @Test
    fun zoomKeepsThePointUnderTheFingerAndStaysBetweenOneAndEight() {
        assertZoom(Zoom(2f, -100f, -50f), Zoom().zoomTo(2f, 100f, 50f))
        assertZoom(Zoom(MAX_ZOOM, 0f, 0f), Zoom().zoomTo(20f))
        assertZoom(Zoom(MIN_ZOOM, 0f, 0f), Zoom(2f).zoomTo(0.1f))
        assertZoom(Zoom(4f, -40f, 0f), Zoom(2f, -20f, 0f).zoomTo(4f))
    }

    @Test
    fun aDoubleTapTogglesBetweenFitAndTwice() {
        assertZoom(Zoom(2f, -30f, -10f), Zoom().toggle(30f, 10f))
        assertEquals(MIN_ZOOM, Zoom(3f, 12f, 4f).toggle(0f, 0f).scale)
    }

    @Test
    fun aPinchScalesAboutWhereTheFingersWereThenMovesWithThem() {
        val pinched = Zoom().pinch(2f, 10f, 0f, 30f, 5f)
        assertZoom(Zoom(2f, -10f + 20f, 5f), pinched)
    }

    // `clamp`: no further than the picture's edge reaches the stage's.
    @Test
    fun panningStopsAtThePicturesEdge() {
        assertZoom(Zoom(2f, 100f, 0f), Zoom(2f, 500f, 0f).clamped(400f, 300f, 600f, 800f))
        assertZoom(Zoom(2f, -100f, 0f), Zoom(2f, -500f, 90f).clamped(400f, 300f, 600f, 800f))
        assertZoom(Zoom(4f, 0f, 200f), Zoom(4f, 0f, 900f).clamped(150f, 300f, 600f, 800f))
    }

    @Test
    fun atFitOnlyADownwardDragMovesAndItSpringsBack() {
        assertZoom(Zoom(1f, 0f, 40f), Zoom(1f, 30f, 40f).clamped(400f, 300f, 600f, 800f))
        assertZoom(Zoom(1f, 0f, 0f), Zoom(1f, 0f, -40f).clamped(400f, 300f, 600f, 800f))
        assertZoom(Zoom(1f, 0f, 0f), Zoom(1f, 0f, 60f).settled())
        assertZoom(Zoom(2f, 5f, 60f), Zoom(2f, 5f, 60f).settled())
        assertEquals(125, Zoom(1.25f).percent)
    }

    @Test
    fun anUpgradingPreviewIsFittedAndALocalPictureNeverEnlarged() {
        assertEquals(600f to 337.5f, fittedSize(320f, 180f, 600f, 800f, enlarge = true))
        assertEquals(320f to 180f, fittedSize(320f, 180f, 600f, 800f, enlarge = false))
        assertEquals(400f to 800f, fittedSize(1000f, 2000f, 600f, 800f, enlarge = false))
        assertEquals(600f to 800f, fittedSize(0f, 0f, 600f, 800f, enlarge = true))
    }

    @Test
    fun aDoubleTapIsTwoTapsCloseInTimeAndPlace() {
        val first = Tap(10f, 10f, 1_000)
        assertTrue(isDoubleTap(first, Tap(20f, 20f, 1_250), 25f))
        assertFalse(isDoubleTap(first, Tap(20f, 20f, 1_300), 25f))
        assertFalse(isDoubleTap(first, Tap(40f, 10f, 1_100), 25f))
        assertFalse(isDoubleTap(null, first, 25f))
    }

    // `ImageView`'s tests: the preview stays until the original draws, and a stale attempt changes nothing.
    @Test
    fun theOriginalReplacesThePreviewOnlyForTheCurrentAttempt() {
        val start = ViewerProgress.start(upgrades = true)
        assertEquals(ViewerLoad.Loading, start.status)
        assertEquals(ViewerLoad.Ready, start.loaded(0).status)
        assertEquals(ViewerLoad.Ready, start.loaded(0).failed(0).status)
        val failed = start.failed(0)
        assertEquals(ViewerLoad.Failed, failed.status)
        val retried = failed.retry()
        assertEquals(ViewerProgress(ViewerLoad.Loading, 1), retried)
        assertEquals(retried, retried.loaded(0))
        assertEquals(retried, retried.failed(0))
        assertEquals(ViewerLoad.Ready, retried.loaded(1).status)
        assertEquals(ViewerLoad.Ready, ViewerProgress.start(upgrades = false).status)
    }
}
