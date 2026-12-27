// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.
package io.github.spetnaz971.directec

import android.app.Application
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Surface
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.semantics.SemanticsNode
import androidx.compose.ui.semantics.SemanticsProperties
import androidx.compose.ui.semantics.getOrNull
import androidx.compose.ui.test.hasText
import androidx.compose.ui.test.isRoot
import androidx.compose.ui.test.junit4.v2.createComposeRule
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.performScrollTo
import androidx.test.core.app.ApplicationProvider
import com.github.takahirom.roborazzi.captureRoboImage
import io.github.spetnaz971.directec.core.Core
import io.github.spetnaz971.directec.core.Language
import io.github.spetnaz971.directec.core.Smoothness
import io.github.spetnaz971.directec.core.Texts
import io.github.spetnaz971.directec.core.tr
import io.github.spetnaz971.directec.core.trCore
import io.github.spetnaz971.directec.data.Controls
import io.github.spetnaz971.directec.data.Game
import io.github.spetnaz971.directec.data.Hud
import io.github.spetnaz971.directec.data.Preferences
import io.github.spetnaz971.directec.data.Readings
import io.github.spetnaz971.directec.data.SteamStore
import io.github.spetnaz971.directec.data.Stores
import io.github.spetnaz971.directec.data.Theme
import io.github.spetnaz971.directec.data.Wallpaper
import io.github.spetnaz971.directec.data.frameLimits
import io.github.spetnaz971.directec.session.ControlActions
import io.github.spetnaz971.directec.session.Part
import io.github.spetnaz971.directec.session.Spot
import io.github.spetnaz971.directec.session.Peripheral
import io.github.spetnaz971.directec.session.SessionActions
import io.github.spetnaz971.directec.session.SessionOverlay
import io.github.spetnaz971.directec.session.SessionState
import io.github.spetnaz971.directec.session.SidebarState
import io.github.spetnaz971.directec.ui.App
import io.github.spetnaz971.directec.ui.AppModel
import io.github.spetnaz971.directec.ui.DirectEcTheme
import io.github.spetnaz971.directec.ui.LegalText
import io.github.spetnaz971.directec.ui.Screen
import io.github.spetnaz971.directec.ui.Tab
import io.github.spetnaz971.directec.ui.Tip
import io.github.spetnaz971.directec.ui.readableDate
import io.github.spetnaz971.directec.ui.readableDuration
import io.github.spetnaz971.directec.ui.readableSize
import java.io.File
import java.io.IOException
import java.util.Locale
import kotlinx.coroutines.runBlocking
import kotlinx.serialization.json.JsonObject
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config
import org.robolectric.annotation.GraphicsMode

private const val ENDLESS = "w896dp-h9000dp-port-mdpi"

@RunWith(RobolectricTestRunner::class)
@GraphicsMode(GraphicsMode.Mode.NATIVE)
@Config(sdk = [36], qualifiers = ENDLESS)
class LanguagesTest {
    @get:Rule
    val compose = createComposeRule()

    private val context = ApplicationProvider.getApplicationContext<Application>()
    private val translated = listOf(Language.Spanish, Language.Portuguese, Language.Russian)
    private val game = Game(
        id = "devil-may-cry-4", name = "Devil May Cry 4", folder = "/storage/emulated/0/Jeux/DMC4",
        executable = "DevilMayCry4SpecialEdition.exe", fingerprint = "0123456789abcdef", inspection = JsonObject(emptyMap()),
        is32Bit = true, api = "d3d11", playedSeconds = 5_400, impossibleAntiCheats = listOf("tencent-ace"),
    )

    private fun speak(language: Language, vararg phone: Locale) = Texts.speak(context.assets, language, phone.toList())

    @After
    fun speakFrench() = speak(Language.French)

    private fun modelOf(backend: FakeCore): AppModel {
        val offline = SteamStore { throw IOException("offline") }
        return AppModel(context, backend, offline, stores = Stores(context, Core(context, backend))) { throw IOException("not a picture") }
    }

    @Test
    fun `the phone decides when the player asks for it`() {
        assertEquals(Language.French, Preferences(context).options.value.language)
        val phones = mapOf(
            listOf(Locale.forLanguageTag("ru-RU")) to Language.Russian,
            listOf(Locale.GERMANY, Locale.forLanguageTag("pt-BR")) to Language.Portuguese,
            listOf(Locale.JAPAN) to Language.French,
            emptyList<Locale>() to Language.French,
        )
        for ((phone, expected) in phones) assertEquals(expected, Language.System.resolved(phone))
        assertEquals(Language.Spanish, Language.Spanish.resolved(listOf(Locale.FRANCE)))
    }

    @Test
    fun `numbers and dates follow the language`() {
        fun files(vararg counts: Int) = counts.map { tr(it, "{0} fichier|{0} fichiers") }
        assertEquals(listOf("0 fichier", "1 fichier", "2 fichiers"), files(0, 1, 2))
        speak(Language.Spanish)
        assertEquals(listOf("0 archivos", "1 archivo", "2 archivos"), files(0, 1, 2))
        assertEquals("24 de diciembre de 2026", readableDate("2026-12-24"))
        speak(Language.Portuguese)
        assertEquals("24 de dezembro de 2026", readableDate("2026-12-24"))
        speak(Language.Russian)
        assertEquals(
            listOf("0 файлов", "1 файл", "3 файла", "5 файлов", "11 файлов", "12 файлов", "21 файл", "22 файла"),
            files(0, 1, 3, 5, 11, 12, 21, 22),
        )
        assertEquals("24 декабря 2026", readableDate("2026-12-24"))
        assertEquals("1,5 МБ", readableSize(1_536_000))
        assertEquals("1 ч 05", readableDuration(3_900))
    }

    @Test
    fun `texts of the core are translated, names in them are not`() {
        speak(Language.Spanish)
        assertEquals("Falta una biblioteca: d3dx9_43.dll", trCore("Bibliothèque manquante : d3dx9_43.dll"))
        assertEquals("Cierre inesperado del juego", trCore("Plantage du jeu"))
        assertEquals("something : new", trCore("something : new"))
        assertEquals("¿Quitar {0}?", tr("Retirer {0} ?", "{0}"))
    }

    private fun SemanticsNode.texts(): List<String> =
        config.getOrNull(SemanticsProperties.Text).orEmpty().map { it.text } +
            config.getOrNull(SemanticsProperties.ContentDescription).orEmpty() + children.flatMap { it.texts() }

    private fun writeNews() {
        val article = """{"id":"a","date":"2026-12-22","title":"Bienvenue","text":"Pour les jeux",
            "translations":{"es":{"title":"Hola","text":"Texto"},"pt":{"title":"Oi","text":"Texto"},"ru":{"title":"Привет","text":"Текст"}}}"""
        File(context.filesDir, "news.json")
            .writeText("""{"feed":{"schema":1,"news":[$article]},"checkedAt":${System.currentTimeMillis()}}""")
    }

    private val french = Regex("[àèêîôùœ]|\\b(le|les|des|une|du|pour|dans|jeu|avec)\\b", RegexOption.IGNORE_CASE)

    private fun leftovers(where: String): List<String> {
        compose.waitForIdle()
        val table = Texts.table(context.assets, Texts.language)
        val same = table.values.toSet()
        return compose.onAllNodes(isRoot()).fetchSemanticsNodes().flatMap { it.texts() }.distinct()
            .filter { text -> text !in same && Language.entries.none { it.label == text } }
            .filter { it in table || (Texts.language == Language.Russian && french.containsMatchIn(it)) }
            .map { "$where: $it" }
    }

    @Test
    fun `no screen keeps a French text`() {
        writeNews()
        context.applicationInfo.nativeLibraryDir = "/directec-libraries"
        val model = modelOf(FakeCore.ready())
        model.preferences.changeSeenTips(Tip.entries.map { it.name }.toSet())
        model.preferences.change { it.copy(wallpaper = Wallpaper.Plain) }
        runBlocking { model.library.save(game) }
        compose.setContent {
            DirectEcTheme(Theme.Night) {
                Surface(Modifier.fillMaxSize(), color = MaterialTheme.colorScheme.background) { App(model) }
            }
        }
        compose.runOnUiThread { model.examine(game, "crash") }
        compose.waitUntil(5_000) {
            compose.waitForIdle()
            model.doctor.state.value.consultation != null
        }
        val screens = Tab.entries.map { Screen.Main(it) } + listOf(
            Screen.GamePage(game.id), Screen.Engine(game.id), Screen.Modules(game.id), Screen.Saves(game.id), Screen.Shaders(game.id),
            Screen.AddGame, Screen.Log, Screen.About, Screen.ComponentLicences, Screen.Device, Screen.Storage, Screen.Feedback,
            Screen.Updates, Screen.Legal(LegalText.Terms), Screen.Legal(LegalText.Privacy), Screen.Personalize,
        )
        val found = translated.flatMap { language ->
            compose.runOnUiThread { speak(language) }
            screens.flatMap { screen ->
                compose.runOnUiThread { model.open(screen) }
                leftovers("$language, $screen").also { compose.runOnUiThread { model.back() } }
            }
        }
        assertTrue(found.joinToString("\n"), found.isEmpty())
    }

    @Test
    fun `the side bar is translated while a game runs`() {
        var controls by mutableStateOf(Controls())
        val actions = SessionActions({}, {}, {}, {}, {}, {}, ControlActions({ controls = it }, {}, {}, {}), FakeTasks())
        val pad = Peripheral(1, "Xbox", Peripheral.Kind.Controller, player = 1, battery = 60, vibrates = true)
        compose.setContent {
            val state = SidebarState(
                game.name, Smoothness(71.6, 58.2, 24.3), "21:45", isHot = true, hud = Hud(isShown = true), readings = Readings(heat = 64),
                showsTouchPad = true, limits = frameLimits(listOf(60f, 90f, 120f, 144f), 0), limit = 60, coolingLimit = 30,
                controls = controls, peripherals = listOf(pad), hasGyroscope = true,
            )
            DirectEcTheme(Theme.Night) { SessionOverlay(game.name, SessionState.Active("running"), true, state, actions) }
        }
        val found = translated.flatMap { language ->
            compose.runOnUiThread { speak(language) }
            listOf("Commandes", "Performances", "Réglages", "Quitter").flatMap { page ->
                compose.waitForIdle()
                compose.onAllNodes(hasText(tr(page)))[0].performScrollTo().performClick()
                leftovers("$language, $page")
            } + Part.entries.flatMap { part ->
                val spot = when (part) {
                    Part.Assign -> Spot(part, "A", "A")
                    Part.Program, Part.Threads -> Spot(part, "4242", "4242")
                    Part.Stack -> Spot(part, "4242/4243", "4243")
                    else -> Spot(part)
                }
                compose.runOnUiThread { actions.layout.open(spot) }
                compose.waitForIdle()
                leftovers("$language, $part").also { compose.runOnUiThread { actions.layout.back() } }
            }
        }
        assertTrue(found.joinToString("\n"), found.isEmpty())
    }

    private fun pictures(language: Language) {
        context.applicationInfo.nativeLibraryDir = "/directec-libraries"
        val model = modelOf(FakeCore.ready())
        model.preferences.changeSeenTips(Tip.entries.map { it.name }.toSet())
        model.preferences.change { it.copy(wallpaper = Wallpaper.Plain) }
        runBlocking { model.library.save(game) }
        speak(language)
        compose.setContent {
            DirectEcTheme(Theme.Night) {
                Surface(Modifier.fillMaxSize(), color = MaterialTheme.colorScheme.background) { App(model) }
            }
        }
        for (screen in listOf(Screen.Main(Tab.Games), Screen.Main(Tab.Options), Screen.GamePage(game.id), Screen.Engine(game.id))) {
            compose.runOnUiThread { model.open(screen) }
            compose.waitForIdle()
            val name = "${language.code}-${screen.toString().substringBefore('(').lowercase()}${if (screen == Screen.Main(Tab.Options)) "-options" else ""}"
            compose.onNode(isRoot()).captureRoboImage(File(System.getProperty("directec.pictures"), "$name.png").path)
        }
    }

    @Test
    @Config(qualifiers = "w405dp-h896dp-port-xxhdpi")
    fun `Russian has its own letters`() = pictures(Language.Russian)

    @Test
    @Config(qualifiers = "w896dp-h405dp-land-xxhdpi")
    fun `Spanish fits in landscape`() = pictures(Language.Spanish)

    @Test
    @Config(qualifiers = "w405dp-h896dp-port-xxhdpi")
    fun `Portuguese fits in portrait`() = pictures(Language.Portuguese)
}
