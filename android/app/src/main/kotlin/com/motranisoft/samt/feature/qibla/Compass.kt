package com.motranisoft.samt.feature.qibla

import kotlin.math.acos
import kotlin.math.atan2
import kotlin.math.sqrt

/*
 * The arithmetic of the compass, apart from the sensors. Angles are degrees clockwise.
 * A rotation matrix maps the phone's axes to the world's (east, north, up), row by row.
 */

/** The estimated error above which the heading is not to be trusted: about 20 degrees. */
private const val MAX_ERROR_RADIANS = 0.35f

/** `SensorManager.SENSOR_STATUS_ACCURACY_LOW`; unreliable is below it. */
private const val ACCURACY_LOW = 1

/** The earth's field, in microtesla; outside it something nearby is pulling the needle. */
private val EARTH_FIELD = 25f..65f

fun normalized(degrees: Float): Float = ((degrees % 360f) + 360f) % 360f

/**
 * Where the top of the screen points, from magnetic north. [screenRotation] is how far the
 * display is turned from its natural position: 0, 90, 180 or 270.
 */
fun headingOf(matrix: FloatArray, screenRotation: Int): Float {
    // The direction, in the phone's axes, that is up on the screen.
    val (x, y) = when (screenRotation) {
        90 -> 1 to 0
        180 -> 0 to -1
        270 -> -1 to 0
        else -> 0 to 1
    }
    val east = matrix[0] * x + matrix[1] * y
    val north = matrix[3] * x + matrix[4] * y
    return normalized(Math.toDegrees(atan2(east, north).toDouble()).toFloat())
}

/** The angle between the screen and the ground. */
fun tiltOf(matrix: FloatArray): Float = Math.toDegrees(acos(matrix[8].coerceIn(-1f, 1f)).toDouble()).toFloat()

fun trueHeading(magnetic: Float, declination: Float): Float = normalized(magnetic + declination)

/** How far to turn to face [bearing]: positive is to the right, at most 180 either way. */
fun turnTo(bearing: Float, heading: Float): Float {
    val turn = normalized(bearing - heading)
    return if (turn > 180f) turn - 360f else turn
}

/** A step of [share] from [previous] towards [next], the short way round. */
fun smoothed(previous: Float, next: Float, share: Float): Float =
    normalized(previous + turnTo(next, previous) * share)

/** [errorRadians] is the sensor's own estimate, negative when it gives none. */
fun needsCalibration(accuracy: Int, errorRadians: Float): Boolean =
    accuracy <= ACCURACY_LOW || errorRadians > MAX_ERROR_RADIANS

fun isDisturbed(field: FloatArray): Boolean =
    sqrt(field[0] * field[0] + field[1] * field[1] + field[2] * field[2]) !in EARTH_FIELD
