// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.
package io.github.spetnaz971.directec.session

import android.content.Context
import android.hardware.Sensor
import android.hardware.SensorEvent
import android.hardware.SensorEventListener
import android.hardware.SensorManager
import android.view.Surface
import kotlin.math.hypot

/** Speeds in radians per second: to the right and down when they are positive. */
data class Turn(val yaw: Float, val pitch: Float)

/**
 * What a movement of the phone means for someone who looks at its screen. [rates] and [up]
 * are in the axes of the phone, [up] being the opposite of its weight. Turning around the
 * vertical looks aside whether the phone is held straight or laid flat.
 */
fun turnOf(rates: FloatArray, up: FloatArray?, rotation: Int): Turn {
    val (right, top) = when (rotation) {
        Surface.ROTATION_90 -> floatArrayOf(0f, -1f, 0f) to floatArrayOf(1f, 0f, 0f)
        Surface.ROTATION_180 -> floatArrayOf(-1f, 0f, 0f) to floatArrayOf(0f, -1f, 0f)
        Surface.ROTATION_270 -> floatArrayOf(0f, 1f, 0f) to floatArrayOf(-1f, 0f, 0f)
        else -> floatArrayOf(1f, 0f, 0f) to floatArrayOf(0f, 1f, 0f)
    }
    val length = up?.let { hypot(hypot(it[0], it[1]), it[2]) } ?: 0f
    val vertical = if (up != null && length > 0) FloatArray(3) { up[it] / length } else top
    val turn = Turn(yaw = -dot(rates, vertical), pitch = -dot(rates, right))
    // A phone held still never reads exactly zero.
    return if (hypot(turn.yaw, turn.pitch) < NOISE) Turn(0f, 0f) else turn
}

private fun dot(a: FloatArray, b: FloatArray) = a[0] * b[0] + a[1] * b[1] + a[2] * b[2]

private const val NOISE = 0.015f

/** Follows the movements of the phone. Belongs to the main thread. */
class Gyroscope(
    context: Context,
    private val rotation: () -> Int,
    /** The time since the last call is in seconds. */
    private val onTurn: (turn: Turn, seconds: Float) -> Unit,
) : SensorEventListener {
    private val sensors = context.getSystemService(SensorManager::class.java)
    private val gyroscope = sensors.getDefaultSensor(Sensor.TYPE_GYROSCOPE)
    private val gravity = sensors.getDefaultSensor(Sensor.TYPE_GRAVITY)
    private var up: FloatArray? = null
    private var last = 0L

    val exists: Boolean get() = gyroscope != null

    var isOn = false
        set(value) {
            if (value == field || gyroscope == null) return
            field = value
            last = 0
            if (value) {
                sensors.registerListener(this, gyroscope, PERIOD_US)
                gravity?.let { sensors.registerListener(this, it, SensorManager.SENSOR_DELAY_GAME) }
            } else {
                sensors.unregisterListener(this)
                onTurn(Turn(0f, 0f), 0f)
            }
        }

    override fun onSensorChanged(event: SensorEvent) {
        if (event.sensor.type == Sensor.TYPE_GRAVITY) {
            up = event.values.copyOf(3)
            return
        }
        val seconds = if (last == 0L) 0f else ((event.timestamp - last) / 1e9f).coerceIn(0f, LONGEST_S)
        last = event.timestamp
        onTurn(turnOf(event.values, up, rotation()), seconds)
    }

    override fun onAccuracyChanged(sensor: Sensor, accuracy: Int) = Unit

    private companion object {
        /** The fastest Android gives without a permission. */
        const val PERIOD_US = 5_000
        const val LONGEST_S = 0.05f
    }
}
