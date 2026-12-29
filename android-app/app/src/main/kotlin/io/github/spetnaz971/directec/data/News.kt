// SPDX-License-Identifier: GPL-3.0-only
// Copyright (c) 2026 Spetnaz971.
package io.github.spetnaz971.directec.data

import io.github.spetnaz971.directec.BuildConfig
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

const val FEED = "https://raw.githubusercontent.com/DirectEC-KCDQ/DirectEC-API/main/v1/feed.json"
private const val TIMEOUT_MS = 15_000
private const val LARGEST_ANSWER = 4 shl 20

const val REQUESTS_PER_HOUR = 50
private val window: Duration = Duration.ofHours(1)

private val freshness: Duration = Duration.ofMinutes(30)

@Serializable
data class NewsFile(val name: String, val url: String, val sha256: String, val bytes: Long) {
    val component: CatalogEntry
        get() = CatalogEntry(
            id = name.replace(Regex("(?i)\\.(zip|wcp|so|tzst|txz|tgz|tar\\.zst|tar\\.xz|tar\\.gz)$"), ""),
            kind = "", name = name, url = url, sha256 = sha256, bytes = bytes, license = "", homepage = "",
            required = false,
        )
}

@Serializable
data class Words(val title: String, val text: String)

@Serializable
data class Article(
    val id: String,
    val date: String,
    val title: String,
    val text: String = "",
    val page: String? = null,
    val version: String? = null,
    val files: List<NewsFile> = emptyList(),
    val translations: Map<String, Words> = emptyMap(),
) {
    fun words(language: String): Words = translations[language] ?: Words(title, text)
}

@Serializable
data class Update(val version: String, val url: String, val sha256: String, val bytes: Long)

@Serializable
data class Feed(
    val schema: Int,
    val news: List<Article>,
    val catalog: Catalog? = null,
    val update: Update? = null,
    val updates: Map<String, Update> = emptyMap(),
) {
    fun updateFor(packageName: String): Update? =
        if (updates.isEmpty() && packageName == "com.direct.EC") update else updates[packageName]
}

@Serializable
private data class Kept(
    val feed: Feed? = null,
    val etag: String? = null,
    val checkedAt: Long = 0,
    val requests: List<Long> = emptyList(),
)

enum class NewsProblem { Offline, TooManyRequests, Unavailable }

data class NewsState(
    val articles: List<Article> = emptyList(),
    val checkedAt: Instant? = null,
    val isLoading: Boolean = false,
    val problem: NewsProblem? = null,
)

class News(private val file: File, private val url: String = FEED, private val now: () -> Instant = Instant::now) {
    private val mutex = Mutex()
    private var kept = read()
    private val mutableState = MutableStateFlow(stateOf(kept))
    val state: StateFlow<NewsState> = mutableState.asStateFlow()

    val catalog: Catalog? get() = kept.feed?.catalog?.takeIf { it.schema == Catalog.SCHEMA }

    val update: Update? get() = kept.feed?.updateFor(BuildConfig.APPLICATION_ID)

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
