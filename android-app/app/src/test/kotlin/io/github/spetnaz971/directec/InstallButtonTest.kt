// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.
package io.github.spetnaz971.directec

import android.app.Application
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.compose.ui.semantics.SemanticsActions
import androidx.compose.ui.test.junit4.v2.createComposeRule
import androidx.compose.ui.test.onNodeWithText
import androidx.test.core.app.ApplicationProvider
import io.github.spetnaz971.directec.core.Core
import io.github.spetnaz971.directec.data.SteamStore
import io.github.spetnaz971.directec.data.Stores
import io.github.spetnaz971.directec.data.Theme
import io.github.spetnaz971.directec.ui.AppModel
import io.github.spetnaz971.directec.ui.DirectEcTheme
import io.github.spetnaz971.directec.ui.InstallButton
import java.io.IOException
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config

@RunWith(RobolectricTestRunner::class)
@Config(sdk = [36])
class InstallButtonTest {
    @get:Rule
    val compose = createComposeRule()

    @Test
    fun `a game is installed even if its line leaves the list at that moment`() {
        val context = ApplicationProvider.getApplicationContext<Application>()
        context.applicationInfo.nativeLibraryDir = "/directec-libraries"
        val core = FakeCore.ready()
        val offline = SteamStore { throw IOException("offline") }
        val model = AppModel(context, core, offline, stores = Stores(context, Core(context, core))) { throw IOException("not a picture") }
        var isShown by mutableStateOf(true)
        var installs = 0
        compose.setContent { DirectEcTheme(Theme.Night) { if (isShown) InstallButton(model, "Hades", null) { installs++ } } }
        val press = compose.onNodeWithText("Installer").fetchSemanticsNode().config[SemanticsActions.OnClick].action
        compose.runOnUiThread {
            press?.invoke()
            isShown = false
        }
        compose.onNodeWithText("Installer").assertDoesNotExist()
        compose.waitUntil(5_000) {
            compose.waitForIdle()
            installs == 1
        }
    }
}
