// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.
package io.github.spetnaz971.directec

import android.app.Application
import android.net.Uri
import android.view.InputDevice
import android.view.KeyEvent
import androidx.test.core.app.ApplicationProvider
import com.sun.net.httpserver.HttpServer
import io.github.spetnaz971.directec.data.Feedback
import io.github.spetnaz971.directec.data.News
import io.github.spetnaz971.directec.data.Options
import io.github.spetnaz971.directec.data.Timbre
import io.github.spetnaz971.directec.data.Update
import io.github.spetnaz971.directec.data.UpdateProblem
import io.github.spetnaz971.directec.data.UpdateState
import io.github.spetnaz971.directec.data.Updates
import io.github.spetnaz971.directec.data.sha256Of
import io.github.spetnaz971.directec.ui.Sound
import io.github.spetnaz971.directec.ui.Sounds
import java.io.File
import java.net.InetSocketAddress
import java.nio.ByteBuffer
import java.nio.ByteOrder
import kotlinx.coroutines.runBlocking
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test
import org.junit.rules.TemporaryFolder
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config

@RunWith(RobolectricTestRunner::class)
@Config(sdk = [36])
class ParametersTest {
    @get:Rule
    val folder = TemporaryFolder()

    private val context = ApplicationProvider.getApplicationContext<Application>()
    private val server = HttpServer.create(InetSocketAddress("127.0.0.1", 0), 0).apply { start() }
    private val address = "http://127.0.0.1:${server.address.port}"
    private val content = "a new DirectEC".toByteArray()
    private val installed = mutableListOf<File>()

    @After
    fun stop() = server.stop(0)

    private fun serve(path: String, bytes: ByteArray) {
        server.createContext(path) {
            it.sendResponseHeaders(200, bytes.size.toLong())
            it.responseBody.use { body -> body.write(bytes) }
        }
    }

    private fun updates(version: String, sha256: String? = null, isOurs: Boolean = true, accepts: Boolean = true): Updates {
        val expected = sha256 ?: sha256Of(folder.newFile().apply { writeBytes(content) })
        val update = """{"version":"$version","url":"$address/a.apk","sha256":"$expected","bytes":${content.size}}"""
        serve("/feed.json", """{"schema":1,"news":[],"update":$update}""".toByteArray())
        serve("/a.apk", content)
        val news = News(File(folder.root, "news.json"), "$address/feed.json")
        return Updates(context, news, "0.1.0", { isOurs }) {
            installed += it
            accepts
        }
    }

    private fun Updates.offered(): Update = runBlocking {
        search()
        (state.value as UpdateState.Available).update
    }

    @Test
    fun `an update is checked, then installed`() = runBlocking {
        val updates = updates("0.2.0")
        val update = updates.offered()
        assertTrue(updates.fetch(update))
        assertEquals(UpdateState.Installing, updates.state.value)
        updates.install(update)
        assertEquals("a new DirectEC", installed.single().readText())
        assertEquals(UpdateState.Current, updates.state.value)
    }

    @Test
    fun `an update gets ready alone, and waits for the player`() = runBlocking {
        val updates = updates("0.2.0")
        updates.keepCurrent(mayDownload = true)
        val update = (updates.state.value as UpdateState.Ready).update
        assertTrue(installed.isEmpty())
        updates.install(update)
        assertEquals("a new DirectEC", installed.single().readText())
    }

    @Test
    fun `nothing is downloaded without Wi-Fi, nor said without news`() = runBlocking {
        val updates = updates("0.2.0")
        updates.keepCurrent(mayDownload = false)
        assertTrue(updates.state.value is UpdateState.Available)
        assertFalse(File(context.cacheDir, "update").listFiles().orEmpty().any())
        server.stop(0)
        val offline = Updates(context, News(File(folder.root, "none.json"), "$address/feed.json"), "0.1.0", { true }) { true }
        offline.keepCurrent(mayDownload = true)
        assertEquals(UpdateState.Unknown, offline.state.value)
    }

    @Test
    fun `nothing is offered when there is nothing newer`() = runBlocking {
        val updates = updates("0.1.0")
        updates.search()
        assertEquals(UpdateState.Current, updates.state.value)
    }

    @Test
    fun `a file that is not the one announced is refused`() = runBlocking {
        val updates = updates("0.2.0", sha256 = "0".repeat(64))
        assertFalse(updates.fetch(updates.offered()))
        assertEquals(UpdateState.Failed(UpdateProblem.Incomplete), updates.state.value)
        assertTrue(File(context.cacheDir, "update").listFiles().orEmpty().isEmpty())
    }

    @Test
    fun `an application signed by somebody else is refused`() = runBlocking {
        val updates = updates("0.2.0", isOurs = false)
        assertFalse(updates.fetch(updates.offered()))
        assertEquals(UpdateState.Failed(UpdateProblem.NotOurs), updates.state.value)
    }

    @Test
    fun `the player may refuse, and the network may fail`() = runBlocking {
        val updates = updates("0.2.0", accepts = false)
        val update = updates.offered()
        updates.fetch(update)
        updates.install(update)
        assertEquals(UpdateState.Failed(UpdateProblem.Refused), updates.state.value)
        server.stop(0)
        updates.fetch(update.copy(sha256 = "1".repeat(64)))
        assertEquals(UpdateState.Failed(UpdateProblem.Unreachable), updates.state.value)
    }

    @Test
    fun `a comment fills the form of GitHub`() {
        val feedback = Feedback(" Spet & co ", "Écran noir\nà 100 % après l'intro", "Adreno 840", pictures = 2)
        val address = Uri.parse(feedback.address)
        assertEquals("github.com", address.host)
        assertEquals("Écran noir", address.getQueryParameter("title"))
        val body = address.getQueryParameter("body")!!
        assertEquals(feedback.text, body)
        for (part in listOf("à 100 % après l'intro", "### Coordonnées\n\nSpet & co", "Adreno 840", "2 à joindre")) assertTrue(part, part in body)
        val alone = Feedback(description = "Rien").text
        assertFalse("Coordonnées" in alone || "Appareil" in alone || "Captures" in alone)
    }

    @Test
    fun `a long comment is cut, never an emoji`() {
        for (text in listOf("é".repeat(9_000), "a" + "🎮".repeat(5_000))) {
            val address = Feedback(description = text).address
            assertTrue(address.length in 7_300..7_500)
            val body = Uri.parse(address).getQueryParameter("body")!!
            assertTrue("Copier le message" in body)
            assertFalse("\uFFFD" in body || "?" in body)
        }
    }

    @Test
    fun `buttons and moves are heard, letters are not`() {
        val sounds = Sounds(context) { Options() }
        fun key(code: Int, source: Int, action: Int = KeyEvent.ACTION_DOWN, repeat: Int = 0, flags: Int = 0) =
            sounds.soundOf(KeyEvent(0, 0, action, code, repeat, 0, 1, 0, flags, source))
        assertEquals(Sound.Press, key(KeyEvent.KEYCODE_BUTTON_A, InputDevice.SOURCE_GAMEPAD))
        assertEquals(Sound.Press, key(KeyEvent.KEYCODE_BUTTON_THUMBL, InputDevice.SOURCE_GAMEPAD))
        assertEquals(Sound.Back, key(KeyEvent.KEYCODE_BUTTON_B, InputDevice.SOURCE_GAMEPAD))
        assertEquals(Sound.Back, key(KeyEvent.KEYCODE_ESCAPE, InputDevice.SOURCE_KEYBOARD))
        assertEquals(Sound.Press, key(KeyEvent.KEYCODE_DPAD_CENTER, InputDevice.SOURCE_GAMEPAD))
        assertNull(key(KeyEvent.KEYCODE_DPAD_CENTER, InputDevice.SOURCE_GAMEPAD, flags = KeyEvent.FLAG_FALLBACK))
        assertNull(key(KeyEvent.KEYCODE_BUTTON_R1, InputDevice.SOURCE_GAMEPAD))
        assertEquals(Sound.Move, key(KeyEvent.KEYCODE_DPAD_DOWN, InputDevice.SOURCE_JOYSTICK))
        assertEquals(Sound.Move, key(KeyEvent.KEYCODE_DPAD_DOWN, InputDevice.SOURCE_KEYBOARD))
        assertNull(key(KeyEvent.KEYCODE_DPAD_DOWN, InputDevice.SOURCE_KEYBOARD, repeat = 1))
        assertNull(key(KeyEvent.KEYCODE_A, InputDevice.SOURCE_KEYBOARD))
        assertNull(key(KeyEvent.KEYCODE_BUTTON_A, InputDevice.SOURCE_GAMEPAD, KeyEvent.ACTION_UP))
        assertNull(key(KeyEvent.KEYCODE_BUTTON_A, InputDevice.SOURCE_GAMEPAD, repeat = 1))
    }

    @Test
    fun `the keys of the menus do not last`() {
        val keys = Sound.entries.filter { it.isKey }
        assertEquals(Sound.entries - setOf(Sound.Open, Sound.Alert, Sound.Done), keys)
        for ((sound, timbre) in keys.flatMap { sound -> Timbre.entries.map { sound to it } }) {
            assertEquals(if (sound == Sound.Move) 4 else 1, sound.resources(timbre).distinct().size)
            for (resource in sound.resources(timbre)) {
                val file = ByteBuffer.wrap(context.resources.openRawResource(resource).use { it.readBytes() }).order(ByteOrder.LITTLE_ENDIAN)
                val page = (file.limit() - 27 downTo 0).first { file.getInt(it) == 0x5367674F }
                assertTrue("$sound $timbre", file.getLong(page + 6) in 1..24_000)
            }
        }
    }
}
