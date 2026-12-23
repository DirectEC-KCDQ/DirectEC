// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.
package io.github.spetnaz971.directec.session

import android.os.Build
import android.os.CombinedVibration
import android.os.VibrationAttributes
import android.os.VibrationEffect
import android.os.VibratorManager
import io.github.spetnaz971.directec.data.RumbleTarget
import kotlin.math.roundToInt

/** Strengths of the heavy and of the light motor. */
data class Rumble(val low: Int, val high: Int)

/** Something that vibrates. Strengths go from 0 to 255. */
interface Motor {
    fun vibrate(rumble: Rumble, milliseconds: Long)

    fun stop()
}

/** Who holds a controller of the game. The one drawn on the screen has no motor. */
class Seat(val motor: Motor?)

/**
 * Sends the vibrations of the game to the right hands.
 *
 * As on Windows, a game sets a strength that lasts until it sets another one. Android only
 * knows vibrations that end: they are started again before that.
 */
class Vibrations(private val phone: Motor?, private val seatOf: (slot: Int) -> Seat?) {
    private class Playing(val rumble: Rumble, val since: Long)

    private val playing = mutableMapOf<Motor, Playing>()

    /** What the game asked last, from 0 to 65535, for each controller. */
    var orders = emptyMap<Int, Rumble>()
    var target = RumbleTarget.Auto

    /** In hundredths. */
    var strength = 100

    /** Nothing vibrates while the player is elsewhere, and it comes back after. */
    var isPaused = false

    /** To be called after each change, and from time to time. [now] is in milliseconds. */
    fun update(now: Long) {
        val wanted = if (isPaused) emptyMap() else wanted()
        for (motor in playing.keys - wanted.keys) {
            motor.stop()
            playing -= motor
        }
        for ((motor, rumble) in wanted) {
            val current = playing[motor]
            if (current?.rumble == rumble && now - current.since < AGAIN_MS) continue
            motor.vibrate(rumble, EFFECT_MS)
            playing[motor] = Playing(rumble, now)
        }
    }

    /** Lets the player feel the strength. */
    fun test(motor: Motor) {
        val full = scaled(FULL)
        if (full > 0) motor.vibrate(Rumble(full, full), TEST_MS)
    }

    private fun wanted(): Map<Motor, Rumble> {
        val all = mutableMapOf<Motor, Rumble>()
        for ((slot, order) in orders) {
            val rumble = Rumble(scaled(order.low), scaled(order.high))
            if (rumble == SILENCE) continue
            // A controller that left will never be told to stop.
            val seat = seatOf(slot) ?: continue
            for (motor in motorsFor(seat)) {
                all.merge(motor, rumble) { a, b -> Rumble(maxOf(a.low, b.low), maxOf(a.high, b.high)) }
            }
        }
        return all
    }

    private fun motorsFor(seat: Seat): List<Motor> = when (target) {
        RumbleTarget.Auto -> listOfNotNull(seat.motor ?: phone)
        RumbleTarget.Controller -> listOfNotNull(seat.motor)
        RumbleTarget.Phone -> listOfNotNull(phone)
        RumbleTarget.Both -> listOfNotNull(seat.motor, phone)
        RumbleTarget.Off -> emptyList()
    }

    private fun scaled(value: Int): Int {
        val scaled = value.coerceIn(0, FULL) / FULL.toFloat() * MAX_AMPLITUDE * strength / 100
        // The weakest vibrations must not disappear.
        return if (scaled > 0) scaled.roundToInt().coerceIn(1, MAX_AMPLITUDE) else 0
    }

    private companion object {
        val SILENCE = Rumble(0, 0)
        const val FULL = 0xFFFF
        const val MAX_AMPLITUDE = 255
        const val EFFECT_MS = 10_000L
        const val AGAIN_MS = 8_000L
        const val TEST_MS = 400L
    }
}

/** The motors of a controller or of the phone. */
class AndroidMotor private constructor(private val manager: VibratorManager) : Motor {
    override fun vibrate(rumble: Rumble, milliseconds: Long) {
        val ids = manager.vibratorIds.toList()
        // The first motor of a controller is the heavy one.
        val strengths = if (ids.size == 1) listOf(maxOf(rumble.low, rumble.high)) else listOf(rumble.low, rumble.high)
        val effect = CombinedVibration.startParallel()
        var isSilent = true
        for ((id, strength) in ids.zip(strengths)) {
            val amplitude = when {
                manager.getVibrator(id).hasAmplitudeControl() -> strength
                // All or nothing: a faint vibration would be a violent one.
                strength >= WEAK -> VibrationEffect.DEFAULT_AMPLITUDE
                else -> 0
            }
            if (amplitude == 0) continue
            effect.addVibrator(id, VibrationEffect.createOneShot(milliseconds, amplitude))
            isSilent = false
        }
        when {
            isSilent -> manager.cancel()
            // The setting of Android for touch does not concern games.
            Build.VERSION.SDK_INT >= 33 ->
                manager.vibrate(effect.combine(), VibrationAttributes.createForUsage(VibrationAttributes.USAGE_MEDIA))
            else -> manager.vibrate(effect.combine())
        }
    }

    override fun stop() = manager.cancel()

    companion object {
        private const val WEAK = 26

        /** Null if nothing vibrates there. */
        fun of(manager: VibratorManager?): Motor? = manager?.takeIf { it.vibratorIds.isNotEmpty() }?.let(::AndroidMotor)
    }
}
