// SPDX-License-Identifier: GPL-3.0-only
// Copyright (c) 2026 Spetnaz971.
package io.github.spetnaz971.directec

import com.sun.net.httpserver.HttpServer
import io.github.spetnaz971.directec.core.json
import io.github.spetnaz971.directec.data.Feed
import io.github.spetnaz971.directec.data.News
import io.github.spetnaz971.directec.data.NewsProblem
import io.github.spetnaz971.directec.data.REQUESTS_PER_HOUR
import io.github.spetnaz971.directec.data.Update
import io.github.spetnaz971.directec.data.isNewer
import io.github.spetnaz971.directec.data.plainText
import java.io.File
import java.net.InetSocketAddress
import java.time.Instant
import kotlinx.coroutines.runBlocking
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertSame
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test
import org.junit.rules.TemporaryFolder

class NewsTest {
    @Test
    fun `updates are selected by exact application id`() {
        val packages = listOf("com.direct.EC", "com.miHoYo.Yuanshen", "com.antutu.ABenchMark")
        val updates = packages.associateWith { Update("3.1.6", "https://example.org/$it.apk", it, 1L) }
        val original = updates.getValue(packages.first())
        val legacy = Feed(1, emptyList(), update = original)
        assertSame(original, legacy.updateFor(packages.first()))
        packages.drop(1).forEach { assertNull(legacy.updateFor(it)) }
        val feed = legacy.copy(updates = updates)
        packages.forEach { assertSame(updates[it], feed.updateFor(it)) }
        assertNull(feed.updateFor("com.direct.ec"))
        assertNull(feed.copy(updates = updates - packages.first()).updateFor(packages.first()))
        assertTrue(isNewer(original.version, "3.1.5"))
        assertFalse(isNewer(original.version, "3.1.6"))
    }

    @get:Rule
    val folder = TemporaryFolder()

    private val requests = mutableListOf<String?>()
    private var status = 200
    private var answer = File("../../api/example.json").readBytes()
    private var time = Instant.parse("2030-01-03T12:00:00Z")
    private val server = HttpServer.create(InetSocketAddress("127.0.0.1", 0), 0).apply {
        createContext("/feed.json") { exchange ->
            val known = exchange.requestHeaders.getFirst("If-None-Match")
            requests += known
            exchange.responseHeaders.add("ETag", "\"one\"")
            if (known == "\"one\"" && status == 200) {
                exchange.sendResponseHeaders(304, -1)
            } else {
                exchange.sendResponseHeaders(status, answer.size.toLong())
                exchange.responseBody.write(answer)
            }
            exchange.close()
        }
        start()
    }

    private fun news() =
        News(File(folder.root, "news.json"), "http://127.0.0.1:${server.address.port}/feed.json") { time }

    private fun News.look(isAsked: Boolean = false) = runBlocking { refresh(isAsked) }.let { state.value }

    @After
    fun stop() = server.stop(0)

    @Test
    fun `the API is understood`() {
        val news = news()
        val state = news.look()
        assertNull(state.problem)
        assertEquals(time, state.checkedAt)
        assertEquals(listOf("v9.9.0", "v9.8.0"), state.articles.map { it.id })
        val update = state.articles.first()
        assertTrue(isNewer(update.version!!, "0.1.0"))
        assertEquals("Nouveautés\n\n•  Démarrage plus rapide\n•  Voir le détail", plainText(update.text))
        val files = update.files.map { it.component }
        assertEquals(listOf("turnip-28", "libvulkan_freedreno"), files.map { it.id })
        assertTrue(files.all { it.isPinned })
        assertEquals(1, news.catalog!!.revision)
    }

    @Test
    fun `GitHub is only asked when it is useful`() {
        val news = news()
        news.look()
        news.look()
        assertEquals(1, requests.size)
        news.look(isAsked = true)
        time = time.plusSeconds(3_600)
        assertEquals(2, news.look().articles.size)
        assertEquals(listOf(null, "\"one\"", "\"one\""), requests)
    }

    @Test
    fun `the limit of the API is respected, even after a restart`() {
        repeat(REQUESTS_PER_HOUR + 5) { news().look(isAsked = true) }
        assertEquals(REQUESTS_PER_HOUR, requests.size)
        assertEquals(NewsProblem.TooManyRequests, news().look(isAsked = true).problem)
        time = time.plusSeconds(3_601)
        assertNull(news().look(isAsked = true).problem)
    }

    @Test
    fun `the last news stay readable without the server`() {
        news().look()
        server.stop(0)
        time = time.plusSeconds(86_400)
        val state = news().look()
        assertEquals(NewsProblem.Offline, state.problem)
        assertEquals(2, state.articles.size)
        assertFalse(state.isLoading)
    }

    @Test
    fun `answers that make no sense change nothing`() {
        status = 404
        assertEquals(NewsProblem.Unavailable, news().look().problem)
        status = 429
        assertEquals(NewsProblem.TooManyRequests, news().look(isAsked = true).problem)
        status = 200
        answer = "<html>".toByteArray()
        assertEquals(NewsProblem.Unavailable, news().look(isAsked = true).problem)
        File(folder.root, "news.json").writeText("{")
        assertTrue(news().state.value.articles.isEmpty())
    }
}

class VersionTest {
    @Test
    fun `versions are compared by number`() {
        assertTrue(isNewer("v0.10.0", "0.9.2"))
        assertTrue(isNewer("1.0", "0.9.9"))
        assertTrue(isNewer("0.1.0.1", "0.1.0"))
        for (tag in listOf("0.1.0", "v0.1", "0.0.9", "nightly", "")) assertFalse(tag, isNewer(tag, "0.1.0"))
    }

    @Test
    fun `only a safe and more recent catalogue replaces the one of the application`() {
        val own = json.decodeFromString<Feed>(File("../../api/example.json").readText()).catalog!!
        val entry = own.components.first()
        val next = own.copy(
            revision = own.revision + 1,
            components = listOf(
                entry,
                entry.copy(id = "a", url = "http://example.com/a.zip"),
                entry.copy(id = "b", sha256 = "?"),
                entry.copy(id = "c", kind = "future"),
            ),
        )
        assertEquals(listOf(entry), own.updatedBy(next).components)
        for (other in listOf(null, own, next.copy(schema = 2), next.copy(revision = 0))) {
            assertSame(own, own.updatedBy(other))
        }
    }
}
