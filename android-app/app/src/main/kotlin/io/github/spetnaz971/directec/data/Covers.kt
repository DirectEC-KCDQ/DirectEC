// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.
package io.github.spetnaz971.directec.data

import android.graphics.Bitmap
import android.graphics.ImageDecoder
import android.util.LruCache
import androidx.compose.ui.graphics.ImageBitmap
import androidx.compose.ui.graphics.asImageBitmap
import java.io.ByteArrayOutputStream
import java.io.File
import java.io.IOException
import java.io.InputStream
import java.nio.ByteBuffer
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext

private const val LARGEST_WIDTH = 720
private const val LARGEST_HEIGHT = 1080
private const val LARGEST_FILE = 32 shl 20
private const val QUALITY = 90
private const val KEPT_IN_MEMORY = 48

class Covers(private val folder: File, private val decode: (ByteArray) -> Bitmap = ::decodePicture) {
    private val memory = LruCache<String, ImageBitmap>(KEPT_IN_MEMORY)

    suspend fun store(id: String, bytes: ByteArray): String = withContext(Dispatchers.IO) {
        val picture = decode(bytes)
        folder.mkdirs()
        val file = File.createTempFile("$id.", ".webp", folder)
        try {
            val isWritten = file.outputStream().use { picture.compress(Bitmap.CompressFormat.WEBP_LOSSY, QUALITY, it) }
            if (!isWritten) throw IOException("cannot write the cover")
        } catch (error: IOException) {
            file.delete()
            throw error
        }
        file.name
    }

    suspend fun load(name: String): ImageBitmap? = read(File(folder, name))

    suspend fun read(file: File): ImageBitmap? = memory[file.path] ?: withContext(Dispatchers.IO) {
        try {
            decode(file.inputStream().use(::readPicture)).asImageBitmap().also { memory.put(file.path, it) }
        } catch (_: IOException) {
            null
        }
    }

    suspend fun remove(name: String) = withContext(Dispatchers.IO) {
        val file = File(folder, name)
        memory.remove(file.path)
        file.delete()
    }
}

fun readPicture(input: InputStream): ByteArray {
    val output = ByteArrayOutputStream()
    val buffer = ByteArray(64 * 1024)
    while (true) {
        val count = input.read(buffer)
        if (count < 0) return output.toByteArray()
        output.write(buffer, 0, count)
        if (output.size() > LARGEST_FILE) throw IOException("the picture is too large")
    }
}

fun decodePicture(bytes: ByteArray): Bitmap =
    ImageDecoder.decodeBitmap(ImageDecoder.createSource(ByteBuffer.wrap(bytes))) { decoder, info, _ ->
        decoder.allocator = ImageDecoder.ALLOCATOR_SOFTWARE
        val scale = minOf(LARGEST_WIDTH.toFloat() / info.size.width, LARGEST_HEIGHT.toFloat() / info.size.height)
        if (scale < 1) {
            decoder.setTargetSize(
                (info.size.width * scale).toInt().coerceAtLeast(1),
                (info.size.height * scale).toInt().coerceAtLeast(1),
            )
        }
    }
