// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.
package io.github.spetnaz971.directec

import android.app.Application
import androidx.test.core.app.ApplicationProvider
import io.github.spetnaz971.directec.core.Core
import io.github.spetnaz971.directec.data.Catalog
import io.github.spetnaz971.directec.data.Setup
import kotlinx.coroutines.runBlocking
import org.junit.Assert.assertEquals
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
    }
}
