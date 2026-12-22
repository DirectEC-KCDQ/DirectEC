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

/** The fastest mode at the current resolution. */
fun fastestMode(display: Display): Display.Mode {
    val current = display.mode
    return display.supportedModes
        .filter { it.physicalWidth == current.physicalWidth && it.physicalHeight == current.physicalHeight }
        .maxByOrNull(Display.Mode::getRefreshRate) ?: current
}

suspend fun describePhone(context: Context, core: Core): Hardware {
    val probe = core.probe()
    val memory = ActivityManager.MemoryInfo()
    context.getSystemService(ActivityManager::class.java).getMemoryInfo(memory)
    val display = context.getSystemService(DisplayManager::class.java).getDisplay(Display.DEFAULT_DISPLAY)
    val mode = fastestMode(display)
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
