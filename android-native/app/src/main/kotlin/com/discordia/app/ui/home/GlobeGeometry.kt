package com.discordia.app.ui.home

import com.discordia.app.model.GeoPoint
import kotlin.math.PI
import kotlin.math.abs
import kotlin.math.asin
import kotlin.math.atan2
import kotlin.math.cos
import kotlin.math.floor
import kotlin.math.sign
import kotlin.math.sin
import kotlin.math.sqrt
import kotlin.math.truncate

data class SpherePoint(val x: Double, val y: Double, val z: Double)

/** The yaw and pitch that bring a point to the middle of the disc. */
data class Focus(val yaw: Double, val pitch: Double)

/** Where a sphere point lands on screen, and how far it faces the viewer (negative: behind). */
data class Projected(val sx: Double, val sy: Double, val z: Double)

/** `globe_geometry.rs`, and `project`/`wrap` from `globe.js`. Pure math, so it is unit-tested. */
object GlobeGeometry {
    /** `globe-land.bin`: one bit per whole degree, 180 rows from the north by 360 columns from −180°. */
    const val LAND_BYTES = 8100

    private const val TAU = PI * 2

    /** `GeoPoint::coarse`: finite and in range, rounded to a tenth of a degree (trap 25). */
    fun coarse(point: GeoPoint): GeoPoint? {
        fun ok(value: Double, max: Double) = value.isFinite() && abs(value) <= max
        if (!ok(point.lat, 90.0) || !ok(point.lon, 180.0)) return null
        return GeoPoint(tenth(point.lat), tenth(point.lon))
    }

    // Rust rounds halves away from zero; `+ 0.0` turns -0.0 into 0.0, which a data class compares unequal.
    private fun tenth(value: Double): Double = roundAway(value * 10.0) / 10.0 + 0.0

    private fun roundAway(value: Double): Double {
        val whole = truncate(value)
        return if (abs(value - whole) >= 0.5) whole + sign(value) else whole
    }

    private fun degrees(radians: Double) = radians * (180.0 / PI)

    private fun radians(degrees: Double) = degrees * (PI / 180.0)

    fun coordinates(point: GeoPoint): Pair<SpherePoint, Focus>? {
        coarse(point) ?: return null
        val lat = radians(point.lat)
        val lon = radians(point.lon)
        return SpherePoint(cos(lat) * cos(lon), sin(lat), -cos(lat) * sin(lon)) to Focus(-PI / 2 - lon, lat)
    }

    /** The land points for a globe of [radius] px: more on a bigger one, between 1500 and 9000 samples. */
    fun dots(radius: Double, land: ByteArray): List<SpherePoint> {
        if (!radius.isFinite() || radius <= 0.0 || land.size < LAND_BYTES) return emptyList()
        val count = roundAway(radius * radius * 0.3).coerceIn(1500.0, 9000.0).toInt()
        val golden = PI * (3.0 - sqrt(5.0))
        val out = ArrayList<SpherePoint>(count / 3)
        for (i in 0 until count) {
            val y = 1.0 - (2 * i + 1).toDouble() / count
            val radial = sqrt(1.0 - y * y)
            val angle = golden * i
            val point = SpherePoint(cos(angle) * radial, y, sin(angle) * radial)
            val lat = degrees(asin(y))
            val lon = degrees(atan2(-point.z, point.x))
            val row = floor(90.0 - lat).coerceIn(0.0, 179.0).toInt()
            val col = floor(lon + 180.0).coerceIn(0.0, 359.0).toInt()
            val bit = row * 360 + col
            if ((land[bit / 8].toInt() shr (bit % 8)) and 1 != 0) out.add(point)
        }
        return out
    }

    /** `PlaceRequest::point`: the place under a tap at ([sx], [sy]) on a disc centred at ([cx], [cy]). */
    fun placeAt(sx: Double, sy: Double, cx: Double, cy: Double, radius: Double, yaw: Double, pitch: Double): GeoPoint? {
        if (radius <= 0.0 || !listOf(sx, sy, cx, cy, radius, yaw, pitch).all { it.isFinite() }) return null
        val x = (sx - cx) / radius
        val y = -(sy - cy) / radius
        val d = x * x + y * y
        if (d > 1.0) return null
        val z = sqrt(1.0 - d)
        val y0 = y * cos(pitch) + z * sin(pitch)
        val z1 = -y * sin(pitch) + z * cos(pitch)
        val x0 = x * cos(yaw) - z1 * sin(yaw)
        val z0 = x * sin(yaw) + z1 * cos(yaw)
        return coarse(GeoPoint(degrees(asin(y0.coerceIn(-1.0, 1.0))), degrees(atan2(-z0, x0))))
    }

    /** Yaw about the vertical axis, then pitch about the screen's horizontal. */
    fun project(yaw: Double, pitch: Double, cx: Double, cy: Double, radius: Double, p: SpherePoint): Projected {
        val cyaw = cos(yaw)
        val syaw = sin(yaw)
        val cp = cos(pitch)
        val sp = sin(pitch)
        val x1 = p.x * cyaw + p.z * syaw
        val z1 = -p.x * syaw + p.z * cyaw
        val y2 = p.y * cp - z1 * sp
        val z2 = p.y * sp + z1 * cp
        return Projected(cx + radius * x1, cy - radius * y2, z2)
    }

    /** Into [−π, π). */
    fun wrap(angle: Double): Double = angle - TAU * floor((angle + PI) / TAU)

    /** `describe`: `17.3°N 62.7°W`, the way a place is read back. */
    fun describe(point: GeoPoint): String {
        val ns = if (point.lat < 0.0) 'S' else 'N'
        val ew = if (point.lon < 0.0) 'W' else 'E'
        return String.format(java.util.Locale.ROOT, "%.1f°%c %.1f°%c", abs(point.lat), ns, abs(point.lon), ew)
    }
}

/**
 * `globe.js`'s motion on a phone: a drag spins it, a release coasts and settles, a focus eases there.
 * No idle spin or pulse: `animate` is off under `.dxf-platform-mobile`, so an idle globe asks for no frames.
 */
class GlobeMotion {
    var yaw = -1.2
        private set
    var pitch = 0.35
        private set
    private var velocity = 0.0
    private var target: Focus? = null
    private var dragging = false
    private var moved = 0.0

    fun press() {
        dragging = true
        moved = 0.0
        target = null
        velocity = 0.0
    }

    fun drag(dx: Double, dy: Double, radius: Double) {
        if (!dragging || radius <= 0.0) return
        moved += abs(dx) + abs(dy)
        yaw += dx / radius
        pitch += dy / radius
        velocity = dx / radius * 0.6
    }

    /** True when the press barely moved, so it counts as a tap on whatever is under it. */
    fun release(): Boolean {
        dragging = false
        return moved <= TAP_SLOP
    }

    fun focus(on: Focus) {
        target = on
    }

    /** One frame; true while another is wanted. */
    fun step(): Boolean {
        val goal = target
        if (goal != null) {
            val dy = GlobeGeometry.wrap(goal.yaw - yaw)
            val dp = goal.pitch - pitch
            yaw += dy * 0.1
            pitch += dp * 0.1
            if (abs(dy) < 0.002 && abs(dp) < 0.002) target = null
        } else if (!dragging) {
            yaw += velocity
            velocity *= 0.94
            if (abs(velocity) < 0.0002) velocity = 0.0
        }
        pitch = pitch.coerceIn(-1.25, 1.25)
        yaw = GlobeGeometry.wrap(yaw)
        return target != null || (!dragging && velocity != 0.0)
    }

    private companion object {
        const val TAP_SLOP = 4.0
    }
}
