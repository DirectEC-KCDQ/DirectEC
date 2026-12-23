// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.
package io.github.spetnaz971.directec.session

/**
 * Lowers the frame limit to [floor], never under, just before the phone slows itself down,
 * and gives it back step by step once it has cooled. A steady lower rate is smoother than
 * what a hot phone makes of a higher one.
 *
 * [rates] are those the screen can keep, from the highest.
 */
class HeatGuard(floor: Int, private val rates: List<Int>) {
    var floor = floor
        set(value) {
            if (limit == field) limit = value
            field = value
        }

    /** Null while the choice of the player stands. */
    var limit: Int? = null
        private set
    private var hotSince: Long? = null
    private var coolSince: Long? = null
    private var changedAt: Long? = null

    /**
     * To be called about once per second. [now] is in milliseconds and [wanted] is the limit
     * of the player, 0 for none. Returns the limit to apply.
     */
    fun update(now: Long, heat: Heat, fps: Double, wanted: Int): Int {
        hotSince = if (heat.isHigh) hotSince ?: now else null
        coolSince = if (heat.isLow) coolSince ?: now else null
        // Heat follows the load with a delay: each change gets the time to show its effect.
        val isSettled = changedAt?.let { now - it >= SETTLING_MS } != false
        if (isSettled && lasts(hotSince, now, HOT_MS)) lower(now, fps, wanted)
        if (isSettled && lasts(coolSince, now, COOL_MS)) raise(now)
        val forced = limit
        // The player may have gone lower in the meantime.
        if (forced == null || wanted in 1..forced) return wanted
        return forced
    }

    /** The player no longer wants it. */
    fun release() {
        limit = null
        hotSince = null
        coolSince = null
        changedAt = null
    }

    private fun lasts(since: Long?, now: Long, time: Long) = since != null && now - since >= time

    private fun lower(now: Long, fps: Double, wanted: Int) {
        // A limit the game does not reach would change nothing.
        val reached = if (fps >= 1) fps.toInt() else Int.MAX_VALUE
        val current = minOf(limit ?: Int.MAX_VALUE, if (wanted > 0) wanted else Int.MAX_VALUE, reached)
        if (current <= floor) return
        limit = floor
        changedAt = now
    }

    private fun raise(now: Long) {
        val current = limit ?: return
        limit = rates.lastOrNull { it > current }
        changedAt = now
    }
}

/**
 * [share] is in hundredths of the heat at which Android slows the phone, null if it is not
 * told. [chargingBattery] is in degrees, null while the battery is not being filled.
 */
data class Heat(val share: Int? = null, val status: Int = 0, val chargingBattery: Double? = null) {
    /** 2 is the first status at which the phone limits itself noticeably. */
    val isHigh: Boolean get() = status >= 2 || (share ?: 0) >= HIGH
    val isLow: Boolean get() = status == 0 && (share ?: 0) < LOW
}

private const val HIGH = 95
private const val LOW = 85
private const val HOT_MS = 5_000L
private const val COOL_MS = 30_000L
private const val SETTLING_MS = 30_000L
