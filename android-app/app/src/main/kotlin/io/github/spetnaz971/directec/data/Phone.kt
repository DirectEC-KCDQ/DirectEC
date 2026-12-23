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

/** Below, touching and moving feel heavy whatever the game does. */
private const val LOWEST_REFRESH = 60
private const val LOWEST_LIMIT = 24

/** What players know, offered where the screen can keep it. */
private val usualLimits = listOf(30, 40, 60, 90, 120, 144)

/** What a game keeps on a phone that is too hot, chosen by the owner of the project. */
private const val COOL_RATE = 30

private fun isMultiple(refresh: Float, rate: Int): Boolean {
    val ratio = refresh / rate
    return ratio > 0.98f && abs(ratio - ratio.roundToInt()) < 0.02f
}

/**
 * The refresh rate for a game limited to [limit] frames per second, 0 without limit. A frame
 * stays for whole periods of the screen: at 144 Hz, 60 frames per second would become 48.
 */
fun refreshFor(rates: List<Float>, limit: Int, savesPower: Boolean): Float? {
    val comfortable = rates.filter { it > LOWEST_REFRESH - 1 }.ifEmpty { rates }
    val fitting = comfortable.filter { limit > 0 && isMultiple(it, limit) }.ifEmpty { comfortable }
    return if (savesPower) fitting.minOrNull() else fitting.maxOrNull()
}

/** What a screen staying at [refresh] Hz can keep, from the highest: a frame stays for whole periods. */
fun wholeRates(refresh: Int): List<Int> = (1..4).map { refresh / it }.filter { it >= LOWEST_LIMIT }

/**
 * The limits offered during a game, on a screen that can show [rates]. The one already [chosen]
 * always is among them, 0 being no limit.
 */
fun frameLimits(rates: List<Float>, chosen: Int): List<Pair<Int, String>> {
    val comfortable = rates.filter { it > LOWEST_REFRESH - 1 }.ifEmpty { rates }
    val highest = comfortable.maxOf { it.roundToInt() }
    val usual = usualLimits.filter { limit -> comfortable.any { isMultiple(it, limit) } }
    // A screen with a single unusual rate only keeps its own shares.
    val limits = if (usual.size >= 4) usual + highest else wholeRates(highest)
    val sorted = (limits + chosen).filter { it > 0 }.distinct().sorted()
    return listOf(0 to tr("Sans limite")) + sorted.map { it to "$it" }
}

/**
 * The limit and the refresh rate for a phone that is too hot, on a screen now at [refresh].
 * The game itself keeps [COOL_RATE] frames per second, or the closest above that the screen
 * can show, when [factor] images are displayed for each of its own.
 */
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

/**
 * The rate at which the phone holds a screen that was [asked] for more, when a game would notice
 * it with this [limit], 0 being none. Some phones slow down any game they do not know.
 */
fun heldRate(asked: Float, real: Float, limit: Int): Int? =
    real.roundToInt().takeIf { it < asked.roundToInt() - 1 && (limit == 0 || limit > it) }

fun refreshRatesOf(display: Display): List<Float> = modesOf(display).map(Display.Mode::getRefreshRate)

/** The mode for such a game, at the current resolution. */
fun modeFor(display: Display, limit: Int = 0, savesPower: Boolean = false): Display.Mode {
    val modes = modesOf(display)
    val refresh = refreshFor(modes.map(Display.Mode::getRefreshRate), limit, savesPower)
    return modes.find { it.refreshRate == refresh } ?: display.mode
}

/** The limit and the mode for a phone that is too hot, see [coolingFor]. */
fun coolingModeFor(display: Display, mode: Display.Mode, factor: Int): Pair<Int, Display.Mode> {
    val modes = modesOf(display)
    val (limit, refresh) = coolingFor(modes.map(Display.Mode::getRefreshRate), mode.refreshRate, factor)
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
        // Games are played in landscape.
        displayWidth = maxOf(mode.physicalWidth, mode.physicalHeight),
        displayHeight = minOf(mode.physicalWidth, mode.physicalHeight),
        hdr = display.isHdr,
        bcTextures = probe.bcTextures,
        cpuFeatures = probe.cpuFeatures,
    )
}
