// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.
package io.github.spetnaz971.directec.session

import android.app.ActivityManager
import android.content.Context
import android.content.Intent
import android.content.IntentFilter
import android.os.BatteryManager
import android.os.Build
import android.os.GpuHeadroomParams
import android.os.PowerManager
import android.os.SystemClock
import android.os.health.SystemHealthManager
import android.system.Os
import android.system.OsConstants
import androidx.annotation.RequiresApi
import io.github.spetnaz971.directec.data.Readings
import java.io.File
import java.io.IOException
import kotlin.math.abs
import kotlin.math.roundToInt

/**
 * Load, heat and power of the phone, without any permission. Makers choose what applications
 * may read: whatever is refused stays null. To be read once per second, by a single thread
 * other than the one of the screen.
 */
class PhoneSensors(private val context: Context) {
    private val power = context.getSystemService(PowerManager::class.java)
    private val cpu = CpuMeter(
        cores = Os.sysconf(OsConstants._SC_NPROCESSORS_CONF).toInt(),
        ticksPerSecond = Os.sysconf(OsConstants._SC_CLK_TCK),
    )
    private val zones = thermalZones(File("/sys/class/thermal"))
    private var hasHeadroom = Build.VERSION.SDK_INT >= Build.VERSION_CODES.BAKLAVA
    private var lastGpu: Int? = null
    private var lastHeat: Int? = null

    fun read(): Readings {
        val heat = heat()
        val battery = context.registerReceiver(null, IntentFilter(Intent.ACTION_BATTERY_CHANGED))
        val temperature = battery?.getIntExtra(BatteryManager.EXTRA_TEMPERATURE, 0) ?: 0
        val millivolts = battery?.getIntExtra(BatteryManager.EXTRA_VOLTAGE, 0) ?: 0
        val current = context.getSystemService(BatteryManager::class.java)
            .getIntProperty(BatteryManager.BATTERY_PROPERTY_CURRENT_NOW)
        return Readings(
            cpu = cpu.load(SystemClock.elapsedRealtime(), processTimes(File("/proc"))),
            gpu = gpuLoad(),
            ram = memoryLoad(),
            battery = (temperature / 10.0).takeIf { temperature > 0 },
            cpuHeat = hottest(zones.cpu),
            gpuHeat = hottest(zones.gpu),
            heat = heat.share,
            heatStatus = heat.status,
            watts = watts(current, millivolts),
            isPlugged = (battery?.getIntExtra(BatteryManager.EXTRA_PLUGGED, 0) ?: 0) != 0,
        )
    }

    private fun memoryLoad(): Int? {
        val info = ActivityManager.MemoryInfo()
        context.getSystemService(ActivityManager::class.java).getMemoryInfo(info)
        if (info.totalMem <= 0) return null
        return ((info.totalMem - info.availMem) * 100 / info.totalMem).toInt()
    }

    /** From the driver of Adreno where it is allowed, else from Android 16. */
    private fun gpuLoad(): Int? {
        read(File("/sys/class/kgsl/kgsl-3d0/gpubusy"))?.let { return busyShare(it) }
        if (hasHeadroom && Build.VERSION.SDK_INT >= Build.VERSION_CODES.BAKLAVA) headroom()?.let { lastGpu = it }
        return lastGpu
    }

    @RequiresApi(Build.VERSION_CODES.BAKLAVA)
    private fun headroom(): Int? = try {
        val wanted = GpuHeadroomParams.Builder()
            .setCalculationType(GpuHeadroomParams.GPU_HEADROOM_CALCULATION_TYPE_AVERAGE)
            .setCalculationWindowMillis(HEADROOM_WINDOW_MS)
            .build()
        val free = context.getSystemService(SystemHealthManager::class.java).getGpuHeadroom(wanted)
        // Not a number when it is asked too soon.
        if (free.isNaN()) null else (100 - free).roundToInt().coerceIn(0, 100)
    } catch (_: UnsupportedOperationException) {
        hasHeadroom = false
        null
    }

    /** The service behind `AThermalManager`. Not a number when it is asked too soon. */
    fun heat(): Heat {
        val battery = context.registerReceiver(null, IntentFilter(Intent.ACTION_BATTERY_CHANGED))
        val temperature = battery?.getIntExtra(BatteryManager.EXTRA_TEMPERATURE, 0) ?: 0
        val isPlugged = (battery?.getIntExtra(BatteryManager.EXTRA_PLUGGED, 0) ?: 0) != 0
        val share = power.getThermalHeadroom(0)
        if (!share.isNaN() && share >= 0) lastHeat = (share * 100).roundToInt()
        return Heat(lastHeat, power.currentThermalStatus, (temperature / 10.0).takeIf { isPlugged && temperature > 0 })
    }
}

internal fun heatOf(readings: Readings) = Heat(readings.heat, readings.heatStatus, readings.battery?.takeIf { readings.isPlugged })

/** Share of all the cores taken by the processes of DirectEC: Wine, the game and the screen. */
class CpuMeter(private val cores: Int, private val ticksPerSecond: Long) {
    private var last: Map<Int, Long>? = null
    private var lastTime = 0L

    /** [times] is in ticks, by process. Null the first time: a load needs two readings. */
    fun load(now: Long, times: Map<Int, Long>): Int? {
        val before = last
        val elapsed = now - lastTime
        last = times
        lastTime = now
        if (before == null || elapsed <= 0) return null
        // A process that began since then, or ended, only counts for what is known of it.
        val ticks = times.entries.sumOf { (process, time) -> (time - (before[process] ?: 0)).coerceAtLeast(0) }
        val share = ticks * 1000.0 / ticksPerSecond / elapsed / cores
        return (share * 100).roundToInt().coerceIn(0, 100)
    }
}

/** Android only shows an application its own processes. */
internal fun processTimes(proc: File): Map<Int, Long> = proc.list().orEmpty()
    .mapNotNull(String::toIntOrNull)
    .mapNotNull { process -> read(File(proc, "$process/stat"))?.let(::timeOf)?.let { process to it } }
    .toMap()

/** User and system times. The name of a process may hold spaces and parentheses. */
internal fun timeOf(stat: String): Long? {
    val fields = stat.substringAfterLast(')').trim().split(' ')
    val user = fields.getOrNull(11)?.toLongOrNull() ?: return null
    val system = fields.getOrNull(12)?.toLongOrNull() ?: return null
    return user + system
}

/** "busy total", both 0 when the GPU sleeps. */
internal fun busyShare(text: String): Int? {
    val (busy, total) = text.trim().split(Regex("\\s+")).mapNotNull(String::toLongOrNull)
        .takeIf { it.size == 2 } ?: return null
    return if (total <= 0) 0 else (busy * 100 / total).toInt().coerceIn(0, 100)
}

/** Some phones count in milliamperes instead of microamperes. */
internal fun watts(current: Int, millivolts: Int): Double? {
    if (current == 0 || current == Int.MIN_VALUE || millivolts <= 0) return null
    val microamperes = abs(current.toDouble()).let { if (it < LARGEST_MILLIAMPERES) it * 1000 else it }
    return microamperes * millivolts / 1e9
}

internal class ThermalZones(val cpu: List<File>, val gpu: List<File>)

internal fun thermalZones(folder: File): ThermalZones {
    val zones = folder.listFiles().orEmpty().filter { it.name.startsWith("thermal_zone") }.mapNotNull { zone ->
        read(File(zone, "type"))?.trim()?.lowercase()?.let { it to File(zone, "temp") }
    }
    // Those with "trip" are limits, not measures.
    fun named(start: String) = zones.filter { (type) -> type.startsWith(start) && "trip" !in type }.map { it.second }
    return ThermalZones(named("cpu"), named("gpu"))
}

internal fun hottest(zones: List<File>): Double? = zones
    .mapNotNull { read(it)?.trim()?.toDoubleOrNull() }
    .map { if (abs(it) >= 1000) it / 1000 else it }
    .filter { it in 1.0..150.0 }
    .maxOrNull()

private fun read(file: File): String? = try {
    file.readText()
} catch (_: IOException) {
    null
}

private const val HEADROOM_WINDOW_MS = 1000

/** Above, it can only be microamperes: a phone never takes 15 A, nor less than 15 mA with its screen on. */
private const val LARGEST_MILLIAMPERES = 15_000
