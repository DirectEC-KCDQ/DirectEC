// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.
package io.github.spetnaz971.directec.data

import java.io.File
import java.io.IOException
import java.io.RandomAccessFile
import java.net.HttpURLConnection
import java.net.URI
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.currentCoroutineContext
import kotlinx.coroutines.ensureActive
import kotlinx.coroutines.withContext

private const val TIMEOUT_MS = 30_000
private const val BUFFER = 256 * 1024

/**
 * Downloads [url] to [target], going on where an interrupted download stopped.
 * [target] only exists once complete; its content is verified by the core.
 */
suspend fun download(url: String, target: File, onProgress: (Long) -> Unit) = withContext(Dispatchers.IO) {
    if (target.exists()) return@withContext
    val partial = File(target.path + ".part")
    partial.parentFile?.mkdirs()
    val connection = URI(url).toURL().openConnection() as HttpURLConnection
    try {
        connection.connectTimeout = TIMEOUT_MS
        connection.readTimeout = TIMEOUT_MS
        connection.setRequestProperty("User-Agent", "DirectEC")
        // Sizes must be those of the file, not of a compressed answer.
        connection.setRequestProperty("Accept-Encoding", "identity")
        val present = partial.length()
        if (present > 0) connection.setRequestProperty("Range", "bytes=$present-")
        val start = when (connection.responseCode) {
            HttpURLConnection.HTTP_OK -> 0L
            HttpURLConnection.HTTP_PARTIAL -> present
            // Everything is already there, or the file changed: start over next time.
            HTTP_RANGE_NOT_SATISFIABLE -> {
                partial.delete()
                throw IOException("the server refused to resume")
            }
            else -> throw IOException("the server answered ${connection.responseCode}")
        }
        val expected = connection.contentLengthLong.takeIf { it >= 0 }?.plus(start)
        RandomAccessFile(partial, "rw").use { file ->
            file.setLength(start)
            file.seek(start)
            var written = start
            val buffer = ByteArray(BUFFER)
            connection.inputStream.use { input ->
                while (true) {
                    currentCoroutineContext().ensureActive()
                    val count = input.read(buffer)
                    if (count < 0) break
                    file.write(buffer, 0, count)
                    written += count
                    onProgress(written)
                }
            }
            if (expected != null && written != expected) throw IOException("the connection was cut")
        }
        if (!partial.renameTo(target)) throw IOException("cannot rename $partial")
    } finally {
        connection.disconnect()
    }
}

/** Tries each address of the same file until one of them works. */
suspend fun download(urls: List<String>, target: File, onProgress: (Long) -> Unit) {
    for ((index, url) in urls.withIndex()) {
        try {
            return download(url, target, onProgress)
        } catch (error: IOException) {
            if (index == urls.lastIndex) throw error
        }
    }
}

private const val HTTP_RANGE_NOT_SATISFIABLE = 416
