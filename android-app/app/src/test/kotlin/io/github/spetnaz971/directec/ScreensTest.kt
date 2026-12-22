// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.
package io.github.spetnaz971.directec

import android.app.Application
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Surface
import androidx.compose.ui.Modifier
import androidx.compose.ui.test.ExperimentalTestApi
import androidx.compose.ui.test.hasText
import androidx.compose.ui.test.isRoot
import androidx.compose.ui.test.junit4.ComposeTestRule
import androidx.compose.ui.test.junit4.v2.createComposeRule
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.performScrollTo
import androidx.test.core.app.ApplicationProvider
import com.github.takahirom.roborazzi.captureRoboImage
import io.github.spetnaz971.directec.core.Backend
import io.github.spetnaz971.directec.data.Game
import io.github.spetnaz971.directec.data.Theme
import io.github.spetnaz971.directec.ui.App
import io.github.spetnaz971.directec.ui.AppModel
import io.github.spetnaz971.directec.ui.DirectEcTheme
import io.github.spetnaz971.directec.ui.Screen
import io.github.spetnaz971.directec.ui.Tab
import java.io.File
import kotlinx.coroutines.runBlocking
import kotlinx.serialization.json.JsonObject
import org.junit.Assert.assertEquals
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config
import org.robolectric.annotation.GraphicsMode

private const val LANDSCAPE = "w896dp-h405dp-land-xxhdpi"
private const val PORTRAIT = "w405dp-h896dp-port-xxhdpi"

/** Uses the screens like a player, and keeps pictures of them in `build/pictures`. */
@OptIn(ExperimentalTestApi::class)
@RunWith(RobolectricTestRunner::class)
@GraphicsMode(GraphicsMode.Mode.NATIVE)
@Config(sdk = [36], qualifiers = LANDSCAPE)
class ScreensTest {
    @get:Rule
    val compose = createComposeRule()

    private val dmc = Game(
        id = "devil-may-cry-4", name = "Devil May Cry 4 Special Edition", folder = "/storage/emulated/0/Jeux/DMC4",
        executable = "DevilMayCry4SpecialEdition.exe", fingerprint = "0123456789abcdef",
        inspection = JsonObject(emptyMap()), is32Bit = true, api = "d3d11", lastPlayed = 3, playedSeconds = 5_400,
    )
    private val games = listOf(
        dmc,
        dmc.copy(id = "hollow", name = "Hollow Knight", is32Bit = false, lastPlayed = 2),
        dmc.copy(id = "elden", name = "Elden Ring", api = "d3d12", is32Bit = false, lastPlayed = 1),
        dmc.copy(id = "delta", name = "Delta Force", impossibleAntiCheats = listOf("tencent-ace"), lastPlayed = 0),
    )

    private fun show(backend: Backend, theme: Theme, games: List<Game> = emptyList()): AppModel {
        val application = ApplicationProvider.getApplicationContext<Application>()
        // Unknown to Robolectric.
        application.applicationInfo.nativeLibraryDir = "/lib"
        val model = AppModel(application, backend)
        runBlocking { games.forEach { model.library.save(it) } }
        compose.setContent {
            DirectEcTheme(theme) {
                Surface(Modifier.fillMaxSize(), color = MaterialTheme.colorScheme.background) { App(model) }
            }
        }
        return model
    }

    private fun picture(name: String) {
        compose.waitForIdle()
        compose.onNode(isRoot()).captureRoboImage(File(System.getProperty("directec.pictures"), "$name.png").path)
    }

    private fun waitFor(text: String) = compose.waitUntilAtLeastOneExists(hasText(text, substring = true), 5_000)

    /** Lets the main thread work, which [ComposeTestRule.waitUntil] alone does not. */
    private fun waitUntil(condition: () -> Boolean) = compose.waitUntil(5_000) {
        compose.waitForIdle()
        condition()
    }

    private fun click(text: String) = compose.onAllNodes(hasText(text))[0].performScrollTo().performClick()

    @Test
    fun `the first launch offers to install what is missing`() {
        show(FakeCore(), Theme.Night)
        waitFor("Tout installer")
        waitFor("Bienvenue")
        picture("first-launch-night")
    }

    @Test
    fun `games are shown at night`() {
        show(FakeCore.ready(), Theme.Night, games)
        waitFor("Hollow Knight")
        picture("games-night")
    }

    @Test
    fun `games are shown by day`() {
        show(FakeCore.ready(), Theme.Day, games)
        waitFor("Hollow Knight")
        picture("games-day")
    }

    @Test
    @Config(qualifiers = PORTRAIT)
    fun `games are shown in portrait`() {
        show(FakeCore.ready(), Theme.Day, games)
        waitFor("Hollow Knight")
        picture("games-portrait-day")
    }

    @Test
    fun `a game is one button away`() {
        val model = show(FakeCore.ready(), Theme.Night, games)
        waitFor("Hollow Knight")
        click(dmc.name)
        waitFor("Jouer")
        waitFor("Mémoire abondante")
        picture("game-night")
        click("Performances")
        waitUntil { "power_mode" in model.library.games.value.first { it.id == dmc.id }.player }
    }

    @Test
    fun `expert settings can be changed and given back`() {
        val model = show(FakeCore.ready(), Theme.Day, games)
        model.open(Screen.Expert(dmc.id))
        waitFor("Échelle de rendu")
        picture("expert-day")
        click("75 %")
        waitFor("Auto")
        val player = { model.library.games.value.first { it.id == dmc.id }.player }
        waitUntil { player()["render_scale"].toString() == "75" }
        click("Auto")
        waitUntil { player().isEmpty() }
    }

    @Test
    fun `a dropped folder becomes a game`() {
        val model = show(FakeCore.ready(), Theme.Night)
        val folder = File(model.dropFolder, "DMC4").apply { mkdirs() }
        click("Ajouter un jeu")
        waitFor("Utiliser")
        picture("add-night")
        click("Utiliser")
        waitFor("Quel est le programme du jeu ?")
        picture("choose-night")
        click("Choisir")
        waitFor("Jouer")
        val game = model.library.games.value.single()
        assertEquals("Devil May Cry 4 Special Edition", game.name)
        assertEquals(folder.path, game.folder)
    }

    @Test
    fun `components are listed`() {
        val model = show(FakeCore.ready(), Theme.Night)
        model.open(Screen.Main(Tab.Components))
        waitFor("Windows (Proton)")
        picture("components-night")
    }

    @Test
    fun `news offer the updates`() {
        val files = ApplicationProvider.getApplicationContext<Application>().filesDir
        val feed = File("../../api/example.json").readText()
        // Recent enough not to ask for it.
        File(files, "news.json").writeText("""{"feed":$feed,"checkedAt":${System.currentTimeMillis()}}""")
        val model = show(FakeCore.ready(), Theme.Night)
        model.open(Screen.Main(Tab.News))
        waitFor("Nouvelle version de DirectEC")
        waitFor("turnip-28.tar.zst")
        picture("news-night")
    }

    @Test
    fun `options are listed`() {
        val model = show(FakeCore.ready(), Theme.Day)
        model.open(Screen.Main(Tab.Options))
        waitFor("Apparence")
        picture("options-day")
    }
}
