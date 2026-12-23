// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.
package io.github.spetnaz971.directec

import io.github.spetnaz971.directec.session.Heat
import io.github.spetnaz971.directec.session.SteadySpeed
import io.github.spetnaz971.directec.session.Step
import io.github.spetnaz971.directec.session.ladderOf
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test
import kotlin.math.roundToInt

class SteadySpeedTest {
    private val rates = listOf(144, 72, 48, 36)

    /**
     * A phone that warms towards what its game asks, and that slows down by itself at 100
     * until it is back under 88. [power] is the heat added by 100 images drawn per second.
     */
    private inner class Phone(private val power: Double, private val isSteady: Boolean, private val fastest: Double = 110.0) {
        var heat = 45.0
        var drops = 0
        val shown = mutableListOf<Double>()
        val steps = mutableListOf<Step?>()
        private var isThrottled = false
        private val speed = SteadySpeed(rates)

        fun play(seconds: Int) = apply {
            repeat(seconds) {
                val step = if (isSteady) speed.update(steps.size * 1000L, Heat(heat.roundToInt()), shown.lastOrNull() ?: 0.0, 0, 1) else null
                val able = if (isThrottled) fastest * 0.35 else fastest
                val drawn = minOf(able, step?.drawn?.toDouble() ?: 144.0)
                shown += drawn * (step?.images ?: 1)
                steps += step
                // Generating images is work too.
                val work = drawn + if (step?.images == 2) 6 else 0
                heat += (45 + power * work / 100 - heat) / 60
                if (heat >= 100 && !isThrottled) drops++
                if (heat >= 100) isThrottled = true else if (heat < 88) isThrottled = false
            }
        }
    }

    @Test
    fun `a hot game settles instead of falling at once`() {
        for (power in listOf(60.0, 75.0, 95.0)) {
            val alone = Phone(power, isSteady = false).play(3600)
            assertTrue("$power: ${alone.drops}", alone.drops >= 5)
            val steady = Phone(power, isSteady = true).play(3600)
            assertEquals("$power", 0, steady.drops)
            // Once it is warm, what is displayed never falls as low as when the phone decides.
            assertTrue("$power", steady.shown.drop(600).min() > alone.shown.min())
            val changes = steady.steps.drop(1200).zipWithNext().count { (one, next) -> one != next }
            assertTrue("$power: $changes changes in 40 min", changes <= 8)
        }
    }

    @Test
    fun `a cool phone keeps the choice of the player`() {
        val phone = Phone(30.0, isSteady = true).play(3600)
        assertTrue(phone.steps.all { it == null })
    }

    @Test
    fun `images are generated when the game draws few`() {
        assertEquals(listOf(Step(144, 1), Step(72, 1), Step(48, 1), Step(72, 2)), ladderOf(rates, 1))
        assertEquals(listOf(Step(120, 1), Step(60, 1), Step(40, 1), Step(60, 2)), ladderOf(listOf(120, 60, 40, 30), 1))
        assertEquals(listOf(Step(60, 1), Step(60, 2)), ladderOf(listOf(60, 30, 20, 15), 1))
        // The choice of the player is kept.
        assertEquals(listOf(Step(144, 2), Step(72, 2)), ladderOf(rates, 2))
        assertEquals(listOf(Step(144, 4)), ladderOf(rates, 4))
    }

    /** The step after [seconds] at this heat. */
    private fun SteadySpeed.after(from: Int, seconds: Int, heat: Heat, fps: Double, wanted: Int = 0, images: Int = 1): Step? {
        var step: Step? = null
        for (second in from until from + seconds) step = update(second * 1000L, heat, fps, wanted, images)
        return step
    }

    @Test
    fun `only a step that changes something is taken`() {
        // 72 would change nothing for a game that draws 60 images.
        assertEquals(Step(48, 1), SteadySpeed(rates).after(0, 5, Heat(93), fps = 60.0))
        assertEquals(Step(72, 2), SteadySpeed(rates).after(0, 5, Heat(93), fps = 47.0))
        // Nothing left to give up: the game is already slow.
        assertNull(SteadySpeed(rates).after(0, 600, Heat(99), fps = 28.0))
        assertNull(SteadySpeed(rates).after(0, 600, Heat(93), fps = 36.0, wanted = 36))
        // Never more on the screen than what the player chose.
        assertEquals(Step(36, 1), SteadySpeed(rates).after(0, 5, Heat(93), fps = 48.0, wanted = 48))
    }

    @Test
    fun `another choice of the player starts over`() {
        val speed = SteadySpeed(rates)
        assertEquals(Step(72, 1), speed.after(0, 5, Heat(93), fps = 140.0))
        assertEquals(Step(72, 1), speed.after(5, 5, Heat(85), fps = 72.0))
        assertNull(speed.after(10, 2, Heat(85), fps = 48.0, wanted = 48))
        assertNull(speed.after(12, 2, Heat(85), fps = 144.0, images = 2))
    }

    @Test
    fun `nothing is decided without a measure`() {
        val speed = SteadySpeed(rates)
        assertNull(speed.after(0, 60, Heat(), fps = 140.0))
        assertEquals(Step(72, 1), speed.after(60, 5, Heat(93), fps = 140.0))
        assertEquals(Step(72, 1), speed.after(65, 600, Heat(), fps = 72.0))
        speed.release()
        assertNull(speed.after(700, 5, Heat(), fps = 140.0))
    }

    @Test
    fun `the battery is spared while it is filled`() {
        val hot = Heat(60, chargingBattery = 41.0)
        val speed = SteadySpeed(rates)
        assertEquals(Step(72, 1), speed.after(0, 5, hot, fps = 140.0))
        // It takes minutes to cool: the next step waits for the effect of this one.
        assertEquals(Step(72, 1), speed.after(5, 100, hot, fps = 72.0))
        assertEquals(Step(48, 1), speed.after(105, 60, hot, fps = 72.0))
        // Unplugged, only the chip counts.
        assertEquals(Step(72, 1), speed.after(165, 60, Heat(60), fps = 48.0))
        assertNull(SteadySpeed(rates).after(0, 600, Heat(60, chargingBattery = 39.0), fps = 140.0))
    }
}
