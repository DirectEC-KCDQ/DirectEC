// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.
package io.github.spetnaz971.directec.data

import io.github.spetnaz971.directec.core.json
import java.io.File
import java.io.IOException
import java.net.HttpURLConnection
import java.net.URI
import java.time.Duration
import java.time.Instant
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.sync.Mutex
import kotlinx.coroutines.sync.withLock
import kotlinx.coroutines.withContext
import kotlinx.serialization.Serializable
import kotlinx.serialization.SerializationException

/** Described in docs/API.md. */
private const val FEED = "https://raw.githubusercontent.com/DirectEC-KCDQ/DirectEC-API/main/v1/feed.json"
private const val TIMEOUT_MS = 15_000
private const val LARGEST_ANSWER = 4 shl 20

/** Limit of the API for a client. */
const val REQUESTS_PER_HOUR = 50
private val window: Duration = Duration.ofHours(1)

/** Opening the page again before that asks nothing. */
private val freshness: Duration = Duration.ofMinutes(30)

/** A package to install. */
@Serializable
data class NewsFile(val name: String, val url: String, val sha256: String, val bytes: Long) {
    val component: CatalogEntry
        get() = CatalogEntry(
            id = name.replace(Regex("(?i)\\.(zip|wcp|so|tzst|txz|tgz|tar\\.zst|tar\\.xz|tar\\.gz)$"), ""),
            kind = "", name = name, url = url, sha256 = sha256, bytes = bytes, license = "", homepage = "",
            required = false,
        )
}

/** The words of an article in another language. */
@Serializable
data class Words(val title: String, val text: String)

@Serializable
data class Article(
    val id: String,
    val date: String,
    val title: String,
    /** In Markdown. */
    val text: String = "",
    val page: String? = null,
    /** Present when the article presents the application itself. */
    val version: String? = null,
    val files: List<NewsFile> = emptyList(),
    /** By code of language. */
    val translations: Map<String, Words> = emptyMap(),
) {
    /** What it says in a [language], in French by default. */
    fun words(language: String): Words = translations[language] ?: Words(title, text)
}

/** The application itself, in the channel of updates. */
@Serializable
data class Update(val version: String, val url: String, val sha256: String, val bytes: Long)

@Serializable
data class Feed(val schema: Int, val news: List<Article>, val catalog: Catalog? = null, val update: Update? = null)

@Serializable
private data class Kept(
    val feed: Feed? = null,
    val etag: String? = null,
    /** In milliseconds, like the others. */
    val checkedAt: Long = 0,
    val requests: List<Long> = emptyList(),
)

enum class NewsProblem { Offline, TooManyRequests, Unavailable }

data class NewsState(
    val articles: List<Article> = emptyList(),
    /** Null before the first answer. */
    val checkedAt: Instant? = null,
    val isLoading: Boolean = false,
    val problem: NewsProblem? = null,
)

/**
 * What DirectEC publishes. It is only asked for when the player looks at it,
 * without an account, and stays readable offline.
 */
class News(private val file: File, private val url: String = FEED, private val now: () -> Instant = Instant::now) {
    private val mutex = Mutex()
    private var kept = read()
    private val mutableState = MutableStateFlow(stateOf(kept))
    val state: StateFlow<NewsState> = mutableState.asStateFlow()

    /** The last published catalogue, null if there is none. */
    val catalog: Catalog? get() = kept.feed?.catalog?.takeIf { it.schema == Catalog.SCHEMA }

    /** The last published application, null if there is none. */
    val update: Update? get() = kept.feed?.update

    /** [isAsked] when the player pressed the button, rather than opened the page. */
    suspend fun refresh(isAsked: Boolean) = mutex.withLock {
        val time = now().toEpochMilli()
        val recent = kept.requests.filter { it > time - window.toMillis() && it <= time }
        val isFresh = kept.checkedAt in (time - freshness.toMillis())..time
        if (isFresh && !isAsked) return@withLock
        if (recent.size >= REQUESTS_PER_HOUR) {
            mutableState.value = stateOf(kept, NewsProblem.TooManyRequests)
            return@withLock
        }
        mutableState.value = stateOf(kept).copy(isLoading = true)
        // Counted before the answer: it may never come.
        kept = kept.copy(requests = recent + time)
        val problem = withContext(Dispatchers.IO) {
            try {
                ask(time)
            } catch (_: IOException) {
                NewsProblem.Offline
            } catch (_: SerializationException) {
                NewsProblem.Unavailable
            }.also { save() }
        }
        mutableState.value = stateOf(kept, problem)
    }

    private fun ask(time: Long): NewsProblem? {
        val connection = URI(url).toURL().openConnection() as HttpURLConnection
        try {
            connection.connectTimeout = TIMEOUT_MS
            connection.readTimeout = TIMEOUT_MS
            connection.setRequestProperty("User-Agent", "DirectEC")
            kept.etag?.let { connection.setRequestProperty("If-None-Match", it) }
            when (connection.responseCode) {
                HttpURLConnection.HTTP_OK -> {
                    if (connection.contentLengthLong > LARGEST_ANSWER) return NewsProblem.Unavailable
                    val answer = connection.inputStream.use { it.readBytes() }.decodeToString()
                    kept = kept.copy(
                        feed = json.decodeFromString<Feed>(answer),
                        etag = connection.getHeaderField("ETag"),
                        checkedAt = time,
                    )
                }
                HttpURLConnection.HTTP_NOT_MODIFIED -> kept = kept.copy(checkedAt = time)
                HttpURLConnection.HTTP_FORBIDDEN, HTTP_TOO_MANY_REQUESTS -> return NewsProblem.TooManyRequests
                else -> return NewsProblem.Unavailable
            }
            return null
        } finally {
            connection.disconnect()
        }
    }

    private fun stateOf(kept: Kept, problem: NewsProblem? = null) = NewsState(
        kept.feed?.news.orEmpty(), kept.checkedAt.takeIf { it > 0 }?.let(Instant::ofEpochMilli), problem = problem,
    )

    /** Only a copy: losing it does no harm. */
    private fun save() {
        try {
            file.writeText(json.encodeToString(kept))
        } catch (_: IOException) {
            file.delete()
        }
    }

    private fun read(): Kept = try {
        if (file.exists()) json.decodeFromString(file.readText()) else Kept()
    } catch (_: IOException) {
        Kept()
    } catch (_: SerializationException) {
        Kept()
    }
}

private const val HTTP_TOO_MANY_REQUESTS = 429

/** "v0.10.0" is newer than "0.9.2". Anything that is not a version is not. */
fun isNewer(tag: String, version: String): Boolean {
    val (a, b) = listOf(tag, version).map { text ->
        text.removePrefix("v").substringBefore('-').split('.').map { it.toIntOrNull() ?: return false }
    }
    for (i in 0 until maxOf(a.size, b.size)) {
        val difference = a.getOrElse(i) { 0 } - b.getOrElse(i) { 0 }
        if (difference != 0) return difference > 0
    }
    return false
}

/** Markdown without its signs, line by line. */
fun plainText(markdown: String): String = markdown.lineSequence()
    .filter { !it.trimStart().startsWith("```") }
    .map { line ->
        line.trimEnd()
            .replace(Regex("^#{1,6}\\s+"), "")
            .replace(Regex("^(\\s*)[-*+]\\s+"), "$1•  ")
            .replace(Regex("!\\[[^]]*]\\([^)]*\\)"), "")
            .replace(Regex("\\[([^]]*)]\\([^)]*\\)"), "$1")
            .replace(Regex("\\*\\*|__|`"), "")
    }
    .joinToString("\n")
    .replace(Regex("\n{3,}"), "\n\n")
    .trim()
