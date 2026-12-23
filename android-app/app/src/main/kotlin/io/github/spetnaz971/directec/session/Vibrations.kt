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

data class Rumble(val low: Int, val high: Int)

interface Motor {
    fun vibrate(rumble: Rumble, milliseconds: Long)

    fun stop()
}

class Seat(val motor: Motor?)

class Vibrations(private val phone: Motor?, private val seatOf: (slot: Int) -> Seat?) {
    private class Playing(val rumble: Rumble, val since: Long)

    private val playing = mutableMapOf<Motor, Playing>()

    var orders = emptyMap<Int, Rumble>()
    var target = RumbleTarget.Auto

    var strength = 100

    var isPaused = false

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

    fun test(motor: Motor) {
        val full = scaled(FULL)
        if (full > 0) motor.vibrate(Rumble(full, full), TEST_MS)
    }

    private fun wanted(): Map<Motor, Rumble> {
        val all = mutableMapOf<Motor, Rumble>()
        for ((slot, order) in orders) {
            val rumble = Rumble(scaled(order.low), scaled(order.high))
            if (rumble == SILENCE) continue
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

class AndroidMotor private constructor(private val manager: VibratorManager) : Motor {
    override fun vibrate(rumble: Rumble, milliseconds: Long) {
        val ids = manager.vibratorIds.toList()
        val strengths = if (ids.size == 1) listOf(maxOf(rumble.low, rumble.high)) else listOf(rumble.low, rumble.high)
        val effect = CombinedVibration.startParallel()
        var isSilent = true
        for ((id, strength) in ids.zip(strengths)) {
            val amplitude = when {
                manager.getVibrator(id).hasAmplitudeControl() -> strength
                strength >= WEAK -> VibrationEffect.DEFAULT_AMPLITUDE
                else -> 0
            }
            if (amplitude == 0) continue
            effect.addVibrator(id, VibrationEffect.createOneShot(milliseconds, amplitude))
            isSilent = false
        }
        when {
            isSilent -> manager.cancel()
            Build.VERSION.SDK_INT >= 33 ->
                manager.vibrate(effect.combine(), VibrationAttributes.createForUsage(VibrationAttributes.USAGE_MEDIA))
            else -> manager.vibrate(effect.combine())
        }
    }

    override fun stop() = manager.cancel()

    companion object {
        private const val WEAK = 26

        fun of(manager: VibratorManager?): Motor? = manager?.takeIf { it.vibratorIds.isNotEmpty() }?.let(::AndroidMotor)
    }
}
