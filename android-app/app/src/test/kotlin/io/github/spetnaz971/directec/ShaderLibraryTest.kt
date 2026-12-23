// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.
package io.github.spetnaz971.directec

import android.app.Application
import androidx.test.core.app.ApplicationProvider
import com.sun.net.httpserver.HttpServer
import io.github.spetnaz971.directec.core.Core
import io.github.spetnaz971.directec.core.SessionRequest
import io.github.spetnaz971.directec.core.ShaderProfile
import io.github.spetnaz971.directec.data.Fetched
import io.github.spetnaz971.directec.data.ShaderLibrary
import java.io.File
import java.io.IOException
import java.net.InetSocketAddress
import java.time.Instant
import kotlinx.coroutines.runBlocking
import kotlinx.serialization.json.JsonObject
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertThrows
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test
import org.junit.rules.TemporaryFolder
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config

@RunWith(RobolectricTestRunner::class)
@Config(sdk = [36])
class ShaderLibraryTest {
    @get:Rule
    val folder = TemporaryFolder()

    private val backend = FakeCore()
    private val files = mutableMapOf<String, String>()
    private val requests = mutableListOf<String>()
    private var failure: Int? = null
    private var time = Instant.parse("2030-01-03T12:00:00Z")
    private val server = HttpServer.create(InetSocketAddress("127.0.0.1", 0), 0).apply {
        createContext("/") { exchange ->
            val path = exchange.requestURI.path.removePrefix("/")
            requests += path
            val content = files[path]?.toByteArray()
            if (content == null || failure != null) {
                exchange.sendResponseHeaders(failure ?: 404, -1)
            } else {
                exchange.sendResponseHeaders(200, content.size.toLong())
                exchange.responseBody.write(content)
            }
            exchange.close()
        }
        start()
    }
    private val session = SessionRequest(JsonObject(emptyMap()), JsonObject(emptyMap()), "dmc4", "0123", "Adreno (TM) 840")
    private val work get() = File(folder.root, "work")

    private fun library(): ShaderLibrary {
        val application = ApplicationProvider.getApplicationContext<Application>()
        // Unknown to Robolectric.
        application.applicationInfo.nativeLibraryDir = "/directec-libraries"
        val source = "http://127.0.0.1:${server.address.port}/"
        return ShaderLibrary(Core(application, backend), File(folder.root, "shaders.json"), work, source) { time }
    }

    private fun publish() {
        files[MANIFEST] = "signed"
        files["packs/aa.foz"] = "one!"
        files["packs/bb.foz"] = "two!"
        backend.packs += mapOf("aa" to 30, "bb" to 12)
    }

    @After
    fun stop() = server.stop(0)

    @Test
    fun `the packs of a game are received once`() = runBlocking {
        publish()
        assertEquals(Fetched(isKnown = true, added = 42), library().fetch(session, isAsked = false))
        assertEquals(mapOf("aa" to "one!", "bb" to "two!"), backend.received.toMap())
        // The library has no list of keys here: the one of the application is used.
        assertEquals(listOf(MANIFEST, "keys.json", "packs/aa.foz", "packs/bb.foz"), requests)
        assertEquals(null, backend.keys)
        assertFalse(work.exists())
        assertEquals(Fetched(isKnown = true, added = 0), library().fetch(session, isAsked = true))
        assertEquals(5, requests.size)
    }

    @Test
    fun `the library is asked once a day`() = runBlocking {
        assertEquals(Fetched(isKnown = false, added = 0), library().fetch(session, isAsked = false))
        library().fetch(session, isAsked = false)
        assertEquals(1, requests.size)
        time = time.plusSeconds(86_401)
        library().fetch(session, isAsked = false)
        assertEquals(2, requests.size)
        library().forget(session)
        library().fetch(session, isAsked = false)
        assertEquals(3, requests.size)
    }

    @Test
    fun `the list of keys is given to the core before a manifest`() = runBlocking {
        publish()
        files["keys.json"] = "list"
        library().fetch(session, isAsked = true)
        assertEquals("list", backend.keys)
        assertTrue(backend.calls.indexOf("shaders/keys") < backend.calls.indexOf("shaders/offer"))
    }

    @Test
    fun `nothing is downloaded for another phone`() = runBlocking {
        publish()
        backend.others = "{\"family\":\"mali-g720\",\"driver\":\"arm-49.1.0\"}"
        val fetched = library().fetch(session, isAsked = true)
        assertEquals(Fetched(isKnown = false, added = 0, others = listOf(ShaderProfile("mali-g720", "arm-49.1.0"))), fetched)
        assertEquals(listOf(MANIFEST, "keys.json"), requests)
        backend.others = null
        backend.fit = "close"
        assertFalse(library().fetch(session, isAsked = true).isExact)
    }

    @Test
    fun `an interrupted download is asked again`() {
        publish()
        files -= "packs/bb.foz"
        assertThrows(IOException::class.java) { runBlocking { library().fetch(session, isAsked = true) } }
        assertEquals(emptyMap<String, String>(), backend.received.toMap())
        failure = 500
        assertThrows(IOException::class.java) { runBlocking { library().fetch(session, isAsked = true) } }
        failure = null
        publish()
        assertEquals(42, runBlocking { library().fetch(session, isAsked = true) }.added)
    }

    private companion object {
        const val MANIFEST = "exe-0123/0123/dxvk-3.2.1.json"
    }
}
