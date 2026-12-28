package com.motranisoft.samt.feature.qibla

import android.content.Context
import android.hardware.Sensor
import android.hardware.SensorEvent
import android.hardware.SensorEventListener
import android.hardware.SensorManager
import kotlinx.coroutines.channels.awaitClose
import kotlinx.coroutines.flow.Flow
import kotlinx.coroutines.flow.callbackFlow
import kotlinx.coroutines.flow.conflate

/** What the sensors say now. [magneticHeading] is from magnetic north. */
data class CompassReading(
    val magneticHeading: Float,
    val tilt: Float,
    val needsCalibration: Boolean,
    val disturbed: Boolean,
)

private fun Context.sensors() = getSystemService(Context.SENSOR_SERVICE) as SensorManager

/** A rotation vector that knows north; the game rotation vector does not. */
private fun SensorManager.northSensor(): Sensor? =
    if (getDefaultSensor(Sensor.TYPE_MAGNETIC_FIELD) == null) {
        null
    } else {
        getDefaultSensor(Sensor.TYPE_ROTATION_VECTOR)
            ?: getDefaultSensor(Sensor.TYPE_GEOMAGNETIC_ROTATION_VECTOR)
    }

fun hasCompass(context: Context): Boolean = context.sensors().northSensor() != null

/** The sensors run only while this is collected. */
fun compassReadings(context: Context, screenRotation: () -> Int): Flow<CompassReading> = callbackFlow {
    val manager = context.sensors()
    val rotation = manager.northSensor()
    val magnet = manager.getDefaultSensor(Sensor.TYPE_MAGNETIC_FIELD)
    val matrix = FloatArray(9)
    var accuracy = SensorManager.SENSOR_STATUS_ACCURACY_HIGH
    var disturbed = false

    val listener = object : SensorEventListener {
        override fun onSensorChanged(event: SensorEvent) {
            if (event.sensor.type == Sensor.TYPE_MAGNETIC_FIELD) {
                accuracy = event.accuracy
                disturbed = isDisturbed(event.values)
                return
            }
            SensorManager.getRotationMatrixFromVector(matrix, event.values)
            trySend(
                CompassReading(
                    magneticHeading = headingOf(matrix, screenRotation()),
                    tilt = tiltOf(matrix),
                    needsCalibration = needsCalibration(accuracy, event.values.getOrElse(4) { -1f }),
                    disturbed = disturbed,
                ),
            )
        }

        override fun onAccuracyChanged(sensor: Sensor, value: Int) {
            if (sensor.type == Sensor.TYPE_MAGNETIC_FIELD) accuracy = value
        }
    }
    listOfNotNull(rotation, magnet).forEach {
        manager.registerListener(listener, it, SensorManager.SENSOR_DELAY_UI)
    }
    awaitClose { manager.unregisterListener(listener) }
}.conflate()
