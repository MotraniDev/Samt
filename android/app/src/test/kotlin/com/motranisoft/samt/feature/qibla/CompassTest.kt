package com.motranisoft.samt.feature.qibla

import com.motranisoft.samt.core.Core
import kotlinx.coroutines.runBlocking
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test
import org.junit.rules.TemporaryFolder

class CompassTest {
    @get:Rule
    val folder = TemporaryFolder()

    // Device to world (east, north, up), row by row, as SensorManager gives it.
    private val flatFacingNorth = floatArrayOf(1f, 0f, 0f, 0f, 1f, 0f, 0f, 0f, 1f)
    private val flatFacingEast = floatArrayOf(0f, 1f, 0f, -1f, 0f, 0f, 0f, 0f, 1f)
    private val uprightFacingNorth = floatArrayOf(1f, 0f, 0f, 0f, 0f, -1f, 0f, 1f, 0f)

    @Test
    fun `the heading is where the top of the screen points`() {
        assertEquals(0f, headingOf(flatFacingNorth, 0), 0.01f)
        assertEquals(90f, headingOf(flatFacingEast, 0), 0.01f)
    }

    @Test
    fun `a rotated screen has another side on top`() {
        // Turned a quarter anticlockwise, the phone's right side is up.
        assertEquals(90f, headingOf(flatFacingNorth, 90), 0.01f)
        assertEquals(180f, headingOf(flatFacingNorth, 180), 0.01f)
        assertEquals(270f, headingOf(flatFacingNorth, 270), 0.01f)
    }

    @Test
    fun `tilt is the angle from lying flat`() {
        assertEquals(0f, tiltOf(flatFacingNorth), 0.01f)
        assertEquals(90f, tiltOf(uprightFacingNorth), 0.01f)
    }

    @Test
    fun `true north adds the declination`() {
        assertEquals(12f, trueHeading(10f, 2f), 0.01f)
        assertEquals(358f, trueHeading(1f, -3f), 0.01f)
    }

    @Test
    fun `the turn to the qibla is the short way round`() {
        assertEquals(20f, turnTo(bearing = 10f, heading = 350f), 0.01f)
        assertEquals(-20f, turnTo(bearing = 350f, heading = 10f), 0.01f)
        assertEquals(180f, turnTo(bearing = 180f, heading = 0f), 0.01f)
    }

    @Test
    fun `smoothing crosses north without going round`() {
        assertEquals(0f, smoothed(359f, 1f, 0.5f), 0.01f)
        assertEquals(12f, smoothed(10f, 20f, 0.2f), 0.01f)
    }

    @Test
    fun `an unsure or disturbed sensor is reported`() {
        assertTrue(needsCalibration(accuracy = 1, errorRadians = -1f))
        assertTrue(needsCalibration(accuracy = 3, errorRadians = 0.6f))
        assertFalse(needsCalibration(accuracy = 3, errorRadians = -1f))
        assertFalse(needsCalibration(accuracy = 2, errorRadians = 0.1f))
        assertTrue(isDisturbed(floatArrayOf(90f, 0f, 0f)))
        assertTrue(isDisturbed(floatArrayOf(5f, 5f, 5f)))
        assertFalse(isDisturbed(floatArrayOf(20f, 30f, 20f)))
    }

    @Test
    fun `the qibla of the default location is read from the bridge`() = runBlocking {
        val qibla = Core(folder.root.resolve("settings.json").absolutePath).qibla()
        assertEquals("E", qibla.octant)
        assertTrue(qibla.bearing in 90f..100f)
        assertFalse(qibla.atKaaba)
    }
}
