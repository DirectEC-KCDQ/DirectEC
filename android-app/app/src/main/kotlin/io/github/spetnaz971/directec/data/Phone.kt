// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.
package io.github.spetnaz971.directec.data

import android.app.ActivityManager
import android.content.Context
import android.hardware.display.DisplayManager
import android.os.Build
import android.view.Display
import io.github.spetnaz971.directec.core.Core
import io.github.spetnaz971.directec.core.Hardware
import io.github.spetnaz971.directec.core.tr
import kotlin.math.abs
import kotlin.math.roundToInt

private const val LOWEST_REFRESH = 60
private const val LOWEST_LIMIT = 24

private val usualLimits = listOf(30, 40, 60, 90, 120, 144)

private const val COOL_RATE = 30

private fun isMultiple(refresh: Float, rate: Int): Boolean {
    val ratio = refresh / rate
    return ratio > 0.98f && abs(ratio - ratio.roundToInt()) < 0.02f
}

fun refreshFor(rates: List<Float>, limit: Int, savesPower: Boolean): Float? {
    val comfortable = rates.filter { it > LOWEST_REFRESH - 1 }.ifEmpty { rates }
    val fitting = comfortable.filter { limit > 0 && isMultiple(it, limit) }.ifEmpty { comfortable }
    return if (savesPower) fitting.minOrNull() else fitting.maxOrNull()
}

fun wholeRates(refresh: Int): List<Int> = (1..4).map { refresh / it }.filter { it >= LOWEST_LIMIT }

fun frameLimits(rates: List<Float>, chosen: Int): List<Pair<Int, String>> {
    val comfortable = rates.filter { it > LOWEST_REFRESH - 1 }.ifEmpty { rates }
    val highest = comfortable.maxOf { it.roundToInt() }
    val usual = usualLimits.filter { limit -> comfortable.any { isMultiple(it, limit) } }
    val limits = if (usual.size >= 4) usual + highest else wholeRates(highest)
    val sorted = (limits + chosen).filter { it > 0 }.distinct().sorted()
    return listOf(0 to tr("Sans limite")) + sorted.map { it to "$it" }
}

fun coolingFor(rates: List<Float>, refresh: Float, factor: Int): Pair<Int, Float> {
    val wanted = COOL_RATE * factor
    val calm = rates.filter { it > LOWEST_REFRESH - 1 && it <= refresh && isMultiple(it, wanted) }.minOrNull()
    if (calm != null) return wanted to calm
    val rounded = refresh.roundToInt()
    return ((4 downTo 1).map { rounded / it }.firstOrNull { it >= wanted } ?: rounded) to refresh
}

private fun modesOf(display: Display): List<Display.Mode> {
    val current = display.mode
    return display.supportedModes
        .filter { it.physicalWidth == current.physicalWidth && it.physicalHeight == current.physicalHeight }
}

fun heldRate(asked: Float, real: Float, limit: Int): Int? =
    real.roundToInt().takeIf { it < asked.roundToInt() - 1 && (limit == 0 || limit > it) }

fun refreshRatesOf(display: Display): List<Float> = modesOf(display).map(Display.Mode::getRefreshRate)

fun modeFor(display: Display, limit: Int = 0, savesPower: Boolean = false): Display.Mode {
    val modes = modesOf(display)
    val refresh = refreshFor(modes.map(Display.Mode::getRefreshRate), limit, savesPower)
    return modes.find { it.refreshRate == refresh } ?: display.mode
}

fun coolingModeFor(display: Display, mode: Display.Mode, factor: Int): Pair<Int, Display.Mode> {
    val modes = modesOf(display)
    val (limit, refresh) = coolingFor(modes.map(Display.Mode::getRefreshRate), mode.refreshRate, factor.coerceAtLeast(1))
    return limit to (modes.find { it.refreshRate == refresh } ?: mode)
}

suspend fun describePhone(context: Context, core: Core): Hardware {
    val probe = core.probe()
    val memory = ActivityManager.MemoryInfo()
    context.getSystemService(ActivityManager::class.java).getMemoryInfo(memory)
    val display = context.getSystemService(DisplayManager::class.java).getDisplay(Display.DEFAULT_DISPLAY)
    val mode = modeFor(display)
    return Hardware(
        soc = Build.SOC_MODEL,
        gpu = probe.gpu,
        ramMb = (memory.totalMem shr 20).toInt(),
        androidApi = Build.VERSION.SDK_INT,
        pageSize = probe.pageSize,
        refreshHz = mode.refreshRate.toDouble(),
        displayWidth = maxOf(mode.physicalWidth, mode.physicalHeight),
        displayHeight = minOf(mode.physicalWidth, mode.physicalHeight),
        hdr = display.isHdr,
        bcTextures = probe.bcTextures,
        cpuFeatures = probe.cpuFeatures,
    )
}
