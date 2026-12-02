package com.discordia.app.platform

import org.junit.Assert.assertEquals
import org.junit.Test

class CaptureGeometryTest {
    @Test
    fun aScreenKeepsItsShapeInsideTheBudgetEitherWayRound() {
        assertEquals(576 to 1280, CaptureGeometry.fit(1080, 2400, 1280, 720))
        assertEquals(1280 to 576, CaptureGeometry.fit(2400, 1080, 1280, 720))
    }

    @Test
    fun aSmallScreenIsNeverScaledUpAndSizesStayEven() {
        assertEquals(640 to 480, CaptureGeometry.fit(640, 480, 1920, 1080))
        assertEquals(2 to 2, CaptureGeometry.fit(3, 3, 1280, 720))
        val (w, h) = CaptureGeometry.fit(1081, 2401, 1280, 720)
        assertEquals(0 to 0, w % 2 to h % 2)
    }
}
