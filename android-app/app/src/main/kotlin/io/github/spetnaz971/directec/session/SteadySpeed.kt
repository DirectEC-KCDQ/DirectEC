// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.
package io.github.spetnaz971.directec.session

import io.github.spetnaz971.directec.data.ADAPTIVE

data class Step(val limit: Int, val images: Int) {
    val drawn: Int get() = limit / images
}

class SteadySpeed(var rates: List<Int>) {
    var step: Step? = null
        private set
    private val chip = Watched(target = 90.0, cool = 82.0, lowerEvery = 20_000)

    private val battery = Watched(HOT_BATTERY, cool = 38.0, lowerEvery = 120_000)
    private var changedAt: Long? = null
    private var hasRaised = false
    private var patience = RAISE_EVERY_MS
    private var ladder = emptyList<Step>()

    fun update(now: Long, heat: Heat, fps: Double, wanted: Int, images: Int): Step? {
        val possible = ladderOf(rates.filter { wanted == 0 || it <= wanted }, images)
        if (possible != ladder) {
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

    private fun isUseful(step: Step, wanted: Int, images: Int): Boolean =
        step.drawn < (if (wanted == 0) rates.first() else wanted) / images.coerceAtLeast(1)

    private fun lower(now: Long, fps: Double, wanted: Int, images: Int) {
        val drawn = (step?.images ?: images).takeIf { it != ADAPTIVE }?.let { fps / it } ?: 0.0
        val reached = if (drawn >= 1) drawn * REACHED else Double.MAX_VALUE
        val chosen = if (wanted > 0) (wanted / images.coerceAtLeast(1)).toDouble() else Double.MAX_VALUE
        val current = minOf(reached, chosen, step?.drawn?.toDouble() ?: Double.MAX_VALUE)
        val next = ladder.firstOrNull { it.drawn < current } ?: return
        if (hasRaised) patience = (patience * 2).coerceAtMost(LONGEST_PATIENCE_MS)
        hasRaised = false
        step = next
        changedAt = now
    }
}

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

    private fun foreseen(): Double {
        val start = samples.first().first
        val time = samples.map { it.first - start }.average()
        val spread = samples.sumOf { (at) -> (at - start - time).let { it * it } }
        val mean = mean()
        if (samples.size < 3 || spread == 0.0) return mean
        return mean + AHEAD_MS * samples.sumOf { (at, heat) -> (at - start - time) * (heat - mean) } / spread
    }
}

fun ladderOf(rates: List<Int>, images: Int): List<Step> = rates
    .flatMap { limit -> factorsOf(images).map { Step(limit, it) } }
    .filter { it.drawn >= FEWEST_DRAWN && (it.images == images || images == ADAPTIVE || it.drawn < FEW_DRAWN) }
    .sortedWith(compareByDescending(Step::drawn).thenByDescending(Step::limit))
    .distinctBy(Step::drawn)

private fun factorsOf(images: Int): List<Int> = when (images) {
    ADAPTIVE -> listOf(2, 3, 4)
    1 -> listOf(1, 2)
    else -> listOf(images)
}

const val HOT_BATTERY = 40.0
private const val WINDOW_MS = 10_000L
private const val AHEAD_MS = 10_000L

private const val RAISE_EVERY_MS = 60_000L
private const val LONGEST_PATIENCE_MS = 960_000L
private const val FEWEST_DRAWN = 30
private const val FEW_DRAWN = 45
private const val REACHED = 0.95
