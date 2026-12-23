// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.
package io.github.spetnaz971.directec.session

/** [limit] is in displayed images per second, [images] how many of them for each one the game draws. */
data class Step(val limit: Int, val images: Int) {
    val drawn: Int get() = limit / images
}

/**
 * Keeps the phone under the heat at which it slows itself down, which it does a lot and at
 * once. The game gives up a little at a time, before that, until the heat no longer rises.
 * When it draws few images, Opti'FrameGen makes the others.
 *
 * Android lets no application choose the speed of the chip nor stop the charge: what the
 * game asks of the phone is the only thing that can change. [HeatGuard] stays behind, for
 * what this could not avoid.
 *
 * [rates] are those the screen can keep, from the highest.
 */
class SteadySpeed(private val rates: List<Int>) {
    /** Null while the choice of the player stands. */
    var step: Step? = null
        private set
    private val chip = Watched(target = 90.0, cool = 82.0, lowerEvery = 20_000)

    /** Hot and being filled is the worst for a battery, which takes minutes to warm or cool. */
    private val battery = Watched(HOT_BATTERY, cool = 38.0, lowerEvery = 120_000)
    private var changedAt: Long? = null
    private var hasRaised = false
    private var patience = RAISE_EVERY_MS
    private var ladder = emptyList<Step>()

    /**
     * To be called about once per second. [now] is in milliseconds, [fps] what is displayed,
     * [wanted] the limit of the player, 0 for none, and [images] what they chose to have
     * generated. Returns the step to apply, if any.
     */
    fun update(now: Long, heat: Heat, fps: Double, wanted: Int, images: Int): Step? {
        val possible = ladderOf(rates.filter { wanted == 0 || it <= wanted }, images)
        if (possible != ladder) {
            // Another choice of the player: what was learned no longer counts.
            release()
            ladder = possible
        }
        chip.add(now, heat.share?.toDouble())
        battery.add(now, heat.chargingBattery)
        decide(now, fps, wanted, images)
        return step?.takeIf { isUseful(it, wanted, images) }
    }

    fun release() {
        step = null
        chip.clear()
        battery.clear()
        changedAt = null
        hasRaised = false
        patience = RAISE_EVERY_MS
    }

    private fun decide(now: Long, fps: Double, wanted: Int, images: Int) {
        val quiet = changedAt?.let { now - it } ?: Long.MAX_VALUE
        val all = listOf(chip, battery)
        if (all.any { it.isHot && quiet >= it.lowerEvery }) {
            lower(now, fps, wanted, images)
        } else if (step != null && all.none { it.isWarm } && all.any { it.isKnown } && quiet >= patience) {
            step = ladder.lastOrNull { it.drawn > step!!.drawn && isUseful(it, wanted, images) }
            hasRaised = true
            changedAt = now
        }
    }

    /** From the choice of the player up, a step changes nothing. */
    private fun isUseful(step: Step, wanted: Int, images: Int): Boolean =
        if (wanted == 0) step.drawn < rates.first() / images else step.drawn < wanted / images

    private fun lower(now: Long, fps: Double, wanted: Int, images: Int) {
        val drawn = fps / (step?.images ?: images)
        // A limit the game does not reach would change nothing.
        val reached = if (drawn >= 1) drawn * REACHED else Double.MAX_VALUE
        val chosen = if (wanted > 0) (wanted / images).toDouble() else Double.MAX_VALUE
        val current = minOf(reached, chosen, step?.drawn?.toDouble() ?: Double.MAX_VALUE)
        val next = ladder.firstOrNull { it.drawn < current } ?: return
        // It was too hot at the speed given back: that one is not tried again so soon.
        if (hasRaised) patience = (patience * 2).coerceAtMost(LONGEST_PATIENCE_MS)
        hasRaised = false
        step = next
        changedAt = now
    }
}

/** A heat that must stay under [target]. Nothing is known of it when it is not told. */
private class Watched(private val target: Double, private val cool: Double, val lowerEvery: Long) {
    private val samples = ArrayDeque<Pair<Long, Double>>()

    val isKnown: Boolean get() = samples.isNotEmpty()
    val isHot: Boolean get() = isKnown && foreseen() >= target
    val isWarm: Boolean get() = isKnown && maxOf(mean(), foreseen()) >= cool

    fun add(now: Long, heat: Double?) {
        if (heat == null) return clear()
        samples += now to heat
        while (now - samples.first().first > WINDOW_MS) samples.removeFirst()
    }

    fun clear() = samples.clear()

    private fun mean() = samples.map { it.second }.average()

    /** Where the heat goes, from the slope of the last readings. */
    private fun foreseen(): Double {
        val start = samples.first().first
        val time = samples.map { it.first - start }.average()
        val spread = samples.sumOf { (at) -> (at - start - time).let { it * it } }
        val mean = mean()
        // Two readings a moment apart tell nothing.
        if (samples.size < 3 || spread == 0.0) return mean
        return mean + AHEAD_MS * samples.sumOf { (at, heat) -> (at - start - time) * (heat - mean) } / spread
    }
}

/** From the most images drawn by the game to the fewest, which are never under [FEWEST_DRAWN]. */
fun ladderOf(rates: List<Int>, images: Int): List<Step> = rates
    .flatMap { limit -> (if (images == 1) listOf(1, 2) else listOf(images)).map { Step(limit, it) } }
    // An image generated between two that are close in time is a waste.
    .filter { it.drawn >= FEWEST_DRAWN && (it.images == images || it.drawn < FEW_DRAWN) }
    .sortedWith(compareByDescending(Step::drawn).thenByDescending(Step::limit))
    .distinctBy(Step::drawn)

/** In degrees. */
const val HOT_BATTERY = 40.0
private const val WINDOW_MS = 10_000L
private const val AHEAD_MS = 10_000L

/** What a change does to the heat takes a while to be seen. */
private const val RAISE_EVERY_MS = 60_000L
private const val LONGEST_PATIENCE_MS = 960_000L
private const val FEWEST_DRAWN = 30
private const val FEW_DRAWN = 45
private const val REACHED = 0.95
