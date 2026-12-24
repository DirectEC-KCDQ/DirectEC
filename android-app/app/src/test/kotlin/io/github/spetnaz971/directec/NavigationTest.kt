// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.
package io.github.spetnaz971.directec

import android.app.Application
import android.view.InputDevice
import android.view.KeyEvent
import android.view.MotionEvent
import android.view.View
import android.view.inputmethod.InputMethodManager
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Surface
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Rect
import androidx.compose.ui.input.InputMode
import androidx.compose.ui.input.InputModeManager
import androidx.compose.ui.input.key.Key
import androidx.compose.ui.platform.LocalInputModeManager
import androidx.compose.ui.platform.LocalView
import androidx.compose.ui.semantics.SemanticsActions
import androidx.compose.ui.semantics.SemanticsNode
import androidx.compose.ui.semantics.SemanticsProperties
import androidx.compose.ui.semantics.getOrNull
import androidx.compose.ui.test.ComposeTimeoutException
import androidx.compose.ui.test.ExperimentalTestApi
import androidx.compose.ui.test.SemanticsMatcher
import androidx.compose.ui.test.assertIsFocused
import androidx.compose.ui.test.hasScrollToNodeAction
import androidx.compose.ui.test.hasSetTextAction
import androidx.compose.ui.test.hasText
import androidx.compose.ui.test.isFocused
import androidx.compose.ui.test.isRoot
import androidx.compose.ui.test.junit4.v2.createComposeRule
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.performKeyInput
import androidx.compose.ui.test.performMouseInput
import androidx.compose.ui.test.performSemanticsAction
import androidx.compose.ui.test.performTextInput
import androidx.compose.ui.test.pressKey
import androidx.compose.ui.test.waitUntilAtLeastOneExists
import androidx.compose.ui.unit.toSize
import androidx.test.core.app.ApplicationProvider
import androidx.test.platform.app.InstrumentationRegistry
import com.github.takahirom.roborazzi.captureRoboImage
import io.github.spetnaz971.directec.core.Core
import io.github.spetnaz971.directec.data.Game
import io.github.spetnaz971.directec.data.SteamStore
import io.github.spetnaz971.directec.data.Stores
import io.github.spetnaz971.directec.data.Theme
import io.github.spetnaz971.directec.data.Wallpaper
import io.github.spetnaz971.directec.ui.App
import io.github.spetnaz971.directec.ui.AppModel
import io.github.spetnaz971.directec.ui.DirectEcTheme
import io.github.spetnaz971.directec.ui.LegalText
import io.github.spetnaz971.directec.ui.Margin
import io.github.spetnaz971.directec.ui.Screen
import io.github.spetnaz971.directec.ui.Steering
import io.github.spetnaz971.directec.ui.Tab
import io.github.spetnaz971.directec.ui.Tip
import java.io.File
import java.io.IOException
import kotlinx.coroutines.runBlocking
import kotlinx.serialization.json.JsonObject
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.Shadows.shadowOf
import org.robolectric.annotation.Config
import org.robolectric.annotation.GraphicsMode

@OptIn(ExperimentalTestApi::class)
@RunWith(RobolectricTestRunner::class)
@GraphicsMode(GraphicsMode.Mode.NATIVE)
@Config(sdk = [36], qualifiers = "w896dp-h405dp-land-xxhdpi")
class NavigationTest {
    @get:Rule
    val compose = createComposeRule()

    private lateinit var input: InputModeManager
    private lateinit var view: View
    private var backs = 0
    private var calls = 0

    private val steering by lazy { Steering(view.rootView, model::turnTab, { calls++ }) { backs++ } }
    private val model by lazy {
        val application = ApplicationProvider.getApplicationContext<Application>()
        application.applicationInfo.nativeLibraryDir = "/directec-libraries"
        val backend = FakeCore.ready()
        val stores = Stores(application, Core(application, backend))
        AppModel(application, backend, SteamStore { throw IOException("offline") }, feedSource = "http://127.0.0.1:1/feed.json", stores = stores) {
            throw IOException("not a picture")
        }
    }

    private fun show(count: Int = 4) {
        model.preferences.changeSeenTips(Tip.entries.map { it.name }.toSet())
        model.preferences.change { it.copy(wallpaper = Wallpaper.Plain, looksForCovers = false) }
        runBlocking {
            for (number in 1..count) model.library.save(
                Game(
                    id = "game-$number", name = "Jeu $number", folder = "/storage/emulated/0/Jeux/$number", executable = "game.exe",
                    fingerprint = "$number", inspection = JsonObject(emptyMap()), is32Bit = false, api = "d3d11", lastPlayed = 100L - number,
                ),
            )
        }
        compose.setContent {
            input = LocalInputModeManager.current
            view = LocalView.current
            DirectEcTheme(Theme.Night) {
                Surface(Modifier.fillMaxSize(), color = MaterialTheme.colorScheme.background) { App(model) }
            }
        }
        waitUntil { compose.onAllNodes(hasText("Jeu 1", substring = true)).fetchSemanticsNodes().isNotEmpty() }
    }

    private fun useKeys() {
        InstrumentationRegistry.getInstrumentation().setInTouchMode(false)
        compose.runOnUiThread { input.requestInputMode(InputMode.Keyboard) }
        waitUntil { focused() != null }
    }

    private fun open(screen: Screen) {
        compose.runOnUiThread { model.open(screen) }
        waitUntil { focused() != null }
    }

    private fun waitUntil(condition: () -> Boolean) = try {
        compose.waitUntil(5_000) {
            compose.waitForIdle()
            condition()
        }
    } catch (late: ComposeTimeoutException) {
        throw AssertionError("on ${model.screens.value.last()}, the keys are on ${focused()?.let(::nameOf)}", late)
    }

    private fun focused(): SemanticsNode? = compose.onAllNodes(isFocused()).fetchSemanticsNodes().lastOrNull()

    private fun isOn(text: String) = focused()?.let(::nameOf)?.contains(text) == true

    private fun press(key: Key) {
        val all = compose.onAllNodes(isFocused())
        val count = all.fetchSemanticsNodes().size
        val target = if (count > 0) all[count - 1] else compose.onAllNodes(isRoot())[0]
        target.performKeyInput { pressKey(key) }
        compose.waitForIdle()
    }

    private fun pad(code: Int) = compose.runOnUiThread {
        for (action in listOf(KeyEvent.ACTION_DOWN, KeyEvent.ACTION_UP)) {
            view.dispatchKeyEvent(KeyEvent(0, 0, action, code, 0, 0, 1, 0, 0, InputDevice.SOURCE_GAMEPAD))
        }
    }

    private fun steer(code: Int): Boolean = compose.runOnUiThread { steering.press(KeyEvent(KeyEvent.ACTION_DOWN, code)) }
        .also { compose.waitForIdle() }

    private fun picture(name: String) {
        compose.waitForIdle()
        compose.onAllNodes(isRoot())[0].captureRoboImage(File(System.getProperty("directec.pictures"), "$name.png").path)
    }

    @Test
    fun `the card of Discord is used with a controller`() {
        show()
        useKeys()
        open(Screen.About)
        waitUntil {
            if (!isOn("Entraide, nouveautés et idées pour DirectEC")) press(Key.DirectionDown)
            isOn("Entraide, nouveautés et idées pour DirectEC")
        }
        press(Key.DirectionCenter)
        waitUntil { isOn("Rejoindre") }
        press(Key.DirectionRight)
        waitUntil { isOn("Fermer") }
        press(Key.DirectionCenter)
        waitUntil { !model.isDiscordOpen.value && isOn("Entraide") }
    }

    private fun nameOf(node: SemanticsNode): String = node.config.run {
        val texts = getOrNull(SemanticsProperties.Text)?.joinToString(" ") { it.text }
        val described = getOrNull(SemanticsProperties.ContentDescription)?.joinToString(" ")
        val typed = getOrNull(SemanticsProperties.EditableText)?.let { "[field]" }
        listOfNotNull(texts, described, typed).joinToString(" ")
    }

    private fun boxOf(node: SemanticsNode) = Rect(node.positionInRoot, node.size.toSize())

    private fun unreachable(): Set<String> {
        val present = mutableSetOf<String>()
        val reached = mutableSetOf<String>()
        val seen = mutableSetOf<Int>()
        val canFocus = SemanticsMatcher("can have the focus") {
            SemanticsActions.RequestFocus in it.config && SemanticsProperties.Disabled !in it.config
        }

        fun go(id: Int): Boolean {
            if (focused()?.id == id) return true
            val one = SemanticsMatcher("is $id") { it.id == id }
            if (compose.onAllNodes(one).fetchSemanticsNodes().isEmpty()) return false
            compose.onNode(one).performSemanticsAction(SemanticsActions.RequestFocus)
            compose.waitForIdle()
            return focused()?.id == id
        }

        fun isWorth(key: Key, from: Rect) = compose.onAllNodes(canFocus).fetchSemanticsNodes().any {
            present += nameOf(it)
            val box = boxOf(it)
            val isBeside = box.top < from.bottom && box.bottom > from.top
            it.id !in seen && when (key) {
                Key.DirectionRight -> isBeside && box.left >= from.right
                Key.DirectionLeft -> isBeside && box.right <= from.left
                else -> box.bottom <= from.top
            }
        }

        fun isNew(node: SemanticsNode): Boolean {
            if (!seen.add(node.id)) return false
            reached += nameOf(node)
            assertTrue("${nameOf(node)} is out of sight", node.boundsInRoot.run { width > 0 && height > 0 })
            return true
        }

        fun visit(node: SemanticsNode) {
            if (!isNew(node)) return
            val line = mutableListOf(node)
            var next = 0
            while (next < line.size) {
                val one = line[next++]
                for (key in listOf(Key.DirectionRight, Key.DirectionLeft)) {
                    if (!isWorth(key, boxOf(one)) || !go(one.id)) continue
                    press(key)
                    focused()?.takeIf(::isNew)?.let(line::add)
                }
            }
            for (one in line) {
                if (isWorth(Key.DirectionUp, boxOf(one)) && go(one.id)) {
                    press(Key.DirectionUp)
                    focused()?.let(::visit)
                }
            }
            for (one in line) {
                if (!go(one.id)) continue
                press(Key.DirectionDown)
                focused()?.let(::visit)
            }
        }
        visit(focused()!!)
        return present - reached
    }

    private fun everythingIsReached() {
        show()
        useKeys()
        val game = "game-1"
        val screens = Tab.entries.map { Screen.Main(it) } + listOf(
            Screen.GamePage(game), Screen.Engine(game), Screen.Translation(game), Screen.Modules(game), Screen.Saves(game), Screen.Shaders(game),
            Screen.Achievements(game), Screen.AddGame, Screen.Log, Screen.About, Screen.ComponentLicences, Screen.Licences, Screen.Device,
            Screen.Storage, Screen.Feedback, Screen.Personalize, Screen.Updates, Screen.SteamSignIn, Screen.Legal(LegalText.Terms),
        )
        val missed = screens.associate { screen ->
            open(screen)
            "$screen" to unreachable()
        }
        assertEquals(emptyMap<String, Set<String>>(), missed.filterValues { it.isNotEmpty() })
    }

    @Test
    fun `the arrows reach everything, lying down`() = everythingIsReached()

    @Test
    @Config(sdk = [36], qualifiers = "w405dp-h896dp-port-xxhdpi")
    fun `the arrows reach everything, upright`() = everythingIsReached()

    @Test
    fun `the keys find their place again`() {
        show()
        useKeys()
        waitUntil { isOn("Jeu 1") }
        press(Key.DirectionRight)
        waitUntil { isOn("Jeu 2") }
        press(Key.DirectionCenter)
        waitUntil { isOn("Jouer") }
        press(Key.DirectionDown)
        press(Key.DirectionDown)
        waitUntil { isOn("Moteur PC") }
        press(Key.Enter)
        waitUntil { isOn("Retour") }
        compose.runOnUiThread { model.back() }
        waitUntil { isOn("Moteur PC") }
        compose.runOnUiThread { model.back() }
        waitUntil { isOn("Jeu 2") }
        press(Key.DirectionCenter)
        waitUntil { isOn("Jouer") }
    }

    @Test
    fun `a controller used after a touch goes where the page begins`() {
        show()
        assertEquals(null, focused())
        useKeys()
        waitUntil { isOn("Jeu 1") }
        compose.runOnUiThread { model.open(Screen.GamePage("game-1")) }
        waitUntil { isOn("Jouer") }
    }

    @Test
    fun `the tabs are seen, kept, and turned with the shoulders`() {
        show()
        useKeys()
        waitUntil { isOn("Jeu 1") }
        press(Key.DirectionLeft)
        waitUntil { isOn("Jeux") }
        picture("tabs-focus-night")
        press(Key.DirectionDown)
        press(Key.DirectionCenter)
        waitUntil { model.screens.value.last() == Screen.Main(Tab.Stores) }
        assertTrue(isOn("Plateformes"))
        press(Key.DirectionRight)
        waitUntil { !isOn("Plateformes") }
        press(Key.DirectionLeft)
        waitUntil { isOn("Plateformes") }
        assertTrue(steer(KeyEvent.KEYCODE_BUTTON_R1))
        assertEquals(Screen.Main(Tab.Components), model.screens.value.last())
        waitUntil { isOn("Composants") }
        repeat(3) { steer(KeyEvent.KEYCODE_BUTTON_L1) }
        assertEquals(Screen.Main(Tab.Options), model.screens.value.last())
        open(Screen.About)
        steer(KeyEvent.KEYCODE_BUTTON_R1)
        assertEquals(Screen.About, model.screens.value.last())
    }

    @Test
    @Config(sdk = [36], qualifiers = "w405dp-h896dp-port-xxhdpi")
    fun `going sideways stays on the page`() {
        show()
        useKeys()
        open(Screen.Main(Tab.Options))
        waitUntil { isOn("Paramètres") }
        press(Key.DirectionUp)
        waitUntil { !isOn("Paramètres") }
        val line = nameOf(focused()!!)
        for (key in listOf(Key.DirectionLeft, Key.DirectionRight)) {
            press(key)
            assertFalse("$line, $key", Tab.entries.any { isOn(it.label) && !isOn(line) })
        }
        picture("tabs-focus-upright-night")
    }

    @Test
    fun `escape and back leave a page, then a tab`() {
        show()
        useKeys()
        open(Screen.Main(Tab.Options))
        open(Screen.About)
        assertTrue(steer(KeyEvent.KEYCODE_ESCAPE))
        assertTrue(steer(KeyEvent.KEYCODE_BUTTON_MODE))
        assertEquals(1, calls)
        assertEquals(1, backs)
        model.back()
        assertEquals(Screen.Main(Tab.Options), model.screens.value.last())
        model.back()
        assertEquals(listOf<Screen>(Screen.Main(Tab.Games)), model.screens.value)
        assertFalse(steer(KeyEvent.KEYCODE_A))
    }

    @Test
    fun `the arrows leave a field`() {
        show()
        useKeys()
        open(Screen.Feedback)
        val fields = compose.onAllNodes(hasSetTextAction())
        press(Key.DirectionDown)
        fields[0].assertIsFocused()
        press(Key.DirectionDown)
        fields[1].assertIsFocused()
        fields[1].performTextInput("a\nb")
        repeat(2) {
            press(Key.DirectionUp)
            fields[1].assertIsFocused()
        }
        press(Key.DirectionUp)
        fields[0].assertIsFocused()
        press(Key.DirectionDown)
        fields[1].performTextInput("\nc")
        pad(KeyEvent.KEYCODE_DPAD_UP)
        fields[0].assertIsFocused()
        press(Key.Tab)
        fields[1].assertIsFocused()
        press(Key.Tab)
        waitUntil { isOn("Joindre les infos") }
    }

    @Test
    fun `the keyboard of the screen waits to be asked for`() {
        show()
        val manager = shadowOf(ApplicationProvider.getApplicationContext<Application>().getSystemService(InputMethodManager::class.java))
        useKeys()
        open(Screen.Feedback)
        press(Key.DirectionDown)
        compose.onAllNodes(hasSetTextAction())[0].assertIsFocused()
        assertFalse(manager.isSoftInputVisible)
        assertFalse(compose.runOnUiThread { view.onCheckIsTextEditor() })
        press(Key.DirectionCenter)
        waitUntil { manager.isSoftInputVisible }
        assertTrue(compose.runOnUiThread { view.onCheckIsTextEditor() })
    }

    @Test
    fun `a page without a button is read with the arrows and the stick`() {
        show()
        useKeys()
        open(Screen.Legal(LegalText.Terms))
        waitUntil { isOn("Retour") }
        fun place() = compose.onNode(hasScrollToNodeAction()).fetchSemanticsNode().config[SemanticsProperties.VerticalScrollAxisRange].value()
        assertEquals(0f, place())
        press(Key.DirectionDown)
        assertTrue(isOn("Retour"))
        steer(KeyEvent.KEYCODE_DPAD_DOWN)
        waitUntil { place() > 0f }
        val lower = place()
        fun lean(value: Float) {
            val stick = MotionEvent.PointerCoords().apply {
                setAxisValue(MotionEvent.AXIS_RY, value)
                setAxisValue(MotionEvent.AXIS_RZ, value)
            }
            val pointer = MotionEvent.PointerProperties()
            val event = MotionEvent.obtain(
                0, 0, MotionEvent.ACTION_MOVE, 1, arrayOf(pointer), arrayOf(stick), 0, 0, 1f, 1f, 1, 0, InputDevice.SOURCE_JOYSTICK, 0,
            )
            steering.lean(event)
        }
        compose.runOnUiThread {
            lean(1f)
            steering.doFrame(System.nanoTime() + 50_000_000)
            lean(0.1f)
        }
        waitUntil { place() > lower }
        val left = place()
        steer(KeyEvent.KEYCODE_DPAD_UP)
        waitUntil { place() < left }
    }

    @Test
    fun `a window begins with what changes nothing`() {
        show()
        useKeys()
        open(Screen.GamePage("game-1"))
        waitUntil { isOn("Jouer") }
        val list = compose.onAllNodes(hasText("Retirer"))[0]
        list.performSemanticsAction(SemanticsActions.RequestFocus)
        press(Key.Enter)
        waitUntil { isOn("Annuler") }
        press(Key.Enter)
        waitUntil { isOn("Retirer") }
        assertEquals(4, model.library.games.value.size)
    }

    @Test
    fun `a mouse pulls the choices and chooses`() {
        show()
        open(Screen.Main(Tab.Doctor).also { compose.runOnUiThread { input.requestInputMode(InputMode.Keyboard) } })
        compose.waitUntilAtLeastOneExists(hasText("Vidéos illisibles"), 5_000)
        fun end() = compose.onNode(hasText("Vidéos illisibles")).fetchSemanticsNode().positionInRoot.x
        fun isChosen(text: String) = compose.onNode(hasText(text)).fetchSemanticsNode().config[SemanticsProperties.Selected]
        val before = end()
        compose.onNode(hasText("Écran noir")).performMouseInput {
            moveTo(center)
            press()
            repeat(6) { moveBy(Offset(-60f, 0f)) }
            release()
        }
        compose.waitForIdle()
        assertTrue("$before, ${end()}", end() < before - 100)
        assertFalse(isChosen("Écran noir"))
        compose.onNode(hasText("Écran noir")).performMouseInput { moveTo(center) }
        picture("mouse-hover-night")
        compose.onNode(hasText("Écran noir")).performClick()
        waitUntil { isChosen("Écran noir") }
    }

    @Test
    fun `what comes next is seen too`() {
        val margin = Margin(56f)
        fun move(offset: Float, size: Float) = margin.calculateScrollDistance(offset, size, 400f)
        assertEquals(0f, move(100f, 80f))
        assertEquals(-56f, move(0f, 80f))
        assertEquals(56f, move(320f, 80f))
        assertEquals(-256f, move(-200f, 80f))
        assertEquals(-20f, move(0f, 360f))
        assertEquals(0f, move(-10f, 500f))
        assertEquals(300f, move(300f, 500f))
    }
}
