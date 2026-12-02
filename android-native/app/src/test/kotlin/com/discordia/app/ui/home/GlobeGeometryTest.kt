package com.discordia.app.ui.home

import com.discordia.app.model.GeoPoint
import java.io.File
import kotlin.math.abs
import kotlin.math.cos
import kotlin.math.sin
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

class GlobeGeometryTest {
    private val land: ByteArray =
        File(System.getProperty("discordia.globeLand") ?: "../../client/assets/globe-land.bin").readBytes()

    @Test
    fun geographicCoordinatesRoundTripThroughTheVisibleHemisphere() {
        for (geo in listOf(GeoPoint(0.0, 0.0), GeoPoint(-33.9, 151.2), GeoPoint(89.0, -170.0))) {
            val (p, focus) = GlobeGeometry.coordinates(geo)!!
            val x = p.x * cos(focus.yaw) + p.z * sin(focus.yaw)
            val z = -p.x * sin(focus.yaw) + p.z * cos(focus.yaw)
            val y = p.y * cos(focus.pitch) - z * sin(focus.pitch)
            val back = GlobeGeometry.placeAt(100.0 + 90.0 * x, 100.0 - 90.0 * y, 100.0, 100.0, 90.0, focus.yaw, focus.pitch)
            assertEquals(GlobeGeometry.coarse(geo), back)
        }
    }

    @Test
    fun landPointsAreBoundedAndOnTheUnitSphere() {
        // The Rust test's counts: the original Canvas globe's Natural Earth mask and sampling.
        assertEquals(GlobeGeometry.LAND_BYTES, land.size)
        for ((radius, count) in listOf(20.0 to 429, 130.0 to 1472, 1_000_000.0 to 2588)) {
            val points = GlobeGeometry.dots(radius, land)
            assertEquals(count, points.size)
            for (p in points) assertTrue(abs(p.x * p.x + p.y * p.y + p.z * p.z - 1.0) < 1e-12)
        }
        assertTrue(GlobeGeometry.dots(Double.NaN, land).isEmpty())
        assertNull(GlobeGeometry.coordinates(GeoPoint(91.0, 0.0)))
        assertNull(GlobeGeometry.placeAt(101.0, 0.0, 0.0, 0.0, 100.0, 0.0, 0.0))
        assertNull(GlobeGeometry.placeAt(0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0))
    }

    @Test
    fun coarseRoundsHalvesAwayFromZeroAndRefusesTheImpossible() {
        assertEquals(GeoPoint(17.4, -62.8), GlobeGeometry.coarse(GeoPoint(17.35, -62.75)))
        assertEquals(GeoPoint(0.0, 0.0), GlobeGeometry.coarse(GeoPoint(-0.04, -0.01)))
        assertNull(GlobeGeometry.coarse(GeoPoint(0.0, 180.5)))
        assertNull(GlobeGeometry.coarse(GeoPoint(Double.POSITIVE_INFINITY, 0.0)))
    }

    @Test
    fun aPointReadsAsABearing() {
        assertEquals("17.3°N 62.7°W", GlobeGeometry.describe(GeoPoint(17.3, -62.7)))
        assertEquals("33.9°S 151.2°E", GlobeGeometry.describe(GeoPoint(-33.9, 151.2)))
        assertEquals("0.0°N 0.0°E", GlobeGeometry.describe(GeoPoint(0.0, 0.0)))
    }

    @Test
    fun aFocusedPointIsDrawnAtTheMiddleFacingTheViewer() {
        val (p, focus) = GlobeGeometry.coordinates(GeoPoint(35.7, 139.7))!!
        val at = GlobeGeometry.project(focus.yaw, focus.pitch, 50.0, 60.0, 40.0, p)
        assertEquals(50.0, at.sx, 1e-9)
        assertEquals(60.0, at.sy, 1e-9)
        assertEquals(1.0, at.z, 1e-9)
    }

    @Test
    fun wrapKeepsAnAngleInOneTurn() {
        assertEquals(0.0, GlobeGeometry.wrap(2 * Math.PI), 1e-12)
        assertEquals(-Math.PI, GlobeGeometry.wrap(Math.PI), 1e-12)
        assertEquals(1.0, GlobeGeometry.wrap(1.0 - 4 * Math.PI), 1e-12)
    }

    /** `scripts/test-globe.mjs`: on a phone an idle globe asks for no frames at all. */
    @Test
    fun anIdleGlobeStopsRequestingFrames() {
        assertFalse(GlobeMotion().step())
    }

    @Test
    fun dragInertiaSettles() {
        val motion = GlobeMotion()
        motion.press()
        motion.drag(30.0, 10.0, 100.0)
        assertFalse(motion.release())
        var frames = 0
        while (motion.step()) frames++
        assertTrue(frames in 1..200)
    }

    @Test
    fun aPinFocusEasesThereAndStops() {
        val motion = GlobeMotion()
        motion.focus(Focus(yaw = 2.0, pitch = -0.5))
        var frames = 0
        while (motion.step()) frames++
        assertTrue(frames in 1..200)
        assertEquals(2.0, motion.yaw, 0.01)
        assertEquals(-0.5, motion.pitch, 0.01)
    }

    @Test
    fun aPressThatBarelyMovesIsATap() {
        val motion = GlobeMotion()
        motion.press()
        motion.drag(2.0, 1.0, 100.0)
        assertTrue(motion.release())
    }

    @Test
    fun pitchStopsShortOfThePoles() {
        val motion = GlobeMotion()
        motion.press()
        motion.drag(0.0, 1000.0, 100.0)
        motion.release()
        motion.step()
        assertEquals(1.25, motion.pitch, 1e-12)
    }
}
