// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.
package io.github.spetnaz971.directec

import android.content.Context
import androidx.test.core.app.ApplicationProvider
import io.github.spetnaz971.directec.core.Smoothness
import io.github.spetnaz971.directec.data.Corner
import io.github.spetnaz971.directec.data.Hud
import io.github.spetnaz971.directec.data.HudPlace
import io.github.spetnaz971.directec.data.HudStore
import io.github.spetnaz971.directec.data.Measure
import io.github.spetnaz971.directec.data.Readings
import io.github.spetnaz971.directec.data.hudLines
import io.github.spetnaz971.directec.session.CpuMeter
import io.github.spetnaz971.directec.session.Heat
import io.github.spetnaz971.directec.session.HeatGuard
import io.github.spetnaz971.directec.session.busyShare
import io.github.spetnaz971.directec.session.hottest
import io.github.spetnaz971.directec.session.processTimes
import io.github.spetnaz971.directec.session.thermalZones
import io.github.spetnaz971.directec.session.timeOf
import io.github.spetnaz971.directec.session.watts
import java.io.File
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Rule
import org.junit.Test
import org.junit.rules.TemporaryFolder
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config

class SensorsTest {
    @get:Rule
    val folder = TemporaryFolder()

    private fun write(path: String, text: String) = File(folder.root, path).run {
        parentFile!!.mkdirs()
        writeText(text)
    }

    @Test
    fun `the load is the one of all the cores between two readings`() {
        val meter = CpuMeter(cores = 8, ticksPerSecond = 100)
        assertNull(meter.load(1_000, mapOf(10 to 5_000L)))
        // Two cores of eight for a second, one of them by a new process.
        assertEquals(25, meter.load(2_000, mapOf(10 to 5_100L, 11 to 100L)))
        // A process that ended takes nothing back.
        assertEquals(13, meter.load(3_000, mapOf(11 to 200L)))
        assertEquals(0, meter.load(4_000, mapOf(11 to 200L)))
    }

    @Test
    fun `times are read whatever the name of the process`() {
        val stat = "4242 (Devil (May) Cry 4) S 1 1 0 0 -1 4194560 9 0 0 0 730 120 7 8 20 0 31 0 999 1 2"
        assertEquals(850L, timeOf(stat))
        assertNull(timeOf("4242 (cut"))
        write("4242/stat", stat)
        write("self/stat", stat)
        File(folder.root, "77").mkdirs()
        assertEquals(mapOf(4242 to 850L), processTimes(folder.root))
    }

    @Test
    fun `the driver counts the time the gpu works`() {
        assertEquals(42, busyShare("  420000 1000000\n"))
        assertEquals(0, busyShare("       0       0"))
        assertNull(busyShare("nothing"))
    }

    @Test
    fun `power does not depend on the unit nor on the sign of the phone`() {
        assertEquals(8.4, watts(-2_000_000, 4_200)!!, 1e-9)
        assertEquals(8.4, watts(2_000, 4_200)!!, 1e-9)
        assertNull(watts(Int.MIN_VALUE, 4_200))
        assertNull(watts(0, 4_200))
        assertNull(watts(-2_000_000, 0))
    }

    @Test
    fun `the hottest part speaks for the chip`() {
        val zones = mapOf("cpu-0-0-0" to "71400", "cpu-1-0-0" to "68000", "cpu-hw-trip-0" to "105000", "gpuss-0" to "66", "battery" to "32000")
        zones.entries.forEachIndexed { index, (type, value) ->
            write("thermal_zone$index/type", "$type\n")
            write("thermal_zone$index/temp", "$value\n")
        }
        val found = thermalZones(folder.root)
        assertEquals(71.4, hottest(found.cpu)!!, 1e-9)
        assertEquals(66.0, hottest(found.gpu)!!, 1e-9)
        assertNull(hottest(thermalZones(File(folder.root, "refused")).cpu))
    }

    @Test
    fun `a refused measure is never replaced by a wrong one`() {
        val chip = setOf(Measure.ChipHeat)
        val none = Smoothness()
        assertEquals(listOf("Chauffe" to "normale"), hudLines(chip, none, Readings()))
        assertEquals(listOf("GPU" to null), hudLines(setOf(Measure.Gpu), none, Readings()))
        assertEquals(listOf("Chauffe" to "64 %"), hudLines(chip, none, Readings(heat = 64)))
        val known = Readings(cpuHeat = 71.44, gpuHeat = 66.0, heat = 64)
        assertEquals(listOf("T° CPU" to "71,4 °C", "T° GPU" to "66,0 °C"), hudLines(chip, none, known))
        // What a charging battery receives is not what the game takes.
        assertEquals(listOf("Conso" to "secteur"), hudLines(setOf(Measure.Power), none, Readings(watts = 33.0, isPlugged = true)))
    }
}

class HeatGuardTest {
    private val guard = HeatGuard(floor = 30, listOf(144, 72, 48, 36, 28))
    private var now = 0L

    /** The limit after [seconds] at this heat. */
    private fun after(seconds: Int, share: Int?, fps: Double = 140.0, wanted: Int = 0, status: Int = 0): Int {
        var limit = -1
        repeat(seconds) {
            now += 1000
            limit = guard.update(now, Heat(share, status), fps, wanted)
        }
        return limit
    }

    @Test
    fun `a warm phone changes nothing`() {
        assertEquals(0, after(600, 90))
        assertEquals(72, after(600, null, wanted = 72))
        // A short peak neither.
        assertEquals(0, after(4, 99))
        assertEquals(0, after(1, 90))
        assertEquals(0, after(4, 99))
    }

    @Test
    fun `a hot phone goes down to 30 at once, then back step by step`() {
        assertEquals(0, after(300, 94))
        assertEquals(30, after(8, 95))
        // Between the two, the limit stays: it would go back and forth.
        assertEquals(30, after(300, 90, fps = 30.0))
        assertEquals(36, after(32, 70, fps = 30.0))
        assertEquals(48, after(32, 70, fps = 36.0))
        assertEquals(72, after(32, 70, fps = 48.0))
        assertEquals(144, after(32, 70, fps = 72.0))
        assertEquals(0, after(32, 70))
    }

    @Test
    fun `the limit never goes under 30`() {
        assertEquals(30, after(600, 100, fps = 55.0))
        guard.release()
        // It would change nothing for a game that is slower.
        assertEquals(0, after(600, 100, fps = 28.0))
        assertEquals(24, after(600, 100, fps = 24.0, wanted = 24))
    }

    @Test
    fun `the player keeps the last word`() {
        assertEquals(30, after(8, 97, fps = 72.0, wanted = 72))
        assertEquals(24, after(1, 97, fps = 24.0, wanted = 24))
        guard.release()
        assertEquals(72, after(1, 97, wanted = 72))
    }

    @Test
    fun `the limit follows the number of images displayed for each one of the game`() {
        assertEquals(30, after(8, 97))
        guard.floor = 60
        assertEquals(60, after(1, 90, fps = 30.0))
        assertEquals(72, after(32, 70, fps = 60.0))
        // A limit already raised is not the lowest.
        guard.floor = 30
        assertEquals(72, after(1, 90, fps = 72.0))
    }

    @Test
    fun `the status is enough when the phone tells nothing else`() {
        assertEquals(30, after(8, null, status = 2))
    }
}

@RunWith(RobolectricTestRunner::class)
@Config(sdk = [36])
class HudStoreTest {
    private val context = ApplicationProvider.getApplicationContext<Context>()

    @Test
    fun `the choices of the player are kept`() {
        assertEquals(Hud(), HudStore(context).read())
        val hud = Hud(isShown = true, measures = setOf(Measure.Power), transparency = 70, corner = Corner.BottomEnd, place = HudPlace(0.25f, 0.5f))
        HudStore(context).write(hud)
        assertEquals(hud, HudStore(context).read())
    }

    @Test
    fun `choices that cannot be read start over`() {
        context.getSharedPreferences("hud", Context.MODE_PRIVATE).edit().putString("hud", """{"measures":["Wind"]}""").commit()
        assertEquals(Hud(), HudStore(context).read())
    }
}
