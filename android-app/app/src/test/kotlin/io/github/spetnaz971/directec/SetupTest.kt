// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.
package io.github.spetnaz971.directec

import android.app.Application
import android.net.Uri
import androidx.test.core.app.ApplicationProvider
import io.github.spetnaz971.directec.core.Core
import io.github.spetnaz971.directec.core.Exit
import io.github.spetnaz971.directec.core.Failure
import io.github.spetnaz971.directec.core.Finding
import io.github.spetnaz971.directec.data.Catalog
import io.github.spetnaz971.directec.data.Preferences
import io.github.spetnaz971.directec.data.Setup
import io.github.spetnaz971.directec.data.SteamSpeed
import io.github.spetnaz971.directec.session.SessionOutcome
import java.io.File
import kotlinx.coroutines.runBlocking
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config

@RunWith(RobolectricTestRunner::class)
@Config(sdk = [36])
class SetupTest {
    private val application = ApplicationProvider.getApplicationContext<Application>()

    @Test
    fun `the libraries of an update replace the older ones`() = runBlocking {
        val backend = FakeCore(
            mutableListOf(
                FakeCore.component("runtime-libs-0", "runtime-libs"),
                FakeCore.component("dxvk-3.2.1", "dxvk"),
            ),
        )
        // Unknown to Robolectric.
        application.applicationInfo.nativeLibraryDir = "/directec-libraries"
        val core = Core(application, backend)
        val setup = Setup(application, core, Catalog.load(application))
        setup.installRuntimeLibraries()
        assertEquals(listOf("dxvk-3.2.1", "runtime-libs-1"), core.components().map { it.id }.sorted())
        // Once is enough for each application.
        setup.installRuntimeLibraries()
        assertEquals(1, backend.calls.count { it == "components/install" })
        // Nobody chose them.
        assertEquals(emptySet<String>(), setup.fresh.value)
    }

    @Test
    fun `the choices about Steam are kept`() {
        Preferences(application).change { it.copy(steamSpeed = SteamSpeed.Extreme, announcesAchievements = false) }
        val kept = Preferences(application).options.value
        assertEquals(SteamSpeed.Extreme, kept.steamSpeed)
        assertFalse(kept.announcesAchievements)
    }

    @Test
    fun `a game that falls proves nothing`() {
        val ended = SessionOutcome("dmc", 60)
        assertTrue(ended.hasRun)
        assertTrue(ended.copy(exit = Exit(code = 1)).hasRun)
        // The player left.
        assertTrue(ended.copy(exit = Exit(signal = 15)).hasRun)
        assertFalse(ended.copy(exit = Exit(signal = 11)).hasRun)
        assertFalse(ended.copy(failure = Failure("missing-component")).hasRun)
        assertFalse(ended.copy(findings = listOf(Finding("device-lost", "fatal", "", ""))).hasRun)
    }

    @Test
    fun `a component is new until a game has run with it`() = runBlocking {
        application.applicationInfo.nativeLibraryDir = "/directec-libraries"
        val core = Core(application, FakeCore())
        val setup = Setup(application, core, Catalog.load(application))
        val file = File(application.cacheDir, "driver.so").apply { writeText("driver") }
        assertTrue(setup.import(Uri.fromFile(file), "driver.so"))
        val component = core.components().single()
        assertEquals(setOf(component.key), setup.fresh.value)
        // Another game, then one that does not start, then the good one.
        setup.starting(emptyList())
        setup.ended(hasRun = true)
        assertEquals(setOf(component.key), setup.fresh.value)
        setup.starting(listOf(component))
        setup.ended(hasRun = false)
        assertEquals(setOf(component.key), setup.fresh.value)
        setup.starting(listOf(component))
        // The application was closed while the game ran.
        val reopened = Setup(application, core, Catalog.load(application))
        assertEquals(setOf(component.key), reopened.fresh.value)
        reopened.ended(hasRun = true)
        assertEquals(emptySet<String>(), reopened.fresh.value)
        // Neither the same files again, nor what is gone.
        reopened.import(Uri.fromFile(file), "driver.so")
        assertEquals(emptySet<String>(), reopened.fresh.value)
        reopened.remove(component)
        reopened.import(Uri.fromFile(file), "driver.so")
        assertEquals(setOf(component.key), reopened.fresh.value)
        reopened.remove(component)
        assertEquals(emptySet<String>(), reopened.fresh.value)
    }
}
