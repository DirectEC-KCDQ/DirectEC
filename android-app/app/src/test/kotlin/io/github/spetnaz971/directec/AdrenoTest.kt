// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.
package io.github.spetnaz971.directec

import io.github.spetnaz971.directec.core.json
import io.github.spetnaz971.directec.data.AdrenoTarget
import io.github.spetnaz971.directec.data.Catalog
import io.github.spetnaz971.directec.data.target
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test
import java.io.File

class AdrenoTest {
    private val catalog: Catalog = json.decodeFromString(File("../..", "third_party/manifests/catalog.json").readText())
    private val drivers = catalog.components.filter { it.kind == "gpu-driver" }

    @Test
    fun `each driver says for which Adreno it was made`() {
        fun label(id: String) = drivers.first { it.id == id }.target?.label
        assertEquals("A8xx", label("turnip-27.0.0-v41"))
        assertEquals("A6xx et A7xx", label("turnip-27.0.0-r4"))
        assertEquals("A7xx gen1", label("turnip-27.0.0-r4-patched"))
        assertEquals("A6xx à A8xx", label("wn-turnip-1.19-p"))
        assertEquals("A710 et A720", label("turnip-26.0.0-r8-gmem"))
        assertEquals("A8xx, essai", label("turnip-26.0.0-a8xx"))
        for (driver in drivers) assertNotNull(driver.id, driver.target)
    }

    @Test
    fun `a driver is offered to the phones it was made for, and to no other`() {
        for (gpu in listOf("Adreno (TM) 660", "Adreno (TM) 725", "Adreno (TM) 740", "Adreno (TM) 840")) {
            for (driver in drivers) assertEquals("$gpu, ${driver.id}", driver.suits(gpu), driver.target?.placeFor(gpu) != null)
        }
    }

    @Test
    fun `the drivers made for the phone come first`() {
        fun sorted(gpu: String) = drivers.filter { it.suits(gpu) }.sortedBy { it.target!!.placeFor(gpu) }.map { it.id }
        assertEquals(listOf("turnip-27.0.0-v41", "turnip-27.0.0-v41-patched"), sorted("Adreno (TM) 840").take(2))
        assertEquals("turnip-26.0.0-a8xx", sorted("Adreno (TM) 840").last())
        assertEquals("turnip-27.0.0-r4-patched", sorted("Adreno (TM) 725").first())
        assertEquals(setOf("turnip-27.0.0-r4-patched", "turnip-26.0.0-r8-gmem"), sorted("Adreno (TM) 740").takeLast(2).toSet())
        assertEquals("turnip-26.0.0-r8-gmem", sorted("Adreno (TM) 720").first { it != "turnip-27.0.0-r4-patched" })
        assertFalse(drivers.first { it.id == "turnip-27.0.0-r4-patched" }.target!!.fits("Adreno (TM) 740"))
        assertTrue(drivers.first { it.id == "turnip-27.0.0-r4" }.target!!.fits("Adreno (TM) 740"))
    }

    @Test
    fun `an imported driver is known by its name`() {
        assertEquals("A6xx à A8xx", AdrenoTarget.named("wn-turnip-1.19-p-axxx")?.label)
        assertEquals("A8xx", AdrenoTarget.named("Turnip_Gen8_V41")?.label)
        assertEquals("A7xx gen1", AdrenoTarget.named("turnip a7xx gen1")?.label)
        assertEquals("A7xx gen1", AdrenoTarget.named("turnip-a7xx-gen-1")?.label)
        assertEquals("A6xx et A7xx", AdrenoTarget.named("qualcomm-a7xx-a6xx")?.label)
        assertNull(AdrenoTarget.named("qualcomm-840"))
        assertNull(AdrenoTarget.modelOf("Mali-G925"))
        assertEquals("840", AdrenoTarget.modelOf("Adreno (TM) 840"))
    }
}
