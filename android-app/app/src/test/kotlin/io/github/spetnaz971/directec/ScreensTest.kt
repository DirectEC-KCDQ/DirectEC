// SPDX-License-Identifier: GPL-3.0-only
// Copyright (c) 2026 Spetnaz971.
package io.github.spetnaz971.directec

import android.app.AppOpsManager
import android.app.Application
import android.app.usage.StorageStatsManager
import android.content.ComponentName
import android.content.Intent
import android.content.IntentFilter
import android.graphics.Bitmap
import android.graphics.BitmapFactory
import android.graphics.Canvas
import android.graphics.LinearGradient
import android.graphics.Paint
import android.graphics.Shader
import android.net.Uri
import android.os.Environment
import android.os.PowerManager
import android.os.Process
import android.os.storage.StorageManager
import android.provider.Settings
import android.view.InputDevice
import android.view.KeyEvent
import androidx.activity.OnBackPressedDispatcher
import androidx.activity.compose.LocalOnBackPressedDispatcherOwner
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Surface
import androidx.compose.runtime.getValue
import androidx.compose.runtime.key
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.input.key.Key
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.semantics.SemanticsProperties
import androidx.compose.ui.test.ExperimentalTestApi
import androidx.compose.ui.test.SemanticsMatcher
import androidx.compose.ui.test.assert
import androidx.compose.ui.test.assertCountEquals
import androidx.compose.ui.test.assertIsDisplayed
import androidx.compose.ui.test.assertIsEnabled
import androidx.compose.ui.test.assertIsNotEnabled
import androidx.compose.ui.test.assertIsOn
import androidx.compose.ui.test.assertIsSelected
import androidx.compose.ui.test.assertWidthIsEqualTo
import androidx.compose.ui.test.click
import androidx.compose.ui.test.doubleClick
import androidx.compose.ui.test.getUnclippedBoundsInRoot
import androidx.compose.ui.test.hasAnyAncestor
import androidx.compose.ui.test.hasClickAction
import androidx.compose.ui.test.hasContentDescription
import androidx.compose.ui.test.hasScrollToNodeAction
import androidx.compose.ui.test.hasSetTextAction
import androidx.compose.ui.test.hasTestTag
import androidx.compose.ui.test.hasText
import androidx.compose.ui.test.isDialog
import androidx.compose.ui.test.isEnabled
import androidx.compose.ui.test.isFocused
import androidx.compose.ui.test.isNotEnabled
import androidx.compose.ui.test.isOff
import androidx.compose.ui.test.isOn
import androidx.compose.ui.test.isRoot
import androidx.compose.ui.test.isSelectable
import androidx.compose.ui.test.isToggleable
import androidx.compose.ui.test.junit4.ComposeTestRule
import androidx.compose.ui.test.junit4.v2.createComposeRule
import androidx.compose.ui.test.onNodeWithContentDescription
import androidx.compose.ui.test.onNodeWithTag
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.performImeAction
import androidx.compose.ui.test.performKeyInput
import androidx.compose.ui.test.performScrollTo
import androidx.compose.ui.test.performScrollToKey
import androidx.compose.ui.test.performScrollToNode
import androidx.compose.ui.test.performTextInput
import androidx.compose.ui.test.performTextReplacement
import androidx.compose.ui.test.performTouchInput
import androidx.compose.ui.test.pinch
import androidx.compose.ui.test.pressKey
import androidx.compose.ui.test.requestFocus
import androidx.compose.ui.unit.dp
import androidx.compose.ui.viewinterop.AndroidView
import androidx.test.core.app.ApplicationProvider
import androidx.test.platform.app.InstrumentationRegistry
import com.github.takahirom.roborazzi.ExperimentalRoborazziApi
import com.github.takahirom.roborazzi.captureRoboImage
import com.github.takahirom.roborazzi.captureScreenRoboImage
import com.sun.net.httpserver.HttpServer
import io.github.spetnaz971.directec.bigpicture.BigPicture
import io.github.spetnaz971.directec.bigpicture.OpeningCover
import io.github.spetnaz971.directec.core.Achievement
import io.github.spetnaz971.directec.core.Backend
import io.github.spetnaz971.directec.core.Core
import io.github.spetnaz971.directec.core.Failure
import io.github.spetnaz971.directec.core.Finding
import io.github.spetnaz971.directec.core.Remedy
import io.github.spetnaz971.directec.core.Smoothness
import io.github.spetnaz971.directec.core.SteamGame
import io.github.spetnaz971.directec.data.AchievementNews
import io.github.spetnaz971.directec.data.Catalog
import io.github.spetnaz971.directec.data.Command
import io.github.spetnaz971.directec.data.Controls
import io.github.spetnaz971.directec.data.Corner
import io.github.spetnaz971.directec.data.Finishing
import io.github.spetnaz971.directec.data.FramePreset
import io.github.spetnaz971.directec.data.Game
import io.github.spetnaz971.directec.data.Hud
import io.github.spetnaz971.directec.data.HudDesign
import io.github.spetnaz971.directec.data.HudPlace
import io.github.spetnaz971.directec.data.InstallPlace
import io.github.spetnaz971.directec.data.KeyboardLayout
import io.github.spetnaz971.directec.data.Measure
import io.github.spetnaz971.directec.data.Options
import io.github.spetnaz971.directec.data.Order
import io.github.spetnaz971.directec.data.Place
import io.github.spetnaz971.directec.data.Preferences
import io.github.spetnaz971.directec.data.READING
import io.github.spetnaz971.directec.data.Readings
import io.github.spetnaz971.directec.data.Rotation
import io.github.spetnaz971.directec.data.RumbleTarget
import io.github.spetnaz971.directec.data.SignIn
import io.github.spetnaz971.directec.data.SteamSpeed
import io.github.spetnaz971.directec.data.SteamStore
import io.github.spetnaz971.directec.data.StickUse
import io.github.spetnaz971.directec.data.Stores
import io.github.spetnaz971.directec.data.Theme
import io.github.spetnaz971.directec.data.Timbre
import io.github.spetnaz971.directec.data.Upscaler
import io.github.spetnaz971.directec.data.UpscalerState
import io.github.spetnaz971.directec.data.Wallpaper
import io.github.spetnaz971.directec.data.epicRoots
import io.github.spetnaz971.directec.data.frameLimits
import io.github.spetnaz971.directec.data.gameSpaces
import io.github.spetnaz971.directec.data.titleOf
import io.github.spetnaz971.directec.session.Arranging
import io.github.spetnaz971.directec.session.BUTTON_LEFT
import io.github.spetnaz971.directec.session.ControlActions
import io.github.spetnaz971.directec.session.DifferingSaves
import io.github.spetnaz971.directec.session.HudState
import io.github.spetnaz971.directec.session.HudView
import io.github.spetnaz971.directec.session.Pad
import io.github.spetnaz971.directec.session.Part
import io.github.spetnaz971.directec.session.Peripheral
import io.github.spetnaz971.directec.session.Platform
import io.github.spetnaz971.directec.session.SessionActions
import io.github.spetnaz971.directec.session.SessionLaunch
import io.github.spetnaz971.directec.session.SessionOutcome
import io.github.spetnaz971.directec.session.SessionOverlay
import io.github.spetnaz971.directec.session.SessionState
import io.github.spetnaz971.directec.session.ShaderProgress
import io.github.spetnaz971.directec.session.SidebarState
import io.github.spetnaz971.directec.session.Spot
import io.github.spetnaz971.directec.session.Step
import io.github.spetnaz971.directec.session.TouchPadView
import io.github.spetnaz971.directec.ui.App
import io.github.spetnaz971.directec.ui.AppModel
import io.github.spetnaz971.directec.ui.DirectEcTheme
import io.github.spetnaz971.directec.ui.Heard
import io.github.spetnaz971.directec.ui.LegalText
import io.github.spetnaz971.directec.ui.PlaceDialog
import io.github.spetnaz971.directec.ui.Screen
import io.github.spetnaz971.directec.ui.Sound
import io.github.spetnaz971.directec.ui.Sounds
import io.github.spetnaz971.directec.ui.Tab
import io.github.spetnaz971.directec.ui.Tip
import io.github.spetnaz971.directec.ui.antiCheatNotice
import io.github.spetnaz971.directec.ui.isFound
import java.io.File
import java.io.IOException
import java.net.InetSocketAddress
import java.time.Instant
import java.time.temporal.ChronoUnit
import java.util.concurrent.CopyOnWriteArrayList
import java.util.concurrent.CountDownLatch
import java.util.concurrent.TimeUnit
import java.util.concurrent.atomic.AtomicBoolean
import javax.crypto.KeyGenerator
import kotlin.math.sin
import kotlinx.coroutines.runBlocking
import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.boolean
import kotlinx.serialization.json.jsonObject
import kotlinx.serialization.json.jsonPrimitive
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotEquals
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.Shadows.shadowOf
import org.robolectric.annotation.Config
import org.robolectric.annotation.GraphicsMode
import org.robolectric.shadow.api.Shadow
import org.robolectric.shadows.ShadowSoundPool
import org.robolectric.shadows.StorageVolumeBuilder

private const val LANDSCAPE = "w896dp-h405dp-land-xxhdpi"
private const val PORTRAIT = "w405dp-h896dp-port-xxhdpi"
private const val OWNED = """[
    {"id":367520,"name":"Hollow Knight","folder":"Hollow Knight","build":2,"bytes":7500000000},
    {"id":504230,"name":"Celeste","folder":"Celeste","build":1,"bytes":27000000000},
    {"id":1245620,"name":"Elden Ring","folder":"ELDEN RING","build":1,"bytes":50000000000,"is_shared":true}]"""

private const val NOWHERE = "http://127.0.0.1:1/feed.json"

@OptIn(ExperimentalTestApi::class, ExperimentalRoborazziApi::class)
@RunWith(RobolectricTestRunner::class)
@GraphicsMode(GraphicsMode.Mode.NATIVE)
@Config(sdk = [36], qualifiers = LANDSCAPE)
class ScreensTest {
    @get:Rule
    val compose = createComposeRule()

    private val dmc = Game(
        id = "devil-may-cry-4", name = "Devil May Cry 4 Special Edition", folder = "/storage/emulated/0/Jeux/DMC4",
        executable = "DevilMayCry4SpecialEdition.exe", fingerprint = "0123456789abcdef",
        inspection = JsonObject(emptyMap()), is32Bit = true, api = "d3d11", lastPlayed = 3, playedSeconds = 5_400, reading = READING,
    )
    private val games = listOf(
        dmc,
        dmc.copy(id = "hollow", name = "Hollow Knight", is32Bit = false, lastPlayed = 2),
        dmc.copy(id = "elden", name = "Elden Ring", api = "d3d12", is32Bit = false, lastPlayed = 1),
        dmc.copy(id = "delta", name = "Delta Force", impossibleAntiCheats = listOf("tencent-ace"), lastPlayed = 0),
    )

    private val offline = SteamStore { throw IOException("offline") }

    private fun show(
        backend: Backend,
        theme: Theme,
        games: List<Game> = emptyList(),
        showsTips: Boolean = false,
        store: SteamStore = offline,
        feed: String = NOWHERE,
        wallpaper: Wallpaper = Wallpaper.Plain,
        showsPages: Boolean = false,
    ): AppModel {
        val application = ApplicationProvider.getApplicationContext<Application>()
        application.applicationInfo.nativeLibraryDir = "/directec-libraries"
        val key = KeyGenerator.getInstance("AES").generateKey()
        val stores = Stores(application, Core(application, backend), { key })
        val model = AppModel(application, backend, store, feedSource = feed, stores = stores, showsPages = { showsPages }) {
            BitmapFactory.decodeByteArray(it, 0, it.size) ?: throw IOException("not a picture")
        }
        if (!showsTips) model.preferences.changeSeenTips(Tip.entries.map { it.name }.toSet())
        model.preferences.change { it.copy(wallpaper = wallpaper) }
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

    private fun waitUntil(condition: () -> Boolean) = compose.waitUntil(5_000) {
        compose.waitForIdle()
        condition()
    }

    private fun show(text: String) = compose.onAllNodes(hasText(text))[0].performScrollTo()

    private fun click(text: String) = compose.onAllNodes(hasText(text))[0].performScrollTo().performClick()

    @Test
    fun `the first launch offers to install what is missing`() {
        show(FakeCore(), Theme.Night)
        waitFor("Préparer DirectEC")
        waitFor("Il manque 6 composants")
        compose.onAllNodes(hasText("À importer toi-même", substring = true)).assertCountEquals(0)
        waitFor("Bienvenue")
        picture("first-launch-night")
    }

    @Test
    fun `games are shown at night`() {
        val model = show(FakeCore.ready(), Theme.Night, games)
        waitFor("Hollow Knight")
        picture("games-night")
        model.lookForCovers(false)
        waitUntil { model.preferences.options.value.looksForCovers == false }
        compose.onAllNodes(hasText("Ajouter des pochettes ?")).assertCountEquals(0)
        picture("library-night")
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
    fun `a wallpaper is chosen in the settings`() {
        val model = show(FakeCore.ready(), Theme.Night, games, wallpaper = Wallpaper.Panes)
        fun options() = model.preferences.options.value
        model.open(Screen.Main(Tab.Options))
        waitFor("Paramètres")
        picture("options-night")
        click("Personnaliser")
        waitFor("Fond d'écran")
        picture("personalize-night")
        for (wallpaper in Wallpaper.entries.minus(Wallpaper.Panes) + Wallpaper.Panes) {
            click(wallpaper.label)
            waitUntil { options().wallpaper == wallpaper }
        }
        click("Fond animé")
        waitUntil { !options().movesWallpaper }
    }

    @Test
    fun `the sounds of the keys are chosen, and heard at once`() {
        val model = show(FakeCore.ready(), Theme.Night, games)
        model.open(Screen.Personalize)
        waitFor("Fond d'écran")
        scrollTo("Velours")
        picture("personalize-sounds-night")
        val pool = poolOf(model.sounds, Timbre.entries)
        fun samples(timbre: Timbre) = pool.count(Sound.Press, listOf(timbre))
        for ((timbre, count) in listOf(Timbre.Velvet to 1, Timbre.Prism to 1, Timbre.Velvet to 2)) {
            press(timbre.label)
            waitUntil { model.preferences.options.value.timbre == timbre && samples(timbre) == count }
        }
        assertEquals(Timbre.Velvet, Preferences(ApplicationProvider.getApplicationContext()).options.value.timbre)
        model.sounds.play(Sound.Move)
        assertEquals(1, pool.count(Sound.Move, listOf(Timbre.Velvet)))
    }

    @Test
    fun `every wallpaper is drawn behind the games`() {
        val model = show(FakeCore.ready(), Theme.Night, games)
        waitFor("Hollow Knight")
        for (wallpaper in Wallpaper.entries) {
            model.preferences.change { it.copy(wallpaper = wallpaper) }
            picture("wallpaper-${wallpaper.name.lowercase()}-night")
        }
    }

    @Test
    fun `every wallpaper is drawn by day`() {
        val model = show(FakeCore.ready(), Theme.Day, games)
        waitFor("Hollow Knight")
        for (wallpaper in Wallpaper.entries) {
            model.preferences.change { it.copy(wallpaper = wallpaper) }
            picture("wallpaper-${wallpaper.name.lowercase()}-day")
        }
        model.open(Screen.Personalize)
        waitFor("Fond d'écran")
        picture("personalize-day")
    }

    @Test
    @Config(qualifiers = PORTRAIT)
    fun `every wallpaper is drawn upright`() {
        val model = show(FakeCore.ready(), Theme.Night, games)
        waitFor("Hollow Knight")
        for (wallpaper in Wallpaper.entries) {
            model.preferences.change { it.copy(wallpaper = wallpaper) }
            picture("wallpaper-${wallpaper.name.lowercase()}-portrait-night")
        }
        model.open(Screen.Personalize)
        waitFor("Fond d'écran")
        picture("personalize-portrait-night")
    }

    @Test
    @Config(sdk = [32])
    fun `an older android shows a picture of the wallpaper`() {
        val model = show(FakeCore.ready(), Theme.Night, games, wallpaper = Wallpaper.Panes)
        waitFor("Hollow Knight")
        picture("wallpaper-older-night")
        model.open(Screen.Personalize)
        waitFor("Fond d'écran")
        compose.onAllNodes(hasText("Fond animé")).assertCountEquals(0)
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
        waitFor("Le jeu passe avant les autres applications.")
    }

    @Test
    fun `the resolution is chosen in the engine page`() {
        val model = show(FakeCore.ready(), Theme.Night, games)
        fun kept() = model.library.games.value.first { it.id == dmc.id }.player.let { it["width"] to it["height"] }
        model.open(Screen.GamePage(dmc.id))
        waitFor("Énergie")
        compose.onAllNodes(hasText("Résolution", substring = true)).assertCountEquals(0)
        model.open(Screen.Engine(dmc.id))
        waitFor("Direct Shaders Delivery")
        compose.onNode(hasScrollToNodeAction()).performScrollToNode(hasText("Affichage"))
        click("Écran")
        waitUntil { kept() == JsonPrimitive(0) to JsonPrimitive(0) }
        click("1280 × 720")
        waitUntil { kept() == null to null }
    }

    @Test
    fun `the phone can be told to let games run fast`() {
        val application = ApplicationProvider.getApplicationContext<Application>()
        val power = shadowOf(application.getSystemService(PowerManager::class.java))
        val started = { shadowOf(application).nextStartedActivity }
        val model = show(FakeCore.ready(), Theme.Night)
        val options = {
            model.open(Screen.Main(Tab.Games))
            compose.waitForIdle()
            model.open(Screen.Main(Tab.Options))
            compose.waitForIdle()
            compose.onNode(hasScrollToNodeAction()).performScrollToNode(hasText("Performances du téléphone"))
        }
        options()
        waitFor("Empêche Android de ralentir les jeux.")
        compose.onAllNodes(hasText("espace de jeu", substring = true)).assertCountEquals(0)
        click("Économie d'énergie")
        val asked = started()
        assertEquals(Settings.ACTION_REQUEST_IGNORE_BATTERY_OPTIMIZATIONS, asked.action)
        assertEquals("package:${application.packageName}", asked.dataString)

        power.setIgnoringBatteryOptimizations(application.packageName, true)
        val page = ComponentName("cn.nubia.gamelauncher", "cn.nubia.gamelauncher.Main")
        with(shadowOf(application.packageManager)) {
            addActivityIfNotPresent(page)
            addIntentFilterForActivity(page, IntentFilter(Intent.ACTION_MAIN).apply { addCategory(Intent.CATEGORY_LAUNCHER) })
        }
        options()
        waitFor("Désactivée pour DirectEC.")
        waitFor("Ajoute DirectEC à l'espace de jeu")
        picture("options-phone-night")
        click("Économie d'énergie")
        assertEquals(Settings.ACTION_IGNORE_BATTERY_OPTIMIZATION_SETTINGS, started().action)
        compose.onNode(hasText("Ajoute DirectEC", substring = true)).performClick()
        assertEquals(page, started().component)
    }

    @Test
    fun `android shows the game spaces to directec`() {
        val manifest = File("src/main/AndroidManifest.xml").readText()
        val visible = Regex("<package android:name=\"(.+?)\"").findAll(manifest).map { it.groupValues[1] }.toList()
        assertEquals(gameSpaces, visible)
    }

    @Test
    fun `the player knows what an anti-cheat allows`() {
        fun found(found: String, enabled: String) =
            dmc.copy(inspection = FakeCore.parse("""{"anti_cheats":[$found],"enabled_for_linux":[$enabled]}""").jsonObject)
        assertNull(antiCheatNotice(dmc))
        assertNull(antiCheatNotice(found("\"denuvo\"", "")))
        assertTrue("autorisé par le studio" in antiCheatNotice(found("\"battl-eye\"", ""))!!)
        assertTrue("nécessite un pilote Windows" in antiCheatNotice(games.last())!!)
        val game = found("\"easy-anti-cheat\"", "\"easy-anti-cheat\"")
        val model = show(FakeCore.ready(), Theme.Night, listOf(game))
        model.open(Screen.GamePage(game.id))
        waitFor("Easy Anti-Cheat est autorisé par le studio")
        picture("game-anti-cheat-night")
    }

    @Test
    fun `the engine of a game can be changed and given back`() {
        val model = show(FakeCore.ready(), Theme.Day, games)
        model.open(Screen.Engine(dmc.id))
        waitFor("Direct Shaders Delivery")
        picture("engine-day")
        val list = compose.onNode(hasScrollToNodeAction())
        list.performScrollToNode(hasText("Direct Shaders Delivery"))
        click("Direct Shaders Delivery")
        val player = { model.library.games.value.first { it.id == dmc.id }.player }
        fun hasNoAuto() = compose.onAllNodes(hasText("Auto")).assertCountEquals(0)
        waitUntil { player()["shader_delivery"].toString() == "false" }
        hasNoAuto()
        click("Direct Shaders Delivery")
        waitUntil { player().isEmpty() }
        list.performScrollToNode(hasText("Taille du cache de shaders"))
        click("1G")
        waitUntil { player()["shader_cache_mb"].toString() == "1024" }
        hasNoAuto()
        click("512M")
        waitUntil { player().isEmpty() }
        list.performScrollToNode(hasText("Remplacer le DLSS"))
        click("Borderless Gaming")
        waitUntil { player()["exclusive_screen"].toString() == "false" }
        hasNoAuto()
        click("Plein écran exclusif")
        waitUntil { player().isEmpty() }
        list.performScrollToNode(hasText("Compression UBWC (Adreno)"))
        click("Compression UBWC (Adreno)")
        waitUntil { player()["ubwc"] == JsonPrimitive("off") }
        click("Compression UBWC (Adreno)")
        waitUntil { player().isEmpty() }
    }

    @Test
    fun `a switch touched twice at once is back where it was`() {
        val ready = FakeCore.ready()
        val isStuck = AtomicBoolean()
        val slow = object : Backend by ready {
            override fun call(method: String, request: String): String {
                while (isStuck.get() && method == "games/resolve") Thread.sleep(20)
                return ready.call(method, request)
            }
        }
        val model = show(slow, Theme.Day, games)
        model.open(Screen.Engine(dmc.id))
        waitFor("Direct Shaders Delivery")
        val player = { model.library.games.value.first { it.id == dmc.id }.player }
        isStuck.set(true)
        try {
            click("Direct Shaders Delivery")
            waitUntil { player()["shader_delivery"].toString() == "false" }
            click("Direct Shaders Delivery")
            waitUntil { player().isEmpty() }
        } finally {
            isStuck.set(false)
        }
    }

    @Test
    fun `DirectEC chooses what depends on the game or on the phone`() {
        val model = show(FakeCore.ready(), Theme.Night, games)
        val player = { model.library.games.value.first { it.id == dmc.id }.player }
        model.open(Screen.Engine(dmc.id))
        waitFor("Direct Shaders Delivery")
        val list = compose.onNode(hasScrollToNodeAction())
        list.performScrollToNode(hasText("Compression UBWC (Adreno)"))
        click("4 Go")
        waitUntil { player()["vram_limit_mb"].toString() == "4096" }
        picture("engine-automatic-night")
        click("8 Go")
        waitUntil { player()["vram_limit_mb"].toString() == "8192" }
        click("Automatique · 8 Go")
        waitUntil { player().isEmpty() }
        list.performScrollToNode(hasText("Moteur 32 bits"))
        click("Extrême")
        waitUntil { player()["translation_preset"] == JsonPrimitive("extreme") }
        waitFor("Auto")
        picture("engine-preset-night")
        click("Auto")
        waitUntil { player().isEmpty() }
    }

    @Test
    fun `a game asks for the Windows modules it cannot start without`() {
        val report = FakeCore.parse("""{"needed_modules":["vcrun2010"],"redistributables":["vcrun2010","d3dx9_43"]}""")
        val game = dmc.copy(inspection = report.jsonObject)
        val backend = FakeCore.ready()
        val model = show(backend, Theme.Night, listOf(game))
        model.open(Screen.GamePage(game.id))
        waitFor("ce jeu ne démarre pas sans")
        waitFor("Installer · 9,0 Mo")
        picture("game-module-night")
        model.open(Screen.Modules(game.id))
        waitFor("Indispensable à ce jeu")
        waitFor("Installer · 100 Mo")
        picture("modules-night")
        scrollTo("Autres modules")
        compose.onAllNodes(hasText("SDL 2 Mixer")).assertCountEquals(0)
        click("Bibliothèques de jeux")
        waitFor("SDL 2 Mixer")
        click("Vidéo et médias")
        waitFor("Media Foundation")
        whole("modules-categories-night")
        scrollTo("Rechercher")
        type("d3dcompiler_47.dll")
        waitFor("Compilateur de shaders 47")
        compose.onAllNodes(hasText("SDL 2 Mixer")).assertCountEquals(0)
        picture("modules-file-night")
    }

    @Test
    fun `what a game loads is said to be there`() {
        val report = FakeCore.parse("""{"needed_modules":[],"redistributables":[],"libraries":["dsound.dll","xinput1_3.dll","kernel32.dll"]}""")
        val game = dmc.copy(inspection = report.jsonObject)
        val model = show(FakeCore.ready(), Theme.Day, listOf(game))
        model.open(Screen.Modules(game.id))
        waitFor("Rien à installer pour ceux-ci")
        waitFor("DirectSound")
        waitFor("XInput")
        picture("modules-included-day")
    }

    @Test
    fun `an installed Windows module is one switch away`() {
        val backend = FakeCore(
            (FakeCore.ready().parts + FakeCore.component("directx-june-2010", "windows-modules")).toMutableList(),
        )
        val model = show(backend, Theme.Day, games)
        model.open(Screen.Engine(dmc.id))
        waitFor("Direct Shaders Delivery")
        compose.onNode(hasScrollToNodeAction()).performScrollToNode(hasText("Modules Windows"))
        picture("engine-modules-day")
        click("Choisir")
        waitFor("DirectX 9 (D3DX9)")
        picture("modules-day")
        val chosen = { model.library.games.value.first { it.id == dmc.id }.player["modules"].toString() }
        click("DirectX")
        click("Son")
        click("DirectX 9 (D3DX9)")
        waitUntil { chosen() == """{"d3dx9":true}""" }
        click("XACT 2 et 3")
        waitUntil { chosen() == """{"d3dx9":true,"xact":true}""" }
        waitUntil { compose.onAllNodes(hasText("DirectX 9 (D3DX9)") and isOn()).fetchSemanticsNodes().isNotEmpty() }
        click("DirectX 9 (D3DX9)")
        waitUntil { chosen() == """{"d3dx9":false,"xact":true}""" }
    }

    @Test
    fun `a package installs a program, which takes its place`() {
        val core = FakeCore.ready()
        val otter = dmc.copy(id = "otter", name = "Otter", folder = "/games/otter", executable = "Otter.msi", isCopied = true)
        val model = show(core, Theme.Night, listOf(otter))
        model.open(Screen.GamePage(otter.id))
        waitFor("Installer")
        compose.onAllNodes(hasText("Programme installé")).assertCountEquals(0)
        core.installed = """{"folder":"/prefixes/otter/drive_c","executables":[
            {"path":"Program Files/Otter/bin/Otter.exe","bytes":9000000,"is_tool":false},
            {"path":"Program Files/Otter/unins000.exe","bytes":900000,"is_tool":true}]}"""
        model.back()
        waitUntil { compose.onAllNodes(hasText("Installer")).fetchSemanticsNodes().isEmpty() }
        model.open(Screen.GamePage(otter.id))
        waitFor("Programme installé")
        picture("installed-program-night")
        compose.onAllNodes(hasText("unins000.exe")).assertCountEquals(0)
        compose.onNode(hasText("Choisir")).performClick()
        waitUntil { model.library.games.value.single().executable == "bin/Otter.exe" }
        val game = model.library.games.value.single()
        assertEquals("/prefixes/otter/drive_c/Program Files/Otter", game.folder)
        assertEquals("/games/otter", game.installer)
        assertEquals("otter", game.prefix)
        assertFalse(game.isCopied)
        waitFor("Jouer")
        compose.onAllNodes(hasText("Programme installé")).assertCountEquals(0)
    }

    @Test
    fun `variables are added one after the other and removed together`() {
        val model = show(FakeCore.ready(), Theme.Night, games)
        fun kept(key: String) = model.library.games.value.first { it.id == dmc.id }.player[key]?.toString()
        model.open(Screen.Engine(dmc.id))
        waitFor("Direct Shaders Delivery")
        type("variables d'environnement")
        waitFor("DXVK_HUD=fps")
        val empty = compose.onNode(hasSetTextAction() and hasText("NOM=valeur"))
        empty.performTextInput("DXVK_HUD=fps")
        press("Ajouter")
        waitUntil { kept("env") == """{"DXVK_HUD":"fps"}""" }
        empty.performTextInput("WINEDEBUG")
        empty.performImeAction()
        waitFor("sans espace dans le nom")
        empty.performTextInput("=-all")
        empty.performImeAction()
        empty.performTextInput("MESA_GLTHREAD=true\nFEX_O0=1\n")
        empty.performImeAction()
        val three = """"DXVK_HUD":"fps","WINEDEBUG":"-all","MESA_GLTHREAD":"true""""
        waitUntil { kept("env") == "{$three,\"FEX_O0\":\"1\"}" }
        waitFor("Coche les lignes")
        compose.onNodeWithContentDescription("Supprimer la sélection").assertIsNotEnabled()
        compose.onNodeWithContentDescription("Sélectionner FEX_O0").performClick()
        waitFor("1 ligne sélectionnée")
        picture("variables-night")
        compose.onNodeWithContentDescription("Supprimer la sélection").performClick()
        waitUntil { kept("env") == "{$three}" }
        compose.onNode(hasText("DXVK_HUD=fps") and hasSetTextAction()).performTextReplacement("DXVK_HUD=full")
        press("OK")
        waitUntil { kept("env") == "{$three}".replace("fps", "full") }
        for (name in listOf("DXVK_HUD", "WINEDEBUG", "MESA_GLTHREAD")) compose.onNodeWithContentDescription("Sélectionner $name").performClick()
        waitFor("3 lignes sélectionnées")
        compose.onNodeWithContentDescription("Supprimer la sélection").performClick()
        waitUntil { kept("env") == null }
        compose.onAllNodes(hasSetTextAction())[0].performTextReplacement("bibliothèques")
        waitFor("celle de Wine")
        for ((index, line) in listOf("d3d9=n,b", "dinput8=n").withIndex()) {
            val library = compose.onAllNodes(hasSetTextAction())[index + 1]
            library.performTextInput(line)
            library.performImeAction()
            waitUntil { compose.onAllNodes(hasSetTextAction()).fetchSemanticsNodes().size == index + 3 }
        }
        waitUntil { kept("dll_overrides") == """{"d3d9":"n,b","dinput8":"n"}""" }
        picture("libraries-night")
    }

    @Test
    fun `the settings are where the player left them after the custom translation`() {
        val custom = JsonObject(mapOf("translation_preset" to JsonPrimitive("custom")))
        val model = show(FakeCore.ready(), Theme.Night, listOf(dmc.copy(player = custom)))
        model.open(Screen.Engine(dmc.id))
        waitFor("Direct Shaders Delivery")
        compose.onNode(hasScrollToNodeAction()).performScrollToKey("Traduction du processeur")
        click("Réglages personnalisés")
        waitFor("FEX traduit ce jeu.")
        click("Extrême")
        waitUntil { model.library.games.value.first { it.id == dmc.id }.player["translation_base"] == JsonPrimitive("extreme") }
        compose.runOnIdle { model.back() }
        waitFor("D'après « Extrême »")
        compose.onNode(hasText("Réglages personnalisés")).assertIsDisplayed()
    }

    @Test
    fun `the translation of the processor is adjusted option by option`() {
        val model = show(FakeCore.ready(), Theme.Night, games)
        fun kept(key: String) = model.library.games.value.first { it.id == dmc.id }.player[key]
        model.open(Screen.Engine(dmc.id))
        waitFor("Direct Shaders Delivery")
        val list = compose.onNode(hasScrollToNodeAction())
        list.performScrollToKey("Traduction du processeur")
        compose.onAllNodes(hasText("Réglages personnalisés")).assertCountEquals(0)
        click("Personnalisé")
        waitUntil { kept("translation_base") == JsonPrimitive("stable") }
        waitFor("D'après « Stable ». Réglages modifiés : 0.")
        picture("engine-custom-night")
        click("Réglages personnalisés")
        waitFor("FEX traduit ce jeu.")
        picture("translation-base-night")
        click("Extrême")
        waitUntil { kept("translation_base") == JsonPrimitive("extreme") }
        click("Mémoire")
        click("Ordre de la mémoire x86")
        waitUntil { kept("translation_env").toString() == """{"FEX_TSOENABLED":"1"}""" }
        picture("translation-memory-night")
        click("Ordre de la mémoire x86")
        waitUntil { kept("translation_env") == null }
        click("Blocs de code")
        waitFor("Taille des blocs")
        val field = compose.onNode(hasSetTextAction())
        field.performTextReplacement("0")
        waitFor("Entre 1 et 65536.")
        compose.onAllNodes(hasText("OK")).assertCountEquals(0)
        field.performTextReplacement("2500")
        click("OK")
        waitUntil { kept("translation_env").toString() == """{"FEX_MAXINST":"2500"}""" }
        click("Code modifié en cours de jeu")
        waitFor("Complète (full)")
        picture("translation-list-night")
        compose.onAllNodes(hasText("Complète (full)"))[0].performClick()
        waitUntil { kept("translation_env").toString() == """{"FEX_MAXINST":"2500","FEX_SMCCHECKS":"full"}""" }
        picture("translation-blocks-night")
        click("Cache de code")
        picture("translation-cache-night")
        click("Processeur")
        waitFor("Masquer la machine virtuelle")
        picture("translation-processor-night")
        click("Avancé")
        waitFor("Autres variables")
        picture("translation-advanced-night")
        compose.onNode(hasText("Box64")).performClick()
        waitFor("Box64 n'est pas utilisé par ce jeu.")
        click("Base")
        waitFor("Réglages modifiés : 0")
        compose.onNode(hasText("FEX")).performClick()
        waitFor("Réglages modifiés : 2")
        click("Tout rétablir")
        waitUntil { kept("translation_env") == null }
    }

    @Test
    @Config(qualifiers = PORTRAIT)
    fun `the translation of the processor fits a phone held upright`() {
        val player = JsonObject(
            mapOf(
                "translation_preset" to JsonPrimitive("custom"),
                "translation_env" to JsonObject(mapOf("FEX_MULTIBLOCK" to JsonPrimitive("0"), "FEX_O0" to JsonPrimitive("1"))),
            ),
        )
        val watched = JsonObject(mapOf("anti_cheats" to JsonArray(listOf(JsonPrimitive("easy-anti-cheat")))))
        val model = show(FakeCore.ready(), Theme.Day, listOf(dmc.copy(player = player, inspection = watched)))
        model.open(Screen.Translation(dmc.id))
        waitFor("Réglages modifiés : 2")
        picture("translation-base-portrait-day")
        click("Blocs de code · 1")
        waitFor("Blocs multiples")
        picture("translation-blocks-portrait-day")
        click("Processeur")
        waitFor("Horloge ajustée")
        compose.onAllNodes(hasText("Masquer la machine virtuelle")).assertCountEquals(0)
        click("Avancé · 1")
        waitFor("FEX_O0=1")
        click("Box64")
        waitFor("Partir de")
        click("Calcul")
        waitFor("Précision x87")
        picture("translation-box64-portrait-day")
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
        type("turnip")
        waitUntil { compose.onAllNodes(hasText("Windows (Proton)")).fetchSemanticsNodes().isEmpty() }
        waitFor("Turnip 27.0.0-20261220")
        type("semaphore")
        waitFor("DXVK 3.2.1")
        waitFor("Légende")
        picture("components-legend-night")
        type("rien de tel")
        waitFor("Aucun résultat pour « rien de tel ».")
        compose.onNodeWithContentDescription("Effacer la recherche").performClick()
        waitFor("Windows (Proton)")
    }

    @Test
    fun `the drivers made for the chip of the phone come first`() {
        val core = FakeCore.ready()
        core.parts += listOf(
            FakeCore.component("wn-turnip-1.19-p-axxx", "gpu-driver"), FakeCore.component("turnip-27.0.0-v38-patched", "gpu-driver"),
            FakeCore.component("turnip-27.0.0-v41", "gpu-driver"),
        )
        val model = show(core, Theme.Night)
        waitUntil { model.hardware.value != null }
        model.open(Screen.Main(Tab.Components))
        waitFor("Windows (Proton)")
        type("turnip")
        compose.waitUntilAtLeastOneExists(hasText("Adreno 840", substring = true), 5_000)
        picture("components-drivers-night")
        fun top(text: String) = compose.onAllNodes(hasText(text))[0].fetchSemanticsNode().positionInRoot.y
        val catalog = model.setup.catalog.value
        val names = model.setup.installed.value!!.filter { it.kind == "gpu-driver" }.associate { it.id to catalog.titleOf(it) }
        assertTrue(top(names.getValue("turnip-27.0.0-v41")) < top(names.getValue("wn-turnip-1.19-p-axxx")))
        assertTrue(top(names.getValue("turnip-27.0.0-v38-patched")) < top(names.getValue("wn-turnip-1.19-p-axxx")))
        assertTrue(compose.onAllNodes(hasText("A8xx")).fetchSemanticsNodes().size > 2)
        compose.onAllNodes(hasText("A6xx à A8xx"))[0].assertExists()
        type("A7xx gen1")
        waitFor("Pour d'autres Adreno")
        waitFor("A7xx gen1")
        waitUntil { compose.onAllNodes(hasText("A8xx")).fetchSemanticsNodes().isEmpty() }
        type("")
        waitFor("Windows (Proton)")
        compose.onNode(hasScrollToNodeAction()).performScrollToNode(hasText("Pour d'autres Adreno"))
        picture("components-foreign-night")
        compose.onAllNodes(hasText("A7xx gen1")).assertCountEquals(0)
        compose.onNodeWithText("Pour d'autres Adreno").performScrollTo().performClick()
        waitFor("A7xx gen1")
    }

    @Test
    fun `the drivers of other makers are not said to be for an Adreno`() {
        val model = show(FakeCore.ready(), Theme.Night)
        waitUntil { model.hardware.value != null }
        model.open(Screen.Main(Tab.Components))
        waitFor("Windows (Proton)")
        type("Xclipse")
        waitFor("Pour d'autres puces graphiques")
        waitFor("Xclipse 530 à 960")
        compose.onAllNodes(hasText("Pour d'autres Adreno")).assertCountEquals(0)
        picture("components-other-makers-night")
    }

    @Test
    fun `the former versions of DirectEC leave by themselves`() {
        val same = { id: String, kind: String, sha256: String -> JsonObject(FakeCore.component(id, kind) + ("sha256" to JsonPrimitive(sha256))) }
        val core = FakeCore.ready()
        val catalog = Catalog.load(ApplicationProvider.getApplicationContext())
        fun entry(old: String) = catalog.components.first { old in it.renames }
        val (proton, dxvk) = entry("proton-11.0-3-directec8") to entry("dxvk-3.2.1-directec2")
        core.parts += listOf(
            same("proton-11.0-3-directec8", "wine", proton.renames.getValue("proton-11.0-3-directec8")), FakeCore.component("proton-11.0-3-directec4", "wine"),
            same("dxvk-3.2.1-directec2", "dxvk", dxvk.renames.getValue("dxvk-3.2.1-directec2")), FakeCore.component("dxvk-3.2.1-diag", "dxvk"),
            FakeCore.component("fex-2612-directec2", "fex"),
        )
        val chosen = mapOf("wine" to "proton-11.0-3-directec4", "dxvk" to "dxvk-3.2.1-directec2", "fex" to "fex-2612-directec2")
        val model = show(core, Theme.Night, listOf(dmc.copy(player = JsonObject(chosen.mapValues { JsonPrimitive(it.value) }))))
        fun ids(kind: String) = model.setup.installed.value.orEmpty().filter { it.kind == kind }.map { it.id }.toSet()
        waitUntil { ids("dxvk") == setOf("dxvk-3.2.1", dxvk.id) && ids("wine") == setOf("proton-11.0-3-arm64ec", proton.id) }
        assertEquals(setOf("fex-2612", "fex-2612-directec2"), ids("fex"))
        val player = model.library.games.value.single().player
        assertEquals(chosen + mapOf("wine" to proton.id, "dxvk" to dxvk.id), player.mapValues { it.value.jsonPrimitive.content })
        model.open(Screen.Main(Tab.Components))
        waitFor("Proton-11.0-3_Direct'EC-v8")
        picture("components-names-night")
        model.open(Screen.Engine(dmc.id))
        waitFor("Direct Shaders Delivery")
        type("fex")
        waitFor("FEX 2612-Direct'EC-v2")
        picture("engine-names-night")
    }

    private fun type(text: String) = compose.onNode(hasSetTextAction()).performTextReplacement(text)

    @Test
    fun `a new component is followed until a game has used it`() {
        val model = show(FakeCore.ready(), Theme.Night, games)
        val file = File(ApplicationProvider.getApplicationContext<Application>().cacheDir, "dxvk-test.so").apply { writeText("MZ") }
        model.open(Screen.Main(Tab.Components))
        waitFor("Windows (Proton)")
        assertTrue(runBlocking { model.setup.import(Uri.fromFile(file), file.name) })
        waitFor("Nouveau : ")
        waitFor("Direct3D 8 à 11 (DXVK)")
        compose.onAllNodes(hasText("Windows (Proton)")).assertCountEquals(0)
        picture("components-new-night")
        val added = model.setup.fresh.value.single().substringAfter('/')
        model.open(Screen.Engine(dmc.id))
        waitFor("Direct Shaders Delivery")
        type("dxvk")
        waitUntil { compose.onAllNodes(hasText("Direct Shaders Delivery")).fetchSemanticsNodes().isEmpty() }
        picture("engine-new-night")
        click("DXVK")
        val name = model.setup.catalog.value.titleOf(model.setup.installed.value!!.first { it.id == added })
        assertEquals("DXVK Test", name)
        waitFor(name)
        waitFor("GPL · Timeline Semaphore")
        compose.onAllNodes(isDialog())[0].captureRoboImage(File(System.getProperty("directec.pictures"), "engine-list-night.png").path)
        click(name)
        waitUntil { model.library.games.value.first { it.id == dmc.id }.player["dxvk"] == JsonPrimitive(added) }
        model.open(Screen.Main(Tab.Components))
        waitFor("Nouveau : utilisé au prochain lancement de ${dmc.name}.")
        var launch: SessionLaunch? = null
        model.play(model.library.games.value.first { it.id == dmc.id }) { launch = it }
        waitUntil { launch != null }
        model.ended(SessionOutcome(dmc.id, 60))
        waitUntil { model.setup.fresh.value.isEmpty() }
        waitUntil { compose.onAllNodes(hasText("Nouveau : ", substring = true)).fetchSemanticsNodes().isEmpty() }
    }

    @Test
    fun `the limit chosen during a game is kept for the next ones`() {
        val model = show(FakeCore.ready(), Theme.Night, games)
        fun kept() = model.library.games.value.first { it.id == dmc.id }.player["fps_cap"]
        model.open(Screen.GamePage(dmc.id))
        waitFor("Énergie")
        compose.onAllNodes(hasText("Images par seconde")).assertCountEquals(0)
        compose.onAllNodes(hasText("Moteur PC")).assertCountEquals(1)
        model.ended(SessionOutcome(dmc.id, 60, frameLimit = 40))
        waitUntil { kept() == JsonPrimitive(40) }
        val played = model.library.games.value.first { it.id == dmc.id }.playedSeconds
        model.ended(SessionOutcome(dmc.id, 60))
        waitUntil { model.library.games.value.first { it.id == dmc.id }.playedSeconds == played + 60 }
        assertEquals(JsonPrimitive(40), kept())
        val images = JsonObject(mapOf("frame_gen" to JsonPrimitive("x2")))
        model.ended(SessionOutcome(dmc.id, 60, frameLimit = 0, images = images))
        waitUntil { kept() == JsonPrimitive(0) }
        assertEquals(JsonPrimitive("x2"), model.library.games.value.first { it.id == dmc.id }.player["frame_gen"])
    }

    @Test
    fun `the page file can go to a disk`() {
        val application = ApplicationProvider.getApplicationContext<Application>()
        fun volume(name: String, isPrimary: Boolean) = StorageVolumeBuilder(
            name, File(application.cacheDir, name).apply { mkdirs() }, name, Process.myUserHandle(), Environment.MEDIA_MOUNTED,
        ).setIsPrimary(isPrimary).build()
        val storage = shadowOf(application.getSystemService(StorageManager::class.java))
        storage.addStorageVolume(volume("Interne", isPrimary = true))
        val model = show(FakeCore.ready(), Theme.Night, games)
        model.open(Screen.Engine(dmc.id))
        waitFor("Direct Shaders Delivery")
        type("disque")
        waitFor("Connecte un disque USB")
        storage.addStorageVolume(volume("Disque USB", isPrimary = false))
        val permissions = shadowOf(application.getSystemService(AppOpsManager::class.java))
        val allow = { mode: Int ->
            permissions.setMode("android:manage_external_storage", application.applicationInfo.uid, application.packageName, mode)
        }
        val comeBack = {
            model.open(Screen.Main(Tab.Games))
            waitFor("Hollow Knight")
            model.open(Screen.Engine(dmc.id))
        }
        allow(AppOpsManager.MODE_ERRORED)
        comeBack()
        waitFor("Disque USB : Android demande")
        allow(AppOpsManager.MODE_ALLOWED)
        comeBack()
        waitFor("Disque USB · ")
        picture("engine-disk-night")
        compose.onNode(hasText("Disque USB · ", substring = true)).performClick()
        val folder = { model.library.games.value.first { it.id == dmc.id }.player["pagefile_folder"]?.jsonPrimitive?.content }
        waitUntil { folder()?.endsWith("DirectEC") == true }
        model.change(dmc, mapOf("pagefile_folder" to JsonPrimitive("/storage/1A2B-3C4D/DirectEC")))
        waitFor("Disque débranché")
        click("Téléphone")
        waitUntil { folder() == "" }
    }

    @Test
    fun `long lists can be searched`() {
        assertTrue(isFound("visual 2010", "Visual C++ 2010"))
        assertTrue(isFound("  ECHELLE rendu", "Échelle de rendu", null))
        assertTrue(isFound("", "Windows"))
        assertFalse(isFound("visual 2012", "Visual C++ 2010"))
        val many = (1..12).map { dmc.copy(id = "game-$it", name = "Jeu numéro $it") }
        val model = show(FakeCore.ready(), Theme.Day, many)
        waitFor("Jeu numéro 1")
        type("numero 12")
        waitUntil { compose.onAllNodes(hasText("Jeu numéro", substring = true)).fetchSemanticsNodes().size == 1 }
        picture("games-search-day")
        model.open(Screen.Modules(many[0].id))
        waitFor("Modules Windows")
        type("xact")
        waitFor("XACT 2 et 3")
        waitUntil { compose.onAllNodes(hasText("DirectX 9 (D3DX9)")).fetchSemanticsNodes().isEmpty() }
        picture("modules-search-day")
    }

    @Test
    fun `the page of the components asks for the last catalogue`() {
        val example = File("../../api/example.json").readText()
        val feed = example.replace(Regex("\"revision\": *1\\b"), "\"revision\": 9999").encodeToByteArray()
        val server = HttpServer.create(InetSocketAddress("127.0.0.1", 0), 0).apply {
            createContext("/feed.json") {
                it.sendResponseHeaders(200, feed.size.toLong())
                it.responseBody.use { body -> body.write(feed) }
            }
            start()
        }
        try {
            val model = show(FakeCore.ready(), Theme.Night, feed = "http://127.0.0.1:${server.address.port}/feed.json")
            assertTrue(model.setup.catalog.value.components.none { it.id == "dxvk-9.9" })
            model.open(Screen.Main(Tab.Components))
            waitUntil { model.setup.catalog.value.components.any { it.id == "dxvk-9.9" } }
        } finally {
            server.stop(0)
        }
    }

    @Test
    fun doctorProbableCauseRequiresConfirmation() {
        val core = FakeCore.ready()
        val probable = object : Backend by core {
            override fun call(method: String, request: String): String {
                val result = core.call(method, request)
                return if (method == "doctor/consult") result.replace("\"sure\"", "\"likely\"") else result
            }
        }
        val model = show(probable, Theme.Night, games)
        model.open(Screen.Main(Tab.Doctor))
        waitFor("Jeu à analyser")
        click("Analyser")
        waitFor("Cause probable")
        compose.onAllNodes(hasText("Corriger")).assertCountEquals(0)
        compose.onAllNodes(hasText("Unhandled page fault", substring = true)).assertCountEquals(0)
        click("Extraits du journal")
        waitFor("Unhandled page fault")
        click("Masquer le journal")
        click("Essayer")
        waitFor("Essayer cette solution ?")
        assertTrue("doctor/treat" !in core.calls)
        compose.onNode(hasText("Annuler") and hasAnyAncestor(isDialog())).performClick()
        compose.waitForIdle()
        assertTrue("doctor/treat" !in core.calls)
    }

    @Test
    fun `the doctor names the cause and repairs it`() {
        val core = FakeCore.ready()
        val model = show(core, Theme.Night, games)
        model.open(Screen.Main(Tab.Doctor))
        waitFor("Jeu à analyser")
        assertTrue(core.calls.none { it.startsWith("doctor/") })
        picture("doctor-idle-night")
        click("Analyser")
        waitFor("Plantage du jeu")
        show("Plantage du jeu")
        waitFor("DXVK")
        picture("doctor-night")
        click("Corriger")
        waitFor("Corrections appliquées")
        val player = { model.library.games.value.first { it.id == dmc.id }.player }
        assertEquals("compatible", player().getValue("translation_preset").jsonPrimitive.content)
        val treating = core.calls.drop(core.calls.indexOf("doctor/consult"))
        assertTrue(treating.none { it == "components/install" || it == "saves/keep" })
        show("Non résolu")
        picture("doctor-treated-night")
        click("Non résolu")
        waitUntil { core.verdicts == listOf("false") }
        waitUntil { model.doctor.state.value.work == null }
        waitFor("Annuler la correction")
        click("Annuler la correction")
        waitUntil { player().isEmpty() }
    }

    @Test
    @Config(qualifiers = PORTRAIT)
    fun `the doctor copies the saves before it touches the files of a game`() {
        val core = FakeCore.ready()
        val model = show(core, Theme.Day, games)
        model.open(Screen.Main(Tab.Doctor))
        waitFor("Jeu à analyser")
        picture("doctor-idle-day-portrait")
        click("Analyser")
        waitFor("Plantage du jeu")
        picture("doctor-day-portrait")
        waitFor("Désactiver : dxgi.dll")
        compose.onAllNodes(hasText("Appliquer"))[1].performScrollTo().performClick()
        waitFor("Sauvegarde recommandée")
        assertTrue("doctor/treat" !in core.calls)
        picture("doctor-files-day-portrait")
        compose.onAllNodes(hasText("Continuer"))[0].performClick()
        waitUntil { "doctor/treat" in core.calls }
        assertTrue(core.calls.indexOf("saves/keep") in 0 until core.calls.indexOf("doctor/treat"))
    }

    @Test
    fun `the doctor leaves when a game starts`() {
        val core = FakeCore.ready().apply { isHealthy = true }
        val model = show(core, Theme.Night, games)
        model.open(Screen.Main(Tab.Doctor))
        waitFor("Jeu à analyser")
        click("Analyser")
        waitFor("Aucun problème détecté")
        var hasStarted = false
        model.play(dmc) { hasStarted = true }
        waitUntil { hasStarted }
        assertNull(model.doctor.state.value.consultation)
    }

    private fun drawn(name: String, width: Int, height: Int): File {
        val bitmap = Bitmap.createBitmap(width, height, Bitmap.Config.ARGB_8888)
        val sky = LinearGradient(0f, 0f, 0f, height.toFloat(), 0xFF1B2A6B.toInt(), 0xFFE86A33.toInt(), Shader.TileMode.CLAMP)
        val canvas = Canvas(bitmap)
        canvas.drawPaint(Paint().apply { shader = sky })
        canvas.drawCircle(width / 2f, height / 2f, minOf(width, height) / 4f, Paint().apply { color = 0xFFFFE9C9.toInt() })
        val file = File(ApplicationProvider.getApplicationContext<Application>().cacheDir, name)
        file.outputStream().use { bitmap.compress(Bitmap.CompressFormat.PNG, 100, it) }
        return file
    }

    @Test
    fun `covers are found next to the games`() {
        val core = FakeCore.ready().apply { picture = drawn("cover.png", 600, 900) }
        val model = show(core, Theme.Night, games)
        waitUntil { model.library.games.value.all { it.cover != null } }
        waitFor("Hollow Knight")
        compose.onAllNodes(hasText("Chercher automatiquement")).assertCountEquals(0)
        picture("covers-night")
        model.open(Screen.GamePage(dmc.id))
        waitFor("Mémoire abondante")
        picture("game-cover-night")
    }

    @Test
    fun `the store is asked only after the player agreed`() {
        val asked = CopyOnWriteArrayList<String>()
        val banner = drawn("banner.png", 920, 430).readBytes()
        val store = SteamStore { url ->
            asked += url
            when {
                "storesearch" in url -> """{"items":[{"type":"app","name":"Hollow Knight","id":367520}]}""".toByteArray()
                "GetItems" in url -> (
                    """{"response":{"store_items":[{"assets":{"asset_url_format":""" +
                        """"steam/apps/367520/${'$'}{FILENAME}?t=1","header":"header.jpg"}}]}}"""
                    ).toByteArray()
                else -> banner
            }
        }
        val model = show(FakeCore.ready(), Theme.Day, games, store = store)
        waitFor("Ajouter des pochettes ?")
        assertEquals(emptyList<String>(), asked)
        picture("cover-question-day")
        click("Chercher automatiquement")
        waitUntil { model.library.games.value.all { it.isCoverSearched } }
        assertEquals(listOf("hollow"), model.library.games.value.filter { it.cover != null }.map { it.id })
        assertTrue(asked.any { it.endsWith("steam/apps/367520/header.jpg?t=1") })
        assertEquals("nothing is asked twice", asked.distinct(), asked.toList())
        waitFor("Hollow Knight")
        picture("covers-day")
    }

    @Test
    fun `a cover can be changed`() {
        val model = show(FakeCore.ready(), Theme.Night, games)
        model.open(Screen.GamePage(dmc.id))
        compose.onNodeWithContentDescription("Changer la pochette").performScrollTo().performClick()
        waitFor("Image du téléphone")
        val chosen = drawn("mine.png", 400, 600)
        model.chooseCover(dmc, Uri.fromFile(chosen))
        val game = { model.library.games.value.first { it.id == dmc.id } }
        waitUntil { game().isCoverChosen }
        press("Détection automatique")
        waitUntil { !game().isCoverChosen }
    }

    @Test
    fun `a cover looked for never takes the place of the one the player chose`() {
        val isAsked = CountDownLatch(1)
        val mayAnswer = CountDownLatch(1)
        val found = drawn("found.png", 460, 215).readBytes()
        val store = SteamStore { url ->
            when {
                "storesearch" !in url && "GetItems" !in url -> found
                "Devil" !in url && "GetItems" !in url -> throw IOException("offline")
                "GetItems" in url -> (
                    """{"response":{"store_items":[{"assets":{"asset_url_format":""" +
                        """"steam/apps/329050/${'$'}{FILENAME}?t=1","header":"header.jpg"}}]}}"""
                    ).toByteArray()
                else -> {
                    isAsked.countDown()
                    mayAnswer.await(5, TimeUnit.SECONDS)
                    """{"items":[{"type":"app","name":"${dmc.name}","id":329050}]}""".toByteArray()
                }
            }
        }
        val model = show(FakeCore.ready(), Theme.Night, games, store = store)
        model.lookForCovers(true)
        waitUntil { isAsked.count == 0L }
        model.chooseCover(dmc, Uri.fromFile(drawn("mine.png", 400, 600)))
        val game = { model.library.games.value.first { it.id == dmc.id } }
        waitUntil { game().isCoverChosen }
        val mine = game().cover
        mayAnswer.countDown()
        waitUntil { game().isCoverSearched }
        assertTrue(game().isCoverChosen)
        assertEquals(mine, game().cover)
        val folder = File(ApplicationProvider.getApplicationContext<Application>().filesDir, "covers")
        waitUntil { folder.list().orEmpty().filter { it.startsWith(dmc.id) } == listOf(mine) }
    }

    private fun ShadowSoundPool.count(sound: Sound, timbres: List<Timbre> = Timbre.entries) =
        timbres.flatMap { sound.resources(it) }.sumOf { getResourcePlaybacks(it).size }

    private fun poolOf(sounds: Sounds, timbres: List<Timbre> = listOf(Timbre.Prism)): ShadowSoundPool {
        val made = Sounds::class.java.getDeclaredField("made").apply { isAccessible = true }.get(sounds) as Lazy<*>
        return Shadow.extract<ShadowSoundPool>(made.value).also { pool ->
            for (timbre in timbres) Sound.entries.flatMap { it.resources(timbre) }.forEach { pool.notifyResourceLoaded(it, true) }
        }
    }

    @Test
    fun `each touch in the menus sounds like a key, windows included`() {
        val model = show(FakeCore.ready(), Theme.Night, games)
        waitFor("Ajouter des pochettes ?")
        val pool = poolOf(model.sounds)
        click("Hollow Knight")
        waitUntil { pool.count(Sound.Touch) == 1 }
        val button = KeyEvent(0, 0, KeyEvent.ACTION_DOWN, KeyEvent.KEYCODE_BUTTON_A, 0, 0, 1, 0, 0, InputDevice.SOURCE_GAMEPAD)
        assertEquals(Sound.Press, model.sounds.hear(button))
        model.sounds.playClickSound()
        compose.waitForIdle()
        assertEquals(1 to 1, pool.count(Sound.Touch) to pool.count(Sound.Press))
        model.sounds.touched()
        model.sounds.playClickSound()
        compose.waitForIdle()
        assertEquals(2, pool.count(Sound.Touch))
        val escape = KeyEvent(0, 0, KeyEvent.ACTION_DOWN, KeyEvent.KEYCODE_ESCAPE, 0, 0, 1, 0, 0, InputDevice.SOURCE_KEYBOARD)
        model.sounds.hear(escape)
        assertEquals(1, pool.count(Sound.Back))
        model.preferences.change { it.copy(playsSounds = false) }
        model.sounds.playClickSound()
        compose.waitForIdle()
        model.sounds.hear(escape)
        assertEquals(2 to 1, pool.count(Sound.Touch) to pool.count(Sound.Back))
        model.sounds.hear(KeyEvent(0, 0, KeyEvent.ACTION_DOWN, KeyEvent.KEYCODE_BUTTON_B, 0, 0, 1, 0, 0, InputDevice.SOURCE_GAMEPAD))
        assertEquals(2, pool.count(Sound.Back))
    }

    @Test
    fun `what is switched or turned is heard instead of the touch`() {
        val model = show(FakeCore.ready(), Theme.Night, games)
        waitFor("Ajouter des pochettes ?")
        val pool = poolOf(model.sounds)
        compose.onNode(hasText("Plateformes") and isSelectable()).performClick()
        waitUntil { pool.count(Sound.TabRight) == 1 }
        compose.onNode(hasText("Jeux") and isSelectable()).performClick()
        waitUntil { pool.count(Sound.TabLeft) == 1 }
        model.sounds.isByPad = true
        model.turnTab(1)
        assertEquals(2, pool.count(Sound.TabRight))
        model.open(Screen.Personalize)
        model.turnTab(1)
        assertEquals(2, pool.count(Sound.TabRight))
        model.sounds.touched()
        waitFor("Fond d'écran")
        for ((isOn, sound) in listOf(false to Sound.Off, true to Sound.On)) {
            scrollTo("Fond animé")
            click("Fond animé")
            waitUntil { model.preferences.options.value.movesWallpaper == isOn && pool.count(sound) == 1 }
        }
        assertEquals(0, pool.count(Sound.Touch))
    }

    @Test
    fun `arrows are heard on their side, never twice the same`() {
        val sounds = Sounds(ApplicationProvider.getApplicationContext()) { Options() }
        sounds.prepare()
        val pool = poolOf(sounds)
        fun arrow(code: Int) = sounds.hear(KeyEvent(0, 0, KeyEvent.ACTION_DOWN, code, 0, 0, 1, 0, 0, InputDevice.SOURCE_GAMEPAD))
        val variants = Sound.Move.resources(Timbre.Prism)
        var before = variants.map { 0 }
        var last = -1
        repeat(12) {
            arrow(if (it % 2 == 0) KeyEvent.KEYCODE_DPAD_LEFT else KeyEvent.KEYCODE_DPAD_RIGHT)
            val now = variants.map { variant -> pool.getResourcePlaybacks(variant).size }
            val played = now.indices.single { index -> now[index] != before[index] }
            assertNotEquals(last, played)
            val playback = pool.getResourcePlaybacks(variants[played]).last()
            assertEquals(it % 2 == 0, playback.leftVolume > playback.rightVolume)
            before = now
            last = played
        }
    }

    @Test
    fun `the bar of a game is heard on its side, and says itself that it closes`() {
        InstrumentationRegistry.getInstrumentation().setInTouchMode(false)
        val sounds = Sounds(ApplicationProvider.getApplicationContext(), 0.15f) { Options() }
        sounds.prepare()
        val pool = poolOf(sounds)
        val actions = SessionActions({ sounds.answer(Sound.Close) }, {}, {}, {}, {}, {})
        val state = SidebarState(
            dmc.name, Smoothness(71.6, 58.2, 24.3), "", isHot = false, hud = Hud(), readings = readings,
            showsTouchPad = true, limits = frameLimits(listOf(60f), 0), limit = 60, coolingLimit = null,
            peripherals = listOf(Peripheral(4, "Xbox Wireless Controller", Peripheral.Kind.Controller, player = 1)),
        )
        compose.setContent {
            DirectEcTheme(Theme.Night) { Heard(sounds) { SessionOverlay(dmc.name, SessionState.Active("running"), false, state, actions) } }
        }
        waitFor("Reprendre")
        fun button(code: Int) = sounds.hear(KeyEvent(0, 0, KeyEvent.ACTION_DOWN, code, 0, 0, 1, 0, 0, InputDevice.SOURCE_GAMEPAD))
        compose.onNode(hasText("Reprendre") and isFocused()).assertExists()
        button(KeyEvent.KEYCODE_DPAD_CENTER)
        assertEquals(0, pool.count(Sound.Press))
        press("Reprendre")
        waitUntil { pool.count(Sound.Close) == 1 }
        val close = pool.getResourcePlaybacks(Sound.Close.resources(Timbre.Prism).single()).single()
        assertTrue(close.rightVolume > close.leftVolume)
        compose.onNode(hasText("Performances") and isSelectable()).requestFocus()
        button(KeyEvent.KEYCODE_DPAD_CENTER)
        assertEquals(1, pool.count(Sound.Press))
    }

    @Test
    fun `the buttons of a window sound too`() {
        val model = show(FakeCore.ready(), Theme.Night)
        model.open(Screen.Storage)
        waitFor("DirectEC et ses jeux")
        waitUntil { compose.onAllNodes(hasText("Mesure en cours…")).fetchSemanticsNodes().isEmpty() }
        val pool = poolOf(model.sounds)
        click("Vider le cache")
        waitUntil { pool.count(Sound.Touch) == 1 }
        press("Annuler")
        waitUntil { pool.count(Sound.Touch) == 2 }
    }

    @Test
    fun `the player signs in to Steam with a code or a password`() {
        val core = FakeCore.ready()
        val model = show(core, Theme.Night)
        model.open(Screen.SteamSignIn)
        compose.waitUntilAtLeastOneExists(hasContentDescription("Code à scanner"), 5_000)
        picture("steam-sign-in-night")
        compose.onNodeWithContentDescription("Nom de compte").performTextInput("otter")
        compose.onNodeWithContentDescription("Mot de passe").performTextInput("secret")
        compose.onNodeWithText("secret").assert(SemanticsMatcher.expectValue(SemanticsProperties.IsPasswordObfuscated, true))
        click("Se connecter")
        compose.waitUntilAtLeastOneExists(hasContentDescription("Écris le code reçu par e-mail à example.com."), 5_000)
        compose.onNodeWithContentDescription("Écris le code reçu par e-mail à example.com.").performTextInput("ABCDE")
        picture("steam-code-night")
        click("Valider")
        waitUntil { "steam/sign-in-code" in core.calls }
        core.steamGames = OWNED
        core.signInSteps += """{"session":{"account":"otter","token":"token"}}"""
        waitUntil { model.screens.value.last() != Screen.SteamSignIn }
        waitUntil { model.steamAccount.games.value.size == 3 }
    }

    @Test
    fun `the mode a game made for difficult devices is given to Steam`() {
        val core = FakeCore.ready()
        core.steamGames = """[{"id":2358720,"name":"Black Myth: Wukong","folder":"BlackMythWukong","safe_mode":"-saferender"}]"""
        core.steam = """{"is_installed":true,"program":"/steam/steam.exe","apps":[
            {"app":{"id":2358720,"name":"Black Myth: Wukong","folder":"/steam/wukong","is_installed":true,"bytes":130000000000}}]}"""
        core.signInSteps += """{"session":{"account":"otter","token":"token"}}"""
        val model = show(core, Theme.Day)
        model.open(Screen.Main(Tab.Stores))
        model.signInToSteam()
        waitUntil { model.steamAccount.games.value.size == 1 }
        model.refreshSteam()
        waitUntil { model.library.games.value.size == 1 }
        val game = model.library.games.value.single()
        model.open(Screen.GamePage(game.id))
        waitFor("Prévu par le jeu")
        picture("steam-game-day")
        var launch: SessionLaunch? = null
        model.play(game) { launch = it }
        waitUntil { launch != null }
        assertEquals("-saferender", launch!!.request.target["safe_mode"]?.jsonPrimitive?.content)
    }

    @Test
    fun `an alert can be silenced, and comes back from the help`() {
        val model = show(FakeCore.ready(), Theme.Night, games)
        val remedy = Remedy("change-setting", key = "translation_preset", value = "compatible")
        val crash = SessionOutcome(dmc.id, 60, findings = listOf(Finding("crash", "fatal", "Plantage du jeu", "Essaie le préréglage « Compatible ».", remedy)))
        model.ended(crash)
        waitFor("Ne plus afficher")
        compose.onNode(hasText("Appliquer")).assertExists()
        picture("alert-night")
        press("Plus tard")
        waitUntil { model.notice.value == null }
        assertTrue(model.preferences.options.value.warnsOfProblems)
        model.change(dmc, mapOf("translation_preset" to JsonPrimitive("compatible")))
        waitUntil { model.library.games.value.first { it.id == dmc.id }.player.isNotEmpty() }
        model.ended(crash)
        waitFor("Ne plus afficher")
        compose.onAllNodes(hasText("Appliquer")).assertCountEquals(0)
        press("Ne plus afficher")
        waitFor("À réactiver dans")
        picture("alert-silenced-night")
        compose.onNode(hasText("Direct'Doctor") and hasAnyAncestor(isDialog())).performClick()
        waitUntil { !model.preferences.options.value.warnsOfProblems && model.notice.value == null }
        waitUntil { model.screens.value.last() == Screen.Main(Tab.Doctor) }
        val played = { model.library.games.value.first { it.id == dmc.id }.playedSeconds }
        val before = played()
        model.ended(crash)
        waitUntil { played() == before + 60 }
        compose.waitForIdle()
        assertNull(model.notice.value)
        model.ended(SessionOutcome(dmc.id, 0, Failure("steam-missing"), crash.findings))
        waitFor("Le jeu n'a pas démarré")
        press("Compris")
        model.open(Screen.Feedback)
        waitFor("Alertes de plantage")
        click("Alertes de plantage")
        waitUntil { model.preferences.options.value.warnsOfProblems }
        picture("help-alerts-night")
    }

    @Test
    @Config(qualifiers = PORTRAIT)
    fun `leaving the sign-in forgets it`() {
        val core = FakeCore.ready()
        val model = show(core, Theme.Day)
        model.open(Screen.SteamSignIn)
        compose.waitUntilAtLeastOneExists(hasContentDescription("Code à scanner"), 5_000)
        picture("steam-sign-in-day")
        model.back()
        waitUntil { "steam/sign-in-end" in core.calls }
        assertEquals(SignIn.Out, model.steamAccount.state.value)
        assertNull(model.notice.value)
    }

    @Test
    @Config(qualifiers = PORTRAIT)
    fun `games of the account are installed, updated and removed`() {
        val core = FakeCore.ready()
        core.steam = """{"is_installed":true,"is_complete":true,"program":"/steam/steam.exe","apps":[
            {"app":{"id":367520,"name":"Hollow Knight","folder":"/steam/Hollow Knight","is_installed":true,"bytes":7500000000,"build":1}}]}"""
        core.steamGames = OWNED
        core.signInSteps += """{"session":{"account":"otter","token":"token"}}"""
        val model = show(core, Theme.Night)
        model.open(Screen.Main(Tab.Stores))
        model.signInToSteam()
        waitUntil { model.steamAccount.games.value.size == 3 }
        scrollTo("otter")

        val end = CountDownLatch(1)
        core.download = { end.await(20, TimeUnit.SECONDS).let { null } }
        core.progress = """{"stage":"downloading","bytes":9000000000,"total":27000000000,"received":9000000000,"written":12000000000,"size":40000000000}"""
        scrollTo("Celeste")
        click("Installer")
        waitFor("33,3 %")
        scrollTo("Bibliothèque")
        picture("steam-library-night")
        scrollTo("Téléchargements")
        click("Téléchargements")
        waitFor("Téléchargé")
        compose.waitUntilExactlyOneExists(hasText("9,0 Go sur 27", substring = true), 5_000)
        waitFor("Installé")
        waitFor("30,0 %")
        picture("downloads-night")
        core.steam = """{"is_installed":true,"is_complete":true,"program":"/steam/steam.exe","apps":[
            {"app":{"id":367520,"name":"Hollow Knight","folder":"/steam/Hollow Knight","is_installed":true,"bytes":7500000000,"build":1}},
            {"app":{"id":1245620,"name":"Elden Ring","folder":"/steam/er","is_installed":false,
                "bytes_to_download":50000000000,"bytes_downloaded":20000000000}}]}"""
        model.refreshSteam()
        waitFor("Par le client Steam")
        waitFor("40,0 %")
        whole("downloads-client-night")
        core.progress = """{"stage":"verifying","bytes":0,"total":27000000000,"written":10000000000,"size":40000000000}"""
        waitFor("Vérification des fichiers")
        waitFor("25,0 %")
        assertTrue(core.calls.none { it == "session/start" })
        model.back()
        scrollTo("Celeste")
        compose.onNodeWithContentDescription("Pause").performClick()
        waitFor("En pause")
        waitUntil { "jobs/cancel" in core.calls }
        end.countDown()
        model.abandon(model.downloads.list.value.single().order)
        waitUntil { "steam/remove" in core.calls && model.downloads.list.value.isEmpty() }

        scrollTo("Mise à jour disponible")
        compose.onNodeWithContentDescription("Gérer Hollow Knight").performClick()
        waitFor("Mettre à jour")
        whole("steam-manage-night")
        core.download = { null }
        val installs = core.calls.count { it == "steam/install" }
        press("Vérifier les fichiers")
        waitUntil { core.calls.count { it == "steam/install" } == installs + 1 && model.downloads.list.value.isEmpty() }
    }

    @Test
    @Config(qualifiers = PORTRAIT)
    fun `nothing on its way is said too`() {
        val model = show(FakeCore.ready(), Theme.Day)
        model.open(Screen.Downloads)
        waitFor("Aucun téléchargement")
        picture("downloads-empty-day-portrait")
        model.downloads.start(Order.SteamFiles(SteamGame(504_230, "Celeste")))
        waitFor("Celeste")
        picture("downloads-day-portrait")
    }

    @Test
    fun `the client of Valve is completed by itself`() {
        val core = FakeCore.ready()
        core.steam = """{"is_installed":true,"is_complete":false,"program":"/steam/steam.exe","apps":[]}"""
        core.refusals["steam/client"] = "io"
        val model = show(core, Theme.Night)
        model.open(Screen.Main(Tab.Stores))
        waitFor("Préparation de Steam")
        waitUntil { "steam/client" in core.calls }
        compose.waitUntilAtLeastOneExists(hasContentDescription("Reprendre"), 5_000)
        core.refusals.clear()
        core.steam = """{"is_installed":true,"is_complete":true,"program":"/steam/steam.exe","apps":[]}"""
        compose.onNodeWithContentDescription("Reprendre").performScrollTo().performClick()
        waitUntil { model.downloads.list.value.isEmpty() }
    }

    @Test
    @Config(qualifiers = PORTRAIT)
    fun `a second account of Steam is added, then the first one plays again`() {
        val core = FakeCore.ready()
        val model = show(core, Theme.Night)
        fun join(name: String, button: String) {
            core.signInSteps += """{"session":{"account":"$name","token":"t"}}"""
            scrollTo(button)
            click(button)
            waitUntil { model.steamAccount.state.value == SignIn.In(name) }
        }
        model.open(Screen.Main(Tab.Stores))
        waitFor("Ton compte Steam")
        join("otter", "Se connecter")
        join("badger", "Ajouter un compte")
        scrollTo("Autres comptes")
        waitFor("otter")
        scrollTo("Utiliser")
        picture("steam-accounts-night")
        click("Utiliser")
        waitUntil { model.steamAccount.state.value == SignIn.In("otter") && model.steamAccount.others.value == listOf("badger") }
        scrollTo("Retirer")
        click("Retirer")
        waitUntil { model.steamAccount.others.value.isEmpty() }
        assertEquals(SignIn.In("otter"), model.steamAccount.state.value)
    }

    @Test
    @Config(qualifiers = PORTRAIT)
    fun `Steam is offered, then shows its games`() {
        val core = FakeCore.ready()
        val model = show(core, Theme.Night)
        model.open(Screen.Main(Tab.Stores))
        waitFor("Le client Steam officiel")
        waitFor("Ton compte Steam")
        waitFor("jamais gardé")
        picture("steam-install-night")
        val box = drawn("dmc.png", 600, 900)
        core.steam = """{"is_installed":true,"program":"/steam/steam.exe","apps":[
            {"app":{"id":329050,"name":"Devil May Cry 4 Special Edition","folder":"/steam/dmc4","is_installed":true,
                "bytes":27000000000,"cloud":"synchronized","achievements":{"unlocked":2,"total":4}},"picture":${JsonPrimitive(box.path)}},
            {"app":{"id":367520,"name":"Hollow Knight","folder":"/steam/hk","is_installed":true,"bytes":7500000000,
                "cloud":"conflict"}},
            {"app":{"id":1245620,"name":"Elden Ring","folder":"/steam/er","is_installed":false,
                "bytes_to_download":50000000000,"bytes_downloaded":20000000000}}]}"""
        model.refreshSteam()
        waitFor("2/4 succès")
        scrollTo("Hollow Knight")
        waitFor("Conflit")
        scrollTo("Elden Ring")
        waitFor("à finir dans Steam")
        waitUntil { model.library.games.value.size == 2 }
        runBlocking { model.covers.read(box) }
        picture("steam-night")
        val games = model.library.games.value
        assertEquals(setOf("steam"), games.map { it.prefix }.toSet())
        scrollTo("Vitesse de téléchargement")
        click("Extrême")
        waitFor("chauffe accrue")
        assertEquals(SteamSpeed.Extreme, model.preferences.options.value.steamSpeed)
        val launches = mutableListOf<SessionLaunch>()
        model.openSteam(false, "downloads") { launches += it }
        waitUntil { launches.isNotEmpty() }
        assertEquals("extreme", core.steamSpeed)
        assertEquals("downloads", launches.single().request.target["page"]?.jsonPrimitive?.content)
        assertEquals(listOf("0", "0"), listOf("width", "height").map { launches.single().request.settings[it]?.jsonPrimitive?.content })
        scrollTo("Ouverture rapide, avec la batterie, le réseau et la manette. Chaque jeu garde ses réglages.")
        picture("steam-big-picture-night")
        click("Client Windows")
        scrollTo("Résolution vue par les jeux lancés depuis Steam OS. Une valeur plus basse allège le GPU.")
        assertTrue(model.preferences.options.value.usesSteamClient)
        click("720p")
        picture("steam-resolution-night")
        launches.clear()
        model.openSteam(true) { launches += it }
        waitUntil { launches.isNotEmpty() }
        assertEquals(listOf("0", "720"), listOf("width", "height").map { launches.single().request.settings[it]?.jsonPrimitive?.content })

        core.achievements = """{"changed":5,"achievements":[
            {"id":"A","name":"Chasseur de démons","description":"Terminer la mission 1.","is_hidden":false,"is_unlocked":true,"unlocked_at":1735277857},
            {"id":"B","name":"Smokin' Sexy Style","description":"Obtenir le rang SSS.","is_hidden":true,"is_unlocked":true,"unlocked_at":1735030791},
            {"id":"C","name":"Le secret de la fin","description":"Ce qui arrive à la fin.","is_hidden":true},
            {"id":"D","name":"Fils de Sparda","description":"Terminer le jeu en mode Fils de Sparda."}]}"""
        val dmcOfSteam = model.library.games.value.first { it.steamApp == 329050 }
        model.open(Screen.GamePage(dmcOfSteam.id))
        waitFor("2 sur 4")
        val choice = { key: String -> model.library.games.value.first { it.id == dmcOfSteam.id }.player[key]?.jsonPrimitive?.boolean }
        val cloud = hasText("Sauvegarde cloud", substring = true) and isToggleable()
        waitFor("Passer hors ligne")
        show("Passer hors ligne")
        compose.onNode(cloud).assertIsOn().assertIsEnabled()
        picture("steam-choices-night")
        click("Passer hors ligne")
        waitUntil { choice("steam_offline") == true }
        waitUntil { compose.onAllNodes(cloud and isOff() and isNotEnabled()).fetchSemanticsNodes().isNotEmpty() }
        picture("steam-offline-night")
        assertNull(choice("steam_cloud"))
        click("Passer hors ligne")
        waitUntil { compose.onAllNodes(cloud and isOn() and isEnabled()).fetchSemanticsNodes().isNotEmpty() }
        click("Sauvegarde cloud")
        waitUntil { choice("steam_cloud") == false }
        waitFor("ses réglages les plus sûrs")
        click("Démarrage en mode compatibilité")
        waitUntil { choice("steam_safe_mode") == true }
        click("Voir tous les succès")
        waitFor("Succès caché")
        compose.onAllNodes(hasText("Le secret de la fin")).assertCountEquals(0)
        picture("achievements-night")
        click("À obtenir")
        waitUntil { compose.onAllNodes(hasText("Chasseur de démons")).fetchSemanticsNodes().isEmpty() }
        waitFor("Fils de Sparda")
        model.open(Screen.Main(Tab.Stores))
        core.steam = """{"is_installed":true,"program":"/steam/steam.exe","apps":[]}"""
        model.refreshSteam()
        waitUntil { model.library.games.value.isEmpty() }
    }

    @Test
    @Config(qualifiers = PORTRAIT)
    fun `the player may sign in to Epic with a browser`() {
        val model = show(FakeCore.ready(), Theme.Night)
        model.open(Screen.EpicSignIn)
        waitFor("www.epicgames.com")
        compose.onNode(hasText("Navigateur")).performClick()
        waitFor("dernière page")
        compose.onAllNodes(hasText("www.epicgames.com")).assertCountEquals(0)
        type("Bonjour")
        waitFor("ne contient pas de code")
        type("""{"authorizationCode":"0123456789abcdef0123456789abcdef","sid":null}""")
        picture("epic-browser-night")
        click("Se connecter")
        waitUntil { model.epicAccount.state.value == SignIn.In("Otter") }
        assertTrue(Screen.EpicSignIn !in model.screens.value)
    }

    @Test
    @Config(qualifiers = PORTRAIT)
    fun `the games of Epic are installed and started without its launcher`() {
        val core = FakeCore.ready()
        fun product(app: String, name: String, version: String = "2", other: String = "null") =
            """{"app":"$app","namespace":"n","item":"i","name":"$name","version":"$version","folder":"$app","is_offline":true,"other_launcher":$other}"""
        core.epicGames = listOf(
            product("Kestrel", "Alan Wake 2"), product("Min", "Hades"), product("Tern", "Celeste"),
            product("Fangtooth", "Star Wars Jedi: Survivor", other = "\"The EA App\""),
        ).joinToString(",", "[", "]")
        val model = show(core, Theme.Night)
        val root = runBlocking { epicRoots(ApplicationProvider.getApplicationContext<Application>()).first() }.replace('\\', '/')
        fun installed(app: String, name: String, version: String) =
            """{"game":${product(app, name, version)},"version":"$version","executable":"bin/$app.exe","arguments":"-window","folder":"$root/$app","bytes":7500000000}"""
        model.open(Screen.Main(Tab.Stores))
        click("Epic Games")
        waitFor("Se connecter")
        waitFor("sans quitter DirectEC")
        model.signInToEpic("0123abcd")
        waitFor("Otter")
        waitFor("Alan Wake 2")
        core.epicInstalled = "[${installed("Min", "Hades", "1")},${installed("Tern", "Celeste", "2")}]"
        model.refreshEpic()
        waitUntil { model.library.games.value.size == 2 }
        val end = CountDownLatch(1)
        core.progress = """{"stage":"downloading","bytes":9000000000,"total":27000000000,"received":9000000000,"written":12000000000,"size":40000000000}"""
        core.download = {
            end.await(20, TimeUnit.SECONDS)
            null
        }
        scrollTo("Alan Wake 2")
        click("Installer")
        waitFor("9,0 Go sur 27")
        scrollTo("Mise à jour disponible")
        picture("epic-night")
        scrollTo("Star Wars Jedi: Survivor")
        waitFor("lanceur de son éditeur")
        picture("epic-library-night")
        core.epicInstalled = "[${installed("Kestrel", "Alan Wake 2", "2")},${installed("Min", "Hades", "1")},${installed("Tern", "Celeste", "2")}]"
        end.countDown()
        waitUntil { model.library.games.value.size == 3 && model.downloads.list.value.isEmpty() }

        val game = model.library.games.value.first { it.name == "Alan Wake 2" }
        assertTrue(game.isFromStore)
        assertEquals("epic-Kestrel" to "$root/Kestrel", game.prefix to game.ownFolder)
        val launches = mutableListOf<SessionLaunch>()
        model.play(game) { launches += it }
        waitUntil { launches.isNotEmpty() }
        val request = launches.single().request
        assertEquals("program", request.target["type"]?.jsonPrimitive?.content)
        assertEquals("bin/Kestrel.exe", request.target["executable"]?.jsonPrimitive?.content)
        assertEquals("Kestrel" to "-window", request.epic?.game?.app to request.epic?.arguments)

        scrollTo("Hades")
        compose.onNodeWithContentDescription("Gérer Hades").performScrollTo().performClick()
        waitFor("Mettre à jour")
        whole("epic-manage-night")
        core.epicInstalled = "[${installed("Kestrel", "Alan Wake 2", "2")},${installed("Tern", "Celeste", "2")}]"
        press("Désinstaller")
        waitUntil { "epic/remove" in core.calls && model.library.games.value.size == 2 }
        assertTrue("saves/keep" in core.calls)
        scrollTo("Se déconnecter")
        click("Se déconnecter")
        waitFor("sans quitter DirectEC")
        assertEquals(2, model.library.games.value.size)
    }

    @Suppress("DEPRECATION")
    private fun useNetwork(isMobile: Boolean) {
        val application = ApplicationProvider.getApplicationContext<Application>()
        val network = application.getSystemService(android.net.ConnectivityManager::class.java)
        val type = if (isMobile) android.net.ConnectivityManager.TYPE_MOBILE else android.net.ConnectivityManager.TYPE_WIFI
        val (step, state) = android.net.NetworkInfo.DetailedState.CONNECTED to android.net.NetworkInfo.State.CONNECTED
        shadowOf(network).setActiveNetworkInfo(org.robolectric.shadows.ShadowNetworkInfo.newInstance(step, type, 0, true, state))
    }

    @Test
    @Config(qualifiers = PORTRAIT)
    fun `the library of Epic tells what each game takes`() {
        val core = FakeCore.ready()
        fun product(app: String, name: String) = """{"app":"$app","namespace":"n","item":"i","name":"$name","version":"1","folder":"$app"}"""
        core.epicGames = "[${product("Kestrel", "Alan Wake 2")},${product("Min", "Hades")}]"
        core.epicSizes["Kestrel"] = 91_300_000_000
        useNetwork(isMobile = true)
        val model = show(core, Theme.Night)
        model.open(Screen.Main(Tab.Stores))
        click("Epic Games")
        waitFor("Se connecter")
        model.signInToEpic("0123abcd")
        waitFor("Alan Wake 2")
        compose.mainClock.advanceTimeBy(1_000)
        assertFalse("epic/size" in core.calls)
        useNetwork(isMobile = false)
        click("Steam")
        click("Epic Games")
        waitFor("91")
        waitUntil { core.calls.count { it == "epic/size" } == 2 }
        scrollTo("Hades")
        picture("epic-sizes-night")
    }

    @Test
    @Config(qualifiers = PORTRAIT)
    fun `sizes still to ask for wait when the phone leaves its Wi-Fi`() {
        val core = FakeCore.ready()
        fun product(app: String, name: String) = """{"app":"$app","namespace":"n","item":"i","name":"$name","version":"1","folder":"$app"}"""
        core.epicGames = "[${product("Kestrel", "Alan Wake 2")},${product("Min", "Hades")}]"
        core.epicSizes["Kestrel"] = 91_300_000_000
        core.epicSizes["Min"] = 15_000_000_000
        useNetwork(isMobile = false)
        val (isAsked, isAnswered) = CountDownLatch(1) to CountDownLatch(1)
        core.sizing = {
            isAsked.countDown()
            isAnswered.await(10, TimeUnit.SECONDS)
        }
        val model = show(core, Theme.Night)
        model.open(Screen.Main(Tab.Stores))
        click("Epic Games")
        waitFor("Se connecter")
        model.signInToEpic("0123abcd")
        waitFor("Alan Wake 2")
        compose.mainClock.advanceTimeBy(1_000)
        waitUntil { isAsked.count == 0L }
        compose.waitForIdle()
        useNetwork(isMobile = true)
        isAnswered.countDown()
        waitUntil { model.epicAccount.sizes.value.isNotEmpty() }
        compose.mainClock.advanceTimeBy(1_000)
        compose.waitForIdle()
        Thread.sleep(300)
        assertEquals(1, core.calls.count { it == "epic/size" })
    }

    @Test
    fun `the page about DirectEC says whose freeware it is`() {
        val model = show(FakeCore.ready(), Theme.Night)
        model.open(Screen.About)
        waitFor("KCDQ© French Freeware")
        waitFor("Aucun compte, aucune publicité, aucun pisteur.")
        picture("about-night")
    }

    @Test
    fun `an achievement is announced over the game, once`() {
        val one = Achievement("A", "Chasseur de démons", isUnlocked = true, unlockedAt = 2_000)
        compose.setContent {
            DirectEcTheme(Theme.Night) {
                SessionOverlay(dmc.name, SessionState.Active("running"), false, null, SessionActions({}, {}, {}, {}, {}, {}), achievement = one)
            }
        }
        waitFor("Succès débloqué")
        waitFor("Chasseur de démons")
        picture("achievement-night")
        val news = AchievementNews(since = 1_500)
        val before = Achievement("B", "Avant", isUnlocked = true, unlockedAt = 1_000)
        val later = Achievement("C", "Ensuite", isUnlocked = true, unlockedAt = 3_000)
        val locked = Achievement("D", "Plus tard")
        assertEquals(listOf("A", "C"), news.of(listOf(later, one, before, locked)).map { it.id })
        assertEquals(emptyList<Achievement>(), news.of(listOf(later, one, before, locked)))
    }

    @Test
    @Config(qualifiers = PORTRAIT)
    fun `saves can go back in time`() {
        val core = FakeCore.ready().apply {
            save(1_000, "session")
            save(3_000, "session")
        }
        val model = show(core, Theme.Day, games)
        model.open(Screen.Saves(dmc.id))
        waitFor("Après une partie")
        picture("saves-day")
        compose.onAllNodes(hasText("Revenir à cet état"))[1].performScrollTo().performClick()
        waitFor("Ta partie la plus récente")
        press("Revenir")
        waitFor("Sauvegardes remises en place")
        assertTrue("saves/restore" in core.calls)
        press("Compris")
        waitFor("Avant un retour en arrière")
    }

    @Test
    @Config(qualifiers = PORTRAIT)
    fun `the main menu turns with one press`() {
        val model = show(FakeCore.ready(), Theme.Night, games)
        picture("games-vertical")
        for (rotation in listOf(Rotation.Console, Rotation.Vertical, Rotation.Console)) {
            compose.onNode(isToggleable()).performClick()
            waitUntil { model.preferences.options.value.rotation == rotation }
        }
        picture("games-console")
    }

    @Test
    @Config(qualifiers = PORTRAIT)
    fun `shaders are shown, received and deleted`() {
        val core = FakeCore.ready().apply { shaders = Triple(1_240, 0, 900) }
        val model = show(core, Theme.Night, games)
        model.open(Screen.GamePage(dmc.id))
        waitFor("900 prêts sur 1\u202f240 shaders")
        assertTrue("shaders/offer" !in core.calls)
        click("Non merci")
        waitUntil { model.preferences.options.value.receivesShaders == false }
        click("Gérer les shaders")
        waitFor("Dernière partie : 93 % des shaders déjà prêts.")
        waitFor("Tes parties : 1\u202f240")
        waitFor("Préparer avant de jouer")
        picture("shaders-night")
        click("Préparer avant de jouer")
        waitUntil { "shader_delivery" in model.library.games.value.first { it.id == dmc.id }.player }
        click("Envoyer à la bibliothèque")
        waitFor("Il faut un compte GitHub")
        press("Annuler")
        val target = File(ApplicationProvider.getApplicationContext<Application>().cacheDir, "mine.zip")
        var exported = 0
        model.exportShaders(dmc, Uri.fromFile(target)) { exported = it.pipelines }
        waitUntil { exported == 1_240 }
        assertEquals("shaders", target.readText())
        click("Supprimer les shaders")
        waitFor("Des saccades peuvent réapparaître")
        press("Supprimer")
        waitFor("L'enregistrement commence")
    }

    @Test
    fun `the start of a game can skip the shaders`() {
        var skipped = 0
        val actions = SessionActions({}, {}, {}, {}, { skipped++ }, {})
        compose.setContent {
            DirectEcTheme(Theme.Night) {
                SessionOverlay(dmc.name, SessionState.Active("shaders", shaders = ShaderProgress(320, 900)), false, null, actions)
            }
        }
        waitFor("320 / 900")
        picture("session-shaders")
        press("Passer")
        assertEquals(1, skipped)
    }

    @Test
    fun `a game of Steam asks which saves to keep`() {
        InstrumentationRegistry.getInstrumentation().setInTouchMode(true)
        val kept = mutableListOf<Boolean>()
        val actions = SessionActions({}, {}, {}, {}, {}, {}, keepSaves = kept::add)
        val now = Instant.now()
        val yesterday = now.minus(1, ChronoUnit.DAYS).epochSecond
        var state by mutableStateOf(SessionState.Active("connecting"))
        compose.setContent {
            DirectEcTheme(Theme.Night) { SessionOverlay("Black Myth: Wukong", state, false, null, actions, platform = Platform.Steam) }
        }
        waitFor("Connexion à Steam")
        compose.onNode(hasContentDescription("Steam")).assertExists()
        picture("session-steam")
        state = SessionState.Active("offline")
        waitFor("Démarrage hors ligne")
        state = SessionState.Active("saves", saves = DifferingSaves(now.epochSecond, yesterday))
        waitFor("Laquelle garder")
        waitFor("Hier, ")
        waitFor("Aujourd'hui, ")
        picture("session-saves")
        fun press(key: Key) = compose.onAllNodes(isFocused())[0].performKeyInput { pressKey(key) }
        press(Key.DirectionCenter)
        assertEquals(emptyList<Boolean>(), kept)
        fun isOn(text: String) = compose.onAllNodes(hasText(text) and isFocused()).fetchSemanticsNodes().isNotEmpty()
        press(Key.DirectionDown)
        waitUntil { isOn("Celle du cloud") }
        press(Key.DirectionRight)
        waitUntil { isOn("Celle de ce téléphone") }
        press(Key.DirectionCenter)
        waitUntil { kept == listOf(false) }
        press("Celle du cloud")
        assertEquals(listOf(false, true), kept)
        state = SessionState.Active("saves", isClosing = true, saves = DifferingSaves(0, 0))
        waitFor("Fermeture du jeu")
        compose.onAllNodes(hasText("Celle du cloud")).assertCountEquals(0)
    }

    @Test
    @Config(qualifiers = PORTRAIT)
    fun `the logo of Steam stands above the game, upright too`() {
        val actions = SessionActions({}, {}, {}, {}, {}, {})
        val saves = DifferingSaves(Instant.now().epochSecond, 0)
        compose.setContent {
            DirectEcTheme(Theme.Night) {
                SessionOverlay("Black Myth: Wukong", SessionState.Active("saves", saves = saves), false, null, actions, platform = Platform.Steam)
            }
        }
        waitFor("Date inconnue")
        picture("session-saves-upright")
    }

    @Test
    @Config(qualifiers = "w892dp-h402dp-xxhdpi")
    fun `the logo of Steam is never pushed to the edge`() {
        val actions = SessionActions({}, {}, {}, {}, {}, {})
        var name by mutableStateOf("Black Myth: Wukong")
        var phase by mutableStateOf("connecting")
        compose.setContent {
            DirectEcTheme(Theme.Night) {
                SessionOverlay(name, SessionState.Active(phase, shaders = ShaderProgress(120, 9_000)), false, null, actions, platform = Platform.Steam)
            }
        }
        val long = "The Elder Scrolls V: Skyrim Special Edition, Anniversary Upgrade and Creation Club"
        for ((game, step) in listOf(name to "connecting", long to "connecting", name to "booting", long to "booting", long to "shaders")) {
            name = game
            phase = step
            compose.waitForIdle()
            val bounds = compose.onNode(hasContentDescription("Steam")).getUnclippedBoundsInRoot()
            assertTrue("$game, $step: ${bounds.top}", bounds.top >= 31.5.dp)
            assertTrue("$game, $step: ${bounds.bottom}", bounds.bottom < compose.onNode(hasText(game)).getUnclippedBoundsInRoot().top)
        }
        picture("session-steam-long-name")
    }

    @Test
    fun `each step of the start has its emoji`() {
        val actions = SessionActions({}, {}, {}, {}, {}, {})
        var phase by mutableStateOf("preparing")
        var isLaunching by mutableStateOf(true)
        var game by mutableStateOf(Color.Black)
        compose.setContent {
            DirectEcTheme(Theme.Night) {
                Box(Modifier.fillMaxSize().background(game)) {
                    SessionOverlay(dmc.name, SessionState.Active(phase), isLaunching, null, actions)
                }
            }
        }
        waitFor("Préparation des composants")
        picture("session-preparing")
        phase = "booting"
        waitFor("Premier démarrage de Windows")
        picture("session-booting")
        phase = "running"
        waitFor("Lancement imminent")
        picture("session-launching")
        game = Color.White
        picture("session-launching-white")
        isLaunching = false
        waitUntil { compose.onAllNodes(hasText("Lancement imminent", substring = true)).fetchSemanticsNodes().isEmpty() }
    }

    private val readings = Readings(cpu = 43, gpu = 88, ram = 61, battery = 38.4, heat = 64, watts = 8.42)

    @Test
    fun `the figures can be read over any game`() {
        var hud by mutableStateOf(Hud(isShown = true, measures = Measure.entries.toSet()))
        var game by mutableStateOf(Color.White)
        compose.setContent {
            DirectEcTheme(Theme.Day) {
                Box(Modifier.fillMaxSize().background(game)) {
                    HudView(HudState(hud, Smoothness(71.6, 58.2, 24.3), readings)) { hud = it }
                }
            }
        }
        waitFor("8,4 W")
        picture("hud-full")
        hud = hud.copy(transparency = 100)
        picture("hud-transparent-white")
        game = Color.Black
        hud = Hud(isShown = true, measures = setOf(Measure.Frames, Measure.Gpu), corner = Corner.TopEnd)
        waitFor("88 %")
        picture("hud-small")
    }

    @Test
    fun `a touch lays the figures flat or stands them up, in every design`() {
        var hud by mutableStateOf(Hud(isShown = true, measures = Measure.entries.toSet()))
        var game by mutableStateOf(Color.White)
        val rates = List(60) { 100f + 20f * sin(it / 6f) }
        val known = readings.copy(cpuHeat = 71.4, gpuHeat = 99.0)
        compose.setContent {
            DirectEcTheme(Theme.Night) {
                Box(Modifier.fillMaxSize().background(game).testTag("game")) {
                    HudView(HudState(hud, Smoothness(118.6, 96.2, 14.3), known, rates)) { hud = it }
                }
            }
        }
        for (design in HudDesign.entries) {
            hud = hud.copy(design = design, isHorizontal = null)
            waitFor("CPU")
            fun bounds() = compose.onNodeWithTag("hud").fetchSemanticsNode().boundsInRoot
            fun touch() = compose.onNodeWithTag("hud").performTouchInput {
                down(center)
                up()
            }
            assertTrue("$design", bounds().height > bounds().width)
            picture("hud-${design.name.lowercase()}-vertical")
            touch()
            waitUntil { hud.isHorizontal == true }
            compose.waitForIdle()
            assertTrue("$design", bounds().width > 2 * bounds().height)
            game = Color.Black
            picture("hud-${design.name.lowercase()}-horizontal")
            touch()
            waitUntil { hud.isHorizontal == false }
            game = Color.White
        }
        assertNull(hud.place)
        assertEquals(100, hud.size)
        val before = compose.onNodeWithTag("hud").fetchSemanticsNode().boundsInRoot
        fun pinch(from: Float, to: Float) = compose.onNodeWithTag("hud").performTouchInput {
            pinch(center - Offset(from / 2, 0f), center - Offset(to / 2, 0f), center + Offset(from / 2, 0f), center + Offset(to / 2, 0f))
        }
        pinch(200f, 300f)
        waitUntil { hud.size in 135..165 }
        compose.waitForIdle()
        picture("hud-larger")
        assertEquals(before.width * hud.size / 100f, compose.onNodeWithTag("hud").fetchSemanticsNode().boundsInRoot.width, before.width * 0.06f)
        pinch(400f, 40f)
        waitUntil { hud.size == 60 }
        picture("hud-smaller")
    }

    @Test
    fun `a finger places the figures anywhere on the screen`() {
        var hud by mutableStateOf(Hud(isShown = true, measures = setOf(Measure.Frames, Measure.Gpu)))
        var isMoved = 0
        compose.setContent {
            DirectEcTheme(Theme.Night) {
                Box(Modifier.fillMaxSize().background(Color.Black).testTag("game")) {
                    HudView(HudState(hud, Smoothness(71.6, 58.2, 24.3), readings)) {
                        if (it.place != hud.place) isMoved++
                        hud = it
                    }
                }
            }
        }
        waitFor("88 %")
        fun bounds() = compose.onNodeWithText("88 %").fetchSemanticsNode().boundsInRoot
        fun drag(by: Offset) = compose.onNodeWithTag("game").performTouchInput {
            val start = bounds().center
            down(start)
            for (step in 1..10) moveTo(start + by * (step / 10f))
            up()
        }
        val before = bounds()
        drag(Offset(400f, 300f))
        waitUntil { isMoved == 1 }
        compose.waitForIdle()
        assertEquals(400f, bounds().left - before.left, 60f)
        assertEquals(300f, bounds().top - before.top, 60f)
        drag(Offset(9000f, 9000f))
        waitUntil { hud.place == HudPlace(1f, 1f) }
        picture("hud-moved")
        val screen = compose.onNodeWithTag("game").fetchSemanticsNode().boundsInRoot
        assertTrue(bounds().right < screen.right && bounds().bottom < screen.bottom)
        compose.onNodeWithTag("game").performTouchInput {
            down(bounds().center)
            up()
        }
        compose.waitForIdle()
        assertEquals(2, isMoved)
    }

    @Test
    fun `the side bar changes the game being played`() {
        val done = mutableListOf<String>()
        var hud by mutableStateOf(Hud())
        val actions = SessionActions(
            { done += "resume" }, {}, { hud = it }, { done += "close" }, {}, { done += "limit $it" },
            paste = { done += "paste" }, openBatterySettings = { done += "battery" },
        )
        val readings = readings.copy(battery = 41.2, isPlugged = true)
        fun sidebar() = SidebarState(
            dmc.name, Smoothness(71.6, 58.2, 24.3), "21:45  ·  Batterie 78 %", isHot = true, hud = hud, readings = readings,
            showsTouchPad = true, limits = frameLimits(listOf(60f, 90f, 120f, 144f), 0), limit = 60, coolingLimit = 30,
            step = Step(72, 2),
        )
        compose.setContent {
            DirectEcTheme(Theme.Night) { SessionOverlay(dmc.name, SessionState.Active("running"), true, sidebar(), actions) }
        }
        waitFor("Reprendre")
        val bar = compose.onNodeWithTag("sidebar").fetchSemanticsNode().boundsInRoot
        val screen = compose.onNode(isRoot()).fetchSemanticsNode().boundsInRoot
        assertTrue("${bar.width / screen.width}", bar.width in screen.width * 0.32f..screen.width * 0.322f)
        click("Performances")
        picture("sidebar-night")
        show("Protection contre la surchauffe")
        show("72 images par seconde, dont 36 calculées par le jeu.")
        click("Selon la chauffe")
        waitUntil { !hud.steadiesSpeed }
        click("Selon la chauffe")
        waitUntil { hud.steadiesSpeed }
        show("Batterie à 41 °C pendant la charge")
        picture("sidebar-steady-night")
        click("Réglages de la batterie")
        show("Images par seconde, mémorisé pour ce jeu")
        picture("sidebar-limit-night")
        click("40")
        compose.onAllNodes(hasText("Direct Debug")).assertCountEquals(0)
        click("Réglages")
        click("Afficher sur le jeu")
        waitFor("Classique, vertical")
        picture("sidebar-settings-night")
        press("Complet")
        waitUntil { hud == Hud(isShown = true, measures = Measure.entries.toSet()) }
        click("Mesures")
        waitFor("Chauffe : 64 %")
        click("RAM")
        compose.onAllNodes(hasText("Direct Shaders Delivery")).assertCountEquals(0)
        picture("sidebar-measures-night")
        press("Mesures")
        click("Design")
        press("Cadran")
        waitUntil { hud.design == HudDesign.Dial }
        press("Horizontal")
        waitUntil { hud.isHorizontal == true }
        picture("sidebar-design-night")
        press("Design")
        waitFor("Cadran, horizontal")
        click("Taille")
        waitFor("Transparence : 40 %")
        show("Pendant la partie : touche le HUD pour le tourner, glisse pour le placer, pince pour le redimensionner.")
        press("Taille et transparence")
        click("Position")
        click("Bas droite")
        picture("sidebar-hud-night")
        waitUntil { hud.measures == Measure.entries.toSet() - Measure.Ram && hud.corner == Corner.BottomEnd }
        show("Reprendre")
        click("Commandes")
        picture("sidebar-commands-menu-night")
        compose.onAllNodes(hasText("Coller le texte du téléphone")).assertCountEquals(0)
        click("Clavier")
        show("Le clavier s'ouvre seul quand tu touches une zone de texte.")
        for (key in listOf("Échap", "Entrée", "Tab", "Alt + Entrée")) compose.onAllNodes(hasText(key)).assertCountEquals(0)
        picture("sidebar-keyboard-night")
        click("Coller le texte du téléphone")
        click("Quitter")
        waitFor("sera perdue")
        picture("sidebar-closing-night")
        click("Rester")
        click("Fermer")
        assertEquals(listOf("battery", "limit 40", "paste", "resume", "close"), done)
    }

    @Test
    fun `a controller reaches the whole side bar after a touch`() {
        InstrumentationRegistry.getInstrumentation().setInTouchMode(true)
        var resumed = 0
        val sidebar = SidebarState(
            dmc.name, Smoothness(71.6, 58.2, 24.3), "21:45", isHot = false, hud = Hud(), readings = readings, showsTouchPad = true,
            limits = emptyList(), limit = 0, coolingLimit = null,
            peripherals = listOf(Peripheral(4, "Xbox Wireless Controller", Peripheral.Kind.Controller, player = 1)),
        )
        compose.setContent {
            val actions = SessionActions({ resumed++ }, {}, {}, {}, {}, {})
            DirectEcTheme(Theme.Night) { SessionOverlay(dmc.name, SessionState.Active("running"), false, sidebar, actions) }
        }
        fun isOn(text: String) = compose.onAllNodes(hasText(text) and isFocused()).fetchSemanticsNodes().isNotEmpty()
        fun press(key: Key) = compose.onAllNodes(isFocused())[0].performKeyInput { pressKey(key) }
        waitUntil { isOn("Reprendre") }
        press(Key.DirectionDown)
        waitUntil { isOn("Performances") }
        press(Key.DirectionLeft)
        waitUntil { isOn("Commandes") }
        press(Key.DirectionRight)
        waitUntil { isOn("Performances") }
        picture("sidebar-controller-night")
        press(Key.DirectionCenter)
        waitFor("Vitesse stable")
        repeat(4) { press(Key.DirectionUp) }
        waitUntil { isOn("Reprendre") }
        press(Key.DirectionLeft)
        waitUntil { isOn("Reprendre") }
        press(Key.DirectionCenter)
        waitUntil { resumed == 1 }
    }

    @Test
    fun `a controller goes into a page of the side bar and comes back where it was`() {
        InstrumentationRegistry.getInstrumentation().setInTouchMode(true)
        var resumed = 0
        var controls by mutableStateOf(Controls())
        val actions = SessionActions({ resumed++ }, {}, {}, {}, {}, {}, ControlActions({ controls = it }))
        var back: OnBackPressedDispatcher? = null
        compose.setContent {
            back = LocalOnBackPressedDispatcherOwner.current?.onBackPressedDispatcher
            val sidebar = SidebarState(
                dmc.name, Smoothness(71.6, 58.2, 24.3), "21:45", isHot = false, hud = Hud(), readings = readings, showsTouchPad = true,
                limits = emptyList(), limit = 0, coolingLimit = null, controls = controls,
                peripherals = listOf(Peripheral(4, "Xbox Wireless Controller", Peripheral.Kind.Controller, player = 1, vibrates = true)),
            )
            DirectEcTheme(Theme.Night) { SessionOverlay(dmc.name, SessionState.Active("running"), false, sidebar, actions) }
        }
        fun isOn(text: String) = compose.onAllNodes(hasText(text) and isFocused()).fetchSemanticsNodes().isNotEmpty()
        fun press(key: Key) = compose.onAllNodes(isFocused())[0].performKeyInput { pressKey(key) }
        waitUntil { isOn("Reprendre") }
        press(Key.ButtonR1)
        waitUntil { isOn("Performances") }
        press(Key.ButtonL1)
        waitUntil { isOn("Commandes") }
        press(Key.ButtonL1)
        compose.waitForIdle()
        assertTrue(isOn("Commandes"))
        compose.onNode(hasText("Vibrations")).requestFocus()
        press(Key.DirectionCenter)
        waitUntil { isOn("Sur") }
        press(Key.DirectionRight)
        waitUntil { controls.rumble == RumbleTarget.Controller }
        press(Key.DirectionLeft)
        press(Key.DirectionLeft)
        waitUntil { controls.rumble == RumbleTarget.Off }
        assertTrue(isOn("Sur"))
        picture("sidebar-page-controller-night")
        compose.runOnUiThread { back!!.onBackPressed() }
        waitUntil { isOn("Vibrations") }
        InstrumentationRegistry.getInstrumentation().setInTouchMode(true)
        compose.onNode(hasText("Vibrations")).performTouchInput { click() }
        waitUntil { compose.onAllNodes(hasText("Sur")).fetchSemanticsNodes().isNotEmpty() }
        InstrumentationRegistry.getInstrumentation().setInTouchMode(false)
        compose.runOnUiThread { back!!.onBackPressed() }
        waitUntil { isOn("Vibrations") }
        assertEquals(0, resumed)
        compose.runOnUiThread { back!!.onBackPressed() }
        waitUntil { resumed == 1 }
    }

    @Test
    fun `everything in the side bar is large enough for a thumb`() {
        val tasks = FakeTasks()
        val actions = SessionActions({}, {}, {}, {}, {}, {}, tasks = tasks)
        val sidebar = SidebarState(
            dmc.name, Smoothness(71.6, 58.2, 24.3), "21:45", isHot = false, hud = Hud(isShown = true), readings = readings, showsTouchPad = true,
            limits = frameLimits(listOf(60f, 90f, 120f, 144f), 0), limit = 60, coolingLimit = null, hasGyroscope = true,
        )
        compose.setContent { DirectEcTheme(Theme.Night) { SessionOverlay(dmc.name, SessionState.Active("running"), false, sidebar, actions) } }
        waitFor("Reprendre")
        val density = ApplicationProvider.getApplicationContext<Application>().resources.displayMetrics.density
        val bar = compose.onNodeWithTag("sidebar").fetchSemanticsNode().boundsInRoot
        for (menu in listOf("Commandes", "Performances", "Réglages")) {
            compose.onAllNodes(hasText(menu))[0].performClick()
            compose.waitForIdle()
            fun touched() = compose.onAllNodes(hasClickAction() and hasAnyAncestor(hasTestTag("sidebar"))).fetchSemanticsNodes()
            assertTrue("$menu: ${touched().size}", touched().size > 5)
            for (node in touched()) {
                assertTrue("$menu, ${node.config}", node.size.height / density >= 39)
                val end = node.positionInRoot.y + node.size.height
                assertTrue("$menu, ${node.config}: $end", node.positionInRoot.y >= bar.top && end <= bar.bottom + 1)
            }
        }
        for (part in Part.entries - setOf(Part.Assign, Part.Program, Part.Threads, Part.Stack)) {
            compose.runOnUiThread { actions.layout.open(Spot(part)) }
            compose.waitForIdle()
            for (node in compose.onAllNodes(hasClickAction() and hasAnyAncestor(hasTestTag("sidebar"))).fetchSemanticsNodes()) {
                assertTrue("$part, ${node.config}: ${node.size.height / density} dp", node.size.height / density >= 39)
            }
            compose.runOnUiThread { actions.layout.back() }
            compose.waitForIdle()
        }
    }

    @Test
    fun `the side bar changes what is added to the images`() {
        val settings = JsonObject(mapOf("frame_gen" to JsonPrimitive("x2")))
        var finishing by mutableStateOf(Finishing.of(settings))
        var hasNpu by mutableStateOf(true)
        var upscaler by mutableStateOf<UpscalerState?>(null)
        assertEquals(Finishing(images = 2), finishing)
        val actions = SessionActions({}, {}, {}, {}, {}, {}, finishImages = { finishing = it })
        compose.setContent {
            val state = SidebarState(
                dmc.name, Smoothness(71.6, 58.2, 24.3), "21:45", isHot = false, hud = Hud(), readings = readings, showsTouchPad = true,
                limits = frameLimits(listOf(60f, 90f, 120f, 144f), 0), limit = 0, coolingLimit = null,
                finishing = finishing, hasNpu = hasNpu, gpu = "Adreno (TM) 840", upscaler = upscaler,
            )
            DirectEcTheme(Theme.Night) { SessionOverlay(dmc.name, SessionState.Active("running"), true, state, actions) }
        }
        waitFor("Reprendre")
        click("Performances")
        waitFor("× 2, Équilibré")
        click("Opti'FrameGen")
        compose.onNode(hasText("Recommandé.")).performScrollTo()
        compose.onNode(hasText("Équilibré")).assertIsSelected()
        show("60 %")
        for (gone in listOf("Adaptatif", "× 4", "Agrandissement net")) compose.onAllNodes(hasText(gone)).assertCountEquals(0)
        click("× 3")
        waitUntil { finishing.images == 3 }
        assertEquals(mapOf("frame_gen" to JsonPrimitive("x3")), finishing.changesFrom(Finishing.of(settings)).toMap())
        for ((name, flow) in listOf("Éco" to "20 %", "Netteté" to "80 %")) {
            click(name)
            show(flow)
        }
        show("Suivi plus fin, moins d'images fantômes.")
        picture("sidebar-images-night")
        assertEquals(
            mapOf("frame_gen" to JsonPrimitive("x3"), "frame_preset" to JsonPrimitive("sharp")),
            finishing.changesFrom(Finishing.of(settings)).toMap(),
        )
        assertEquals(finishing, Finishing.of(finishing.changesFrom(Finishing.of(settings))))
        assertEquals(emptyMap<String, Any>(), finishing.changesFrom(finishing).toMap())

        assertNull(finishing.upscaler)

        finishing = Finishing(images = 2, upscaler = Upscaler.Fsr31)
        show("FSR 3.1")
        upscaler = UpscalerState("fsr31", "fsr31", 12)
        click("Netteté")
        assertEquals(Upscaler.Fsr4, finishing.upscaler)
        show("FSR\u00A03.1\u00A0→ FSR\u00A04.1.2\u00A0Lite")
        show("Le modèle se prépare, le jeu continue.")
        picture("sidebar-upscaler-night")
        upscaler = UpscalerState("fsr4", "fsr4", 12)
        show("FSR 4.1.2 Lite")
        show("Suivi plus fin, moins d'images fantômes.")
        upscaler = UpscalerState("fsr4", "fsr31", 12)
        show("Ce GPU n'accepte pas FSR 4.1.2 Lite : FSR 3.1 reste actif.")
        upscaler = UpscalerState("fsr4", "sgsr2", 11)
        show("FSR demande un jeu DirectX 12 : SGSR 2 reste actif.")
        click("Éco")
        assertEquals(Upscaler.Sgsr2, finishing.upscaler)
        assertEquals(JsonPrimitive("sgsr2"), finishing.changesFrom(Finishing(upscaler = Upscaler.Fsr31))["dlss"])
        assertEquals(Upscaler.Fsr31, FramePreset.Eco.upscalerFor("Samsung Xclipse 950"))

        hasNpu = false
        show("Ce téléphone n'a pas de NPU compatible.")
        compose.onNode(hasText("× 3")).assertIsNotEnabled()
        compose.onNode(hasText("× 2")).assertIsEnabled().assertIsSelected()
        picture("sidebar-images-no-npu-night")
        click("Désactivé")
        waitUntil { finishing.images == 1 }
        click("× 2")
        waitUntil { finishing.images == 2 }
        finishing = Finishing(images = 3)
        compose.onNode(hasText("× 2")).assertIsSelected()
        assertEquals(listOf(1, 2, 2), (1..3).map { Finishing(it).possible(hasNpu = false).images })
        assertEquals(listOf(1, 2, 3), (1..3).map { Finishing(it).possible(hasNpu = true).images })
    }

    @Test
    fun `what an older DirectEC kept is still understood`() {
        fun kept(name: String) = Finishing.of(JsonObject(mapOf("frame_gen" to JsonPrimitive(name)))).images
        assertEquals(listOf(2, 3, 1), listOf("adaptive", "x4", "off").map(::kept))
    }

    @Test
    fun `the side bar changes the way to play`() {
        val done = mutableListOf<String>()
        var controls by mutableStateOf(Controls())
        var awaited by mutableStateOf<Int?>(null)
        var peripherals by mutableStateOf(emptyList<Peripheral>())
        var canAllowRumble by mutableStateOf(false)
        val actions = SessionActions(
            {}, {}, {}, {}, {}, {},
            ControlActions({ controls = it }, { done += "arrange $it" }, { awaited = it }, { done += "test" }, { canAllowRumble = false }),
        )
        fun sidebar() = SidebarState(
            dmc.name, Smoothness(71.6, 58.2, 24.3), "21:45  ·  Batterie 78 %", isHot = false, hud = Hud(), readings = readings,
            showsTouchPad = controls.showsPad != false, limits = emptyList(), limit = 0, coolingLimit = null,
            controls = controls, peripherals = peripherals, canAllowRumble = canAllowRumble, hasGyroscope = true, awaited = awaited,
        )
        compose.setContent {
            DirectEcTheme(Theme.Night) { SessionOverlay(dmc.name, SessionState.Active("running"), false, sidebar(), actions) }
        }
        fun back() = compose.onNode(hasContentDescription("Retour")).performClick()
        click("Gyroscope")
        click("Viser en bougeant le téléphone")
        waitFor("Sensibilité verticale : 100 %")
        waitUntil { controls.aimsByGyro }
        picture("sidebar-touch-night")
        back()
        click("Boutons virtuels")
        click("Disposition")
        picture("sidebar-pad-night")
        compose.onAllNodes(hasText("Commandes"))[1].performScrollTo().performClick()
        click("RT")
        waitFor("« RT » envoie :")
        click("Le placer sur l'écran")
        click("Souris")
        click("Clic gauche")
        waitFor("RT → Clic gauche")
        click("A")
        click("Clavier")
        show("Entrée")
        picture("sidebar-command-night")
        click("Espace")
        waitFor("A → Espace")
        waitUntil { controls.touch.size == 2 }
        show("Stick droit")
        val sticks = compose.onAllNodes(hasContentDescription("Suivant"))
        sticks[0].performScrollTo().performClick()
        waitFor("ZQSD")
        picture("sidebar-commands-night")
        val space = Command(Command.Kind.Key, 57)
        assertEquals(mapOf("RT" to Command(Command.Kind.Mouse, BUTTON_LEFT), "A" to space), controls.touch)
        waitUntil { controls.sticks == mapOf("left-stick" to StickUse.Letters) }
        click("A → Espace")
        click("Manette")
        click("A")
        waitUntil { controls.touch.keys == setOf("RT") }
        click("Remettre les commandes d'origine")
        waitUntil { controls.touch.isEmpty() && controls.sticks.isEmpty() }
        back()
        click("Afficher les boutons")
        waitUntil { controls.showsPad == false }
        back()
        waitFor("Non connectée")
        click("Périphériques")
        waitFor("Aucun. Branche ou associe")
        peripherals = listOf(
            Peripheral(4, "Xbox Wireless Controller", Peripheral.Kind.Controller, player = 1, battery = 80, vibrates = true),
            Peripheral(5, "Logitech G305", Peripheral.Kind.Mouse),
        )
        waitFor("Manette, joueur 1  ·  batterie 80 %")
        picture("sidebar-devices-night")
        back()
        waitFor("Joueur 1, 80 %")
        click("Manette")
        picture("sidebar-controls-night")
        show("Changer un bouton")
        click("A/B et X/Y inversés")
        waitUntil { controls.buttons == Pad.lettersSwapped }
        click("Changer un bouton")
        click("LB ← LB")
        waitFor("à associer à « LB »")
        assertEquals(Pad.LEFT_SHOULDER, awaited)
        click("Annuler")
        back()
        back()
        click("Vibrations")
        click("Tester la manette")
        picture("sidebar-rumble-night")
        val next = compose.onNode(hasContentDescription("Suivant"))
        repeat(3) { next.performClick() }
        waitUntil { controls.rumble == RumbleTarget.Both }
        click("Tester la manette et le téléphone")
        controls = controls.copy(rumble = RumbleTarget.Phone)
        click("Tester le téléphone")
        controls = controls.copy(rumble = RumbleTarget.Controller)
        waitFor("Tester la manette")
        peripherals = peripherals.map { it.copy(vibrates = false) }
        waitFor("Cette manette ne propose pas de vibrations à Android.")
        compose.onNodeWithText("Tester la manette").assertIsNotEnabled()
        canAllowRumble = true
        click("Activer les vibrations")
        waitUntil { !canAllowRumble }
        peripherals = emptyList()
        waitFor("Aucune manette connectée.")
        controls = controls.copy(rumble = RumbleTarget.Auto)
        click("Tester le téléphone")
        controls = controls.copy(rumble = RumbleTarget.Off)
        waitUntil { compose.onAllNodes(hasText("Tester", substring = true)).fetchSemanticsNodes().isEmpty() }
        assertEquals(listOf("arrange null", "arrange RT", "test", "test", "test", "test"), done)
    }

    @Test
    fun `the programs of the game are shown and managed`() {
        val tasks = FakeTasks()
        var resumed = 0
        val actions = SessionActions({ resumed++ }, {}, {}, {}, {}, {}, tasks = tasks)
        val sidebar = SidebarState(
            dmc.name, Smoothness(71.6, 58.2, 24.3), "21:45", isHot = false, hud = Hud(), readings = readings, showsTouchPad = true,
            limits = emptyList(), limit = 0, coolingLimit = null,
        )
        compose.setContent {
            DirectEcTheme(Theme.Night) { SessionOverlay(dmc.name, SessionState.Active("running"), false, sidebar, actions) }
        }
        click("Performances")
        assertEquals(0, tasks.reads)
        click("Processus")
        waitFor("programmes")
        picture("tasks-list-night")
        compose.onAllNodes(hasText("services.exe")).assertCountEquals(0)
        click("Afficher ceux de Windows")
        waitFor("services.exe")
        click("DevilMayCry4SpecialEdition.exe")
        waitFor("compressés ou déplacés")
        show("Voir les threads")
        tasks.isUnreadable = true
        val reads = tasks.reads
        waitUntil { tasks.reads >= reads + 2 }
        compose.waitForIdle()
        show("Voir les threads")
        tasks.isUnreadable = false
        picture("tasks-night")
        tasks.isRefusing = true
        click("Haute")
        waitFor("Android a refusé cette priorité")
        assertEquals(emptyList<String>(), tasks.done)
        tasks.isRefusing = false
        click("Haute")
        waitUntil { tasks.done == listOf("priority 4242 High") }
        click("Voir les threads")
        waitFor("TID 4243")
        click("dxvk-submit")
        waitFor("code créé en mémoire + 1f40")
        show("Relire")
        picture("tasks-stack-night")
        repeat(2) { compose.onNode(hasContentDescription("Retour")).performClick() }
        click("Arrêter")
        waitFor("seront perdues")
        click("Annuler")
        assertEquals(1, tasks.done.size)
        click("Arrêter")
        click("Arrêter")
        waitUntil { compose.onAllNodes(hasText("DevilMayCry4SpecialEdition.exe")).fetchSemanticsNodes().isEmpty() }
        click("wineserver")
        waitFor("Voir les threads")
        compose.onAllNodes(hasText("Arrêter")).assertCountEquals(0)
        compose.onAllNodes(hasText("Gestionnaire des tâches", substring = true)).assertCountEquals(0)
        assertEquals(0, resumed)
        assertEquals(listOf("priority 4242 High", "end 4242"), tasks.done)
    }

    @Test
    fun `the buttons of the screen can be moved`() {
        var game by mutableStateOf(Color.White)
        var hasChosen by mutableStateOf(false)
        val done = mutableListOf<String>()
        var places by mutableStateOf(emptyMap<String, Place>())
        val touch = mapOf(
            "A" to Command(Command.Kind.Key, 57), "RT" to Command(Command.Kind.Mouse, BUTTON_LEFT),
            "B" to Command(Command.Kind.Key, 14), "X" to Command(Command.Kind.Key, 18),
        )
        val chosen = mapOf("A" to Place(-0.05f, -0.1f, 1.5f), "arrows" to Place(0.06f, -0.12f))
        val actions = SessionActions({}, {}, {}, {}, {}, {})
        compose.setContent {
            DirectEcTheme(Theme.Night) {
                Box(Modifier.fillMaxSize().background(game)) {
                    key(places) {
                        val settings = Controls(places = places, touch = touch)
                        AndroidView({ TouchPadView(it, settings, KeyboardLayout.French, { _, _ -> }, { _, _ -> }) }, Modifier.fillMaxSize())
                    }
                    val arranging = Arranging(hasChosen, { done += if (it > 1) "bigger" else "smaller" }, { done += "reset" }, { done += "end" }, hasChosen, { done += "split" })
                    SessionOverlay(dmc.name, SessionState.Active("running"), false, null, actions, arranging)
                }
            }
        }
        waitFor("Touche un bouton")
        picture("pad-white")
        places = chosen
        game = Color.Black
        hasChosen = true
        waitFor("change sa taille")
        picture("pad-black")
        press("Agrandir")
        press("Regrouper")
        press("Tout remettre")
        press("Terminer")
        assertEquals(listOf("bigger", "split", "reset", "end"), done)
    }

    @Test
    fun `saves are copied after a game, even a crashed one`() {
        val core = FakeCore.ready().apply { hasNewSaves = true }
        val model = show(core, Theme.Day, games)
        model.ended(null)
        waitUntil { core.saves.size == 1 }
    }

    @Test
    fun `tips guide the first launch`() {
        val model = show(FakeCore.ready(), Theme.Night, showsTips = true)
        waitFor("Découvrir DirectEC  1/6")
        whole("tip-navigation-night")
        press("Compris")
        waitFor("Lancer un jeu  1/3")
        whole("tip-add-night")
        press("Compris")
        waitUntil { model.preferences.seenTips.value == setOf("Navigate", "AddGame") }
        click("Ajouter un jeu")
        waitFor("Lancer un jeu  2/3")
        press("Tout passer")
        waitUntil { model.preferences.seenTips.value.size == Tip.entries.size }
        compose.onAllNodes(hasText("Compris")).assertCountEquals(0)
    }

    @Test
    fun `two touches on the logo lead to Discord, one does nothing`() {
        val application = ApplicationProvider.getApplicationContext<Application>()
        val model = show(FakeCore.ready(), Theme.Night, games, showsTips = true)
        model.preferences.changeSeenTips(Tip.entries.map { it.name }.toSet() - "Discord")
        waitFor("Découvrir DirectEC  6/6")
        waitFor("Touche deux fois le logo pour rejoindre notre Discord.")
        compose.onAllNodes(hasText("Tout passer")).assertCountEquals(0)
        whole("tip-discord-night")
        press("Compris")
        waitUntil { "Discord" in model.preferences.seenTips.value }

        val logo = compose.onNode(hasText("DirectEC"))
        logo.performTouchInput { click() }
        compose.mainClock.advanceTimeBy(1_000)
        compose.onAllNodes(hasText("Rejoindre")).assertCountEquals(0)
        logo.performTouchInput { doubleClick() }
        waitFor("KCDQ - Android Community")
        val card = compose.onNode(SemanticsMatcher.expectValue(SemanticsProperties.PaneTitle, "Discord"))
        card.assertWidthIsEqualTo(244.dp)
        val height = with(compose.density) { card.fetchSemanticsNode().size.height.toDp() }
        assertTrue("$height", height in 126.dp..142.dp)
        whole("discord-night")
        press("Fermer")
        waitUntil { !model.isDiscordOpen.value }
        assertNull(shadowOf(application).nextStartedActivity)

        logo.performTouchInput { doubleClick() }
        waitFor("Rejoindre")
        press("Rejoindre")
        waitUntil { !model.isDiscordOpen.value }
        val asked = shadowOf(application).nextStartedActivity
        assertEquals(Intent.ACTION_VIEW, asked.action)
        assertEquals("https://discord.gg/XXbu2WUKPa", asked.dataString)
    }

    @Test
    fun `the card of Discord is clear by day`() {
        show(FakeCore.ready(), Theme.Day, games).showDiscord()
        waitFor("KCDQ - Android Community")
        whole("discord-day")
    }

    @Test
    @Config(qualifiers = PORTRAIT)
    fun `Discord is one line away for a controller`() {
        val model = show(FakeCore.ready(), Theme.Night, games)
        model.showDiscord()
        waitFor("KCDQ - Android Community")
        whole("discord-portrait-night")
        press("Fermer")
        model.open(Screen.About)
        click("Discord")
        waitFor("KCDQ - Android Community")
        whole("discord-about-night")
        shadowOf(ApplicationProvider.getApplicationContext<Application>()).checkActivities(true)
        press("Rejoindre")
        waitFor("Aucune application ne peut ouvrir ce lien.")
        assertTrue(model.isDiscordOpen.value)
    }

    private fun press(text: String) = compose.onAllNodes(hasText(text))[0].performClick()

    private fun whole(name: String) {
        compose.waitForIdle()
        captureScreenRoboImage(File(System.getProperty("directec.pictures"), "$name.png").path)
    }

    @Test
    fun `the licences tell what is inside and what is not free`() {
        val model = show(FakeCore.ready(), Theme.Night)
        model.open(Screen.ComponentLicences)
        waitFor("Dans l'application")
        picture("licences-night")
        val list = compose.onNode(hasScrollToNodeAction())
        for (name in listOf("Noto Emoji animés", "Fluent Emoji")) list.performScrollToNode(hasText(name))
        list.performScrollToNode(hasText("Modules Windows"))
        compose.onNode(hasText("propriétaires de Microsoft", substring = true)).performScrollTo().assertIsDisplayed()
        list.performScrollToNode(hasText("Lire leurs licences"))
        click("Lire leurs licences")
        waitFor("■ adler2")
        picture("licences-text-night")
        val text = compose.onNode(hasScrollToNodeAction())
        for (name in listOf("androidx.compose", "libgnutls", "Fossilize")) text.performScrollToNode(hasText(name, substring = true))
    }

    private fun scrollTo(text: String) = compose.onNode(hasScrollToNodeAction()).performScrollToNode(hasText(text))

    @Test
    fun `the settings are listed`() {
        val model = show(FakeCore.ready(), Theme.Day)
        model.open(Screen.Main(Tab.Options))
        waitFor("Mode de rotation")
        click("Console")
        waitFor("comme sur une console")
        picture("settings-day")
        scrollTo("Animation d'ouverture")
        click("Animation d'ouverture")
        for (sound in listOf("Sons des touches", "Touches de la manette", "Téléchargement terminé")) {
            scrollTo(sound)
            click(sound)
        }
        waitUntil { !model.preferences.options.value.playsDownloadSound }
        picture("settings-sounds-day")
        val kept = Preferences(ApplicationProvider.getApplicationContext()).options.value
        assertEquals(Rotation.Console, kept.rotation)
        assertFalse(kept.playsOpening || kept.playsSounds || kept.playsPadSounds || kept.playsDownloadSound)
        for (link in listOf("Stockage", "Aide", "À propos")) scrollTo(link)
        picture("settings-links-day")
    }

    @Test
    fun `about leads to the phone, the updates and the texts`() {
        val model = show(FakeCore.ready(), Theme.Night)
        model.open(Screen.About)
        compose.onNodeWithContentDescription("Logo de DirectEC").assertIsDisplayed()
        picture("about-night")
        scrollTo("Infos de l'appareil")
        click("Infos de l'appareil")
        waitFor("Adreno (TM) 840")
        picture("device-night")
        scrollTo("Compatibilité DirectX")
        scrollTo("DirectX 12.2")
        waitFor("sparseResidencyAliased, shaderResourceResidency")
        picture("device-directx-night")
        for ((text, words) in listOf(LegalText.Terms to "7. Marques", LegalText.Privacy to "Autorisations d'Android")) {
            model.open(Screen.Legal(text))
            waitFor("Version du")
            scrollTo(words)
        }
        picture("privacy-night")
        model.open(Screen.Updates)
        waitFor("Vérifier maintenant")
        picture("updates-night")
    }

    @Test
    fun `the room is told, and can be made`() {
        val core = FakeCore.ready()
        val folder = File(ApplicationProvider.getApplicationContext<Application>().cacheDir, "Hollow").apply { mkdirs() }
        File(folder.parentFile, "leftover.zip").writeBytes(ByteArray(10))
        shadowOf(ApplicationProvider.getApplicationContext<Application>().getSystemService(StorageStatsManager::class.java))
            .setStorageDeviceFreeAndTotalBytes(StorageManager.UUID_DEFAULT, 612_000_000_000, 1_024_000_000_000)
        val model = show(core, Theme.Night, listOf(games[1].copy(folder = folder.path, isCopied = true)))
        model.open(Screen.Storage)
        waitFor("libres sur 1,0 To")
        waitFor("DirectEC et ses jeux")
        waitUntil { compose.onAllNodes(hasText("Mesure en cours…")).fetchSemanticsNodes().isEmpty() }
        picture("storage-night")
        scrollTo("Vider le cache")
        click("Vider le cache")
        waitFor("Supprime aussi les shaders")
        compose.onAllNodes(hasText("Vider le cache"))[1].performClick()
        waitUntil { core.caches == 0L && !File(folder.parentFile, "leftover.zip").exists() }
        scrollTo("DXVK 3.2.1 (officiel, x86)")
        picture("storage-components-night")
        compose.onNodeWithContentDescription("Supprimer DXVK 3.2.1 (officiel, x86)").performClick()
        waitFor("Supprimer DXVK 3.2.1 (officiel, x86) ?")
        compose.onNode(hasText("Supprimer")).performClick()
        waitUntil { "components/remove" in core.calls }
    }

    @Test
    @Config(qualifiers = PORTRAIT)
    fun `a problem can be told`() {
        val model = show(FakeCore.ready(), Theme.Night)
        model.open(Screen.Feedback)
        waitFor("Commentaires")
        compose.onNode(hasText("Continuer sur GitHub")).assertIsNotEnabled()
        compose.onNode(hasText("Description du problème")).performTextInput("L'image devient noire après la vidéo.")
        compose.onNode(hasText("Continuer sur GitHub")).assertIsEnabled()
        picture("feedback-portrait-night")
        click("Revoir les info-bulles")
        waitUntil { model.preferences.seenTips.value.isEmpty() && model.screens.value.last() == Screen.Main(Tab.Games) }
    }

    @Test
    fun `a game added long ago is read again, once`() {
        val old = dmc.copy(id = "old", api = "d3d9", reading = 0, player = JsonObject(mapOf("width" to JsonPrimitive(1920))))
        val model = show(FakeCore.ready(), Theme.Night, listOf(old, dmc.copy(id = "new", api = "d3d12")))
        val game = { id: String -> model.library.games.value.first { it.id == id } }
        waitUntil { game("old").reading == READING }
        assertEquals("d3d11", game("old").api)
        assertEquals(old.player, game("old").player)
        assertEquals("d3d12", game("new").api)
    }

    @Test
    fun `Big Picture opens for whoever is signed in`() {
        val core = FakeCore.ready()
        core.steam = """{"is_installed":true,"program":"/steam/steam.exe","apps":[]}"""
        val model = show(core, Theme.Night, showsPages = true)
        waitUntil { model.steam.value?.program != null && model.hardware.value != null }
        var shows = 0
        val launches = mutableListOf<SessionLaunch>()
        val open = { model.openBigPicture({ launches += it }) { shows++ } }
        open()
        waitUntil { model.screens.value.last() == Screen.SteamSignIn }
        assertEquals(0, shows)
        model.back()
        model.preferences.change { it.copy(usesSteamClient = true) }
        open()
        waitUntil { launches.isNotEmpty() }
        assertEquals("true", launches.single().request.target["big_picture"]?.jsonPrimitive?.content)
        assertEquals(0, shows)
    }

    @Test
    fun `the wait for Big Picture tells what it waits for`() {
        var stage by mutableStateOf<BigPicture.Stage>(BigPicture.Stage.Fetching(31_000_000, 51_573_388))
        val done = mutableListOf<String>()
        compose.setContent {
            DirectEcTheme(Theme.Night) { OpeningCover(stage, { done += "again" }, { done += "client" }, { done += "back" }) }
        }
        waitFor("Première ouverture")
        picture("big-picture-first")
        stage = BigPicture.Stage.Failed("Big Picture ne répond pas. Réessaie, ou ouvre le client Windows.")
        waitFor("ne répond pas")
        picture("big-picture-failed")
        listOf("Réessayer", "Client Windows", "Retour").forEach { compose.onNode(hasText(it)).performClick() }
        assertEquals(listOf("again", "client", "back"), done)
        stage = BigPicture.Stage.Shown
        compose.waitUntil { compose.onAllNodes(hasText("Réessayer")).fetchSemanticsNodes().isEmpty() }
    }

    @Test
    fun `the player chooses the disk of a game`() {
        val places = listOf(InstallPlace(null, "Téléphone", 120_000_000_000), InstallPlace("/storage/1", "SanDisk", 900_000_000_000), InstallPlace("/storage/2", "Carte SD", 9_000_000))
        var chosen: InstallPlace? = null
        compose.setContent {
            DirectEcTheme(Theme.Night) { PlaceDialog("Black Myth: Wukong", 130_000_000_000, places, "/storage/1", {}) { chosen = it } }
        }
        waitFor("Où l'installer ?")
        compose.onNode(isDialog()).captureRoboImage(File(System.getProperty("directec.pictures"), "place-night.png").path)
        compose.onNode(hasText("Carte SD") and hasClickAction()).assertIsNotEnabled()
        compose.onNode(hasText("Téléphone") and hasClickAction()).assertIsNotEnabled()
        compose.onNode(hasText("SanDisk") and hasClickAction()).performClick()
        assertEquals("/storage/1", chosen?.volume)
    }
}
