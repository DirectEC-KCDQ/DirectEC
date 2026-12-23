// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.
package io.github.spetnaz971.directec.data

import io.github.spetnaz971.directec.core.Core
import io.github.spetnaz971.directec.core.SessionRequest
import io.github.spetnaz971.directec.core.ShaderProfile
import io.github.spetnaz971.directec.core.json
import java.io.ByteArrayOutputStream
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
import kotlinx.serialization.SerializationException

private const val TIMEOUT_MS = 15_000

/** As in `manifest.rs`. */
private const val LARGEST_MANIFEST = 4 shl 20

/** As in `keyring.rs`: who may sign the manifests. */
private const val KEYS = "keys.json"
private val period: Duration = Duration.ofDays(1)

/** What the shared library answered. */
data class Fetched(
    /** Whether it has anything for this game. */
    val isKnown: Boolean,
    /** Shaders this phone did not have. */
    val added: Int,
    /** Whether they come from the same chips and driver as those of this phone. */
    val isExact: Boolean = true,
    /** The phones it has something for, when nothing suits this one. */
    val others: List<ShaderProfile> = emptyList(),
)

/** Bytes received so far, of all that is missing. */
data class Received(val bytes: Long, val total: Long)

/**
 * The shaders other players met, described in docs/DSD.md. Only the address of the phone and
 * the name of the game reach the server. Nothing is used before the core checked its signature.
 */
class ShaderLibrary(
    private val core: Core,
    /** When each manifest was asked for. */
    private val file: File,
    /** Where the packs wait for the core. */
    private val folder: File,
    private val source: String = SOURCE,
    private val now: () -> Instant = Instant::now,
) {
    private val mutex = Mutex()
    private val mutableProgress = MutableStateFlow<Received?>(null)

    /** Null when nothing is being received. */
    val progress: StateFlow<Received?> = mutableProgress.asStateFlow()

    /** Asks for the manifests of a game once a day, or when the player asked. */
    suspend fun fetch(session: SessionRequest, isAsked: Boolean): Fetched = mutex.withLock {
        val before = core.shaders(session)
        val checked = read().toMutableMap()
        val time = now().toEpochMilli()
        var isKnown = false
        var isExact = true
        val others = mutableSetOf<ShaderProfile>()
        var after = before
        val isFresh = { path: String -> (checked[path] ?: 0) in (time - period.toMillis())..time }
        try {
            for (stack in before.stacks) {
                if (isFresh(stack.manifest) && !isAsked) continue
                val manifest = withContext(Dispatchers.IO) { text(stack.manifest) }
                if (manifest != null && !isFresh(KEYS)) {
                    // A key may have been withdrawn since. Without a list, the core has one.
                    withContext(Dispatchers.IO) { text(KEYS) }?.let { core.trustShaderKeys(it) }
                    checked[KEYS] = time
                }
                checked[stack.manifest] = time
                if (manifest == null) continue
                val offer = core.shaderOffer(session, stack.name, manifest)
                others += offer.others
                if (offer.pipelines == 0) continue
                isKnown = true
                isExact = isExact && offer.fit != "close"
                val total = offer.missing.sumOf { it.bytes }
                var received = 0L
                for (pack in offer.missing) {
                    download(source + pack.path, File(folder, "${pack.sha256}.foz")) {
                        mutableProgress.value = Received(received + it, total)
                    }
                    received += pack.bytes
                }
                after = core.receiveShaders(session, stack.name, manifest, folder.path)
            }
        } finally {
            mutableProgress.value = null
            withContext(Dispatchers.IO) {
                // A damaged pack must be downloaded again.
                folder.deleteRecursively()
                write(checked)
            }
        }
        Fetched(isKnown, maxOf(0, after.total.shared - before.total.shared), isExact, others.toList())
    }

    /** What was deleted may be asked for again. */
    suspend fun forget(session: SessionRequest) = mutex.withLock {
        val manifests = core.shaders(session).stacks.map { it.manifest }.toSet()
        withContext(Dispatchers.IO) { write(read() - manifests) }
    }

    /** Null when it does not exist: nobody shared this game yet. */
    private fun text(path: String): String? {
        val connection = URI(source + path).toURL().openConnection() as HttpURLConnection
        try {
            connection.connectTimeout = TIMEOUT_MS
            connection.readTimeout = TIMEOUT_MS
            connection.setRequestProperty("User-Agent", "DirectEC")
            return when (val code = connection.responseCode) {
                HttpURLConnection.HTTP_OK -> connection.inputStream.use { input ->
                    val content = ByteArrayOutputStream()
                    val buffer = ByteArray(DEFAULT_BUFFER_SIZE)
                    while (true) {
                        val count = input.read(buffer)
                        if (count < 0) break
                        content.write(buffer, 0, count)
                        if (content.size() > LARGEST_MANIFEST) throw IOException("the manifest is too large")
                    }
                    content.toByteArray().decodeToString()
                }
                HttpURLConnection.HTTP_NOT_FOUND -> null
                else -> throw IOException("the server answered $code")
            }
        } finally {
            connection.disconnect()
        }
    }

    /** Losing it only means one more question. */
    private fun read(): Map<String, Long> = try {
        if (file.exists()) json.decodeFromString(file.readText()) else emptyMap()
    } catch (_: IOException) {
        emptyMap()
    } catch (_: SerializationException) {
        emptyMap()
    }

    private fun write(checked: Map<String, Long>) {
        try {
            file.writeText(json.encodeToString(checked))
        } catch (_: IOException) {
            file.delete()
        }
    }

    companion object {
        const val SOURCE = "https://raw.githubusercontent.com/DirectEC-KCDQ/DirectEC/dsd/"
    }
}
