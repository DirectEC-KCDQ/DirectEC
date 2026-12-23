// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.
package io.github.spetnaz971.directec.session

class HeatGuard(floor: Int, var rates: List<Int>) {
    var floor = floor
        set(value) {
            if (limit == field) limit = value
            field = value
        }

    var limit: Int? = null
        private set
    private var hotSince: Long? = null
    private var coolSince: Long? = null
    private var changedAt: Long? = null

    fun update(now: Long, heat: Heat, fps: Double, wanted: Int): Int {
        hotSince = if (heat.isHigh) hotSince ?: now else null
        coolSince = if (heat.isLow) coolSince ?: now else null
        val isSettled = changedAt?.let { now - it >= SETTLING_MS } != false
        if (isSettled && lasts(hotSince, now, HOT_MS)) lower(now, fps, wanted)
        if (isSettled && lasts(coolSince, now, COOL_MS)) raise(now)
        val forced = limit
        if (forced == null || wanted in 1..forced) return wanted
        return forced
    }

    fun release() {
        limit = null
        hotSince = null
        coolSince = null
        changedAt = null
    }

    private fun lasts(since: Long?, now: Long, time: Long) = since != null && now - since >= time

    private fun lower(now: Long, fps: Double, wanted: Int) {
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

data class Heat(val share: Int? = null, val status: Int = 0, val chargingBattery: Double? = null) {
    val isHigh: Boolean get() = status >= 2 || (share ?: 0) >= HIGH
    val isLow: Boolean get() = status == 0 && (share ?: 0) < LOW
}

private const val HIGH = 95
private const val LOW = 85
private const val HOT_MS = 5_000L
private const val COOL_MS = 30_000L
private const val SETTLING_MS = 30_000L
