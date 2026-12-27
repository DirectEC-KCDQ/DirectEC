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
    fun `the phones of Arm and of Samsung get the drivers made for them`() {
        fun offered(gpu: String) = drivers.filter { it.suits(gpu) }.map { it.id }
        fun target(id: String) = drivers.first { it.id == id }.target!!
        val panvk = target("panvk-27.0.0-fristonerr-4.0.1")
        val radv = target("radv-xclipse-27.0.0-1.9.5")
        assertEquals("Mali G57, G68, G77, G78" to "Xclipse 530 à 960", panvk.label to radv.label)
        assertEquals("Mali, essai", panvk.labelFor("Mali-G610 MC6"))
        assertEquals(panvk.label, panvk.labelFor("Mali-G78"))
        for (gpu in listOf("Mali-G610 MC6", "Mali-G78", "Immortalis-G720 MC12")) assertEquals(gpu, listOf("panvk-27.0.0-fristonerr-4.0.1"), offered(gpu))
        assertEquals(listOf("radv-xclipse-27.0.0-1.9.5"), offered("Samsung Xclipse 950"))
        assertTrue(panvk.fits("Mali-G78") && radv.fits("Samsung Xclipse 950"))
        assertFalse(panvk.fits("Mali-G610 MC6") || panvk.fits("Immortalis-G720 MC12"))
        assertTrue(panvk.placeFor("Mali-G78")!! < panvk.placeFor("Mali-G610 MC6")!!)
        assertNull(panvk.placeFor("Samsung Xclipse 950"))
        assertTrue(drivers.filter { it.mali != null || it.xclipse != null }.none { it.required })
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
