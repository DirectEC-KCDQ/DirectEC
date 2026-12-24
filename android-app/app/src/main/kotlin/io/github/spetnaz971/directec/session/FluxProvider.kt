// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.
package io.github.spetnaz971.directec.session

import android.content.ContentProvider
import android.content.ContentValues
import android.database.Cursor
import android.database.MatrixCursor
import android.net.Uri
import android.os.ParcelFileDescriptor
import android.system.Os
import android.system.StructPollfd
import java.io.File
import java.io.FileInputStream
import java.io.FileNotFoundException
import java.io.IOException
import java.io.OutputStream
import java.io.RandomAccessFile
import kotlin.concurrent.thread

class FluxProvider : ContentProvider() {
    override fun onCreate(): Boolean = true

    private fun streams(): List<File> {
        val context = context?.takeIf(::isDeveloper) ?: return emptyList()
        return File(context.filesDir, "logs/flux").listFiles().orEmpty().filter(::isStream).sortedBy { it.name }
    }

    override fun query(uri: Uri, projection: Array<String>?, selection: String?, arguments: Array<String>?, order: String?): Cursor {
        val cursor = MatrixCursor(arrayOf("name", "size"))
        streams().forEach { cursor.addRow(arrayOf<Any>(it.name, it.length())) }
        return cursor
    }

    override fun openFile(uri: Uri, mode: String): ParcelFileDescriptor {
        val path = uri.pathSegments
        val isLive = path.getOrNull(2) == "live"
        if (mode != "r" || path.size != (if (isLive) 3 else 2)) throw FileNotFoundException("$uri")
        val (name, offset) = path
        val stream = streams().find { it.name == name } ?: throw FileNotFoundException("$uri")
        val start = offset.toLongOrNull()?.takeIf { it >= 0 } ?: throw FileNotFoundException("$uri")
        if (isLive) return follow(stream, start)
        val descriptor = ParcelFileDescriptor.open(stream, ParcelFileDescriptor.MODE_READ_ONLY)
        FileInputStream(descriptor.fileDescriptor).channel.position(start)
        return descriptor
    }

    private fun follow(stream: File, start: Long): ParcelFileDescriptor {
        val (output, input) = ParcelFileDescriptor.createPipe()
        thread(name = "flux") {
            try {
                RandomAccessFile(stream, "r").use { file ->
                    ParcelFileDescriptor.AutoCloseOutputStream(input).use { copy ->
                        val reader = StructPollfd().apply { fd = copy.fd }
                        file.seek(start)
                        copyLive(file, copy) {
                            Os.poll(arrayOf(reader), PERIOD_MS) == 0 && streams().lastOrNull()?.name == stream.name
                        }
                    }
                }
            } catch (_: IOException) {
            }
        }
        return output
    }

    override fun getType(uri: Uri): String = "application/jsonl"

    override fun insert(uri: Uri, values: ContentValues?): Uri? = null

    override fun update(uri: Uri, values: ContentValues?, selection: String?, arguments: Array<String>?): Int = 0

    override fun delete(uri: Uri, selection: String?, arguments: Array<String>?): Int = 0

    private companion object {
        const val PERIOD_MS = 200
    }
}

private const val LARGEST = 1 shl 16
private val NAME = Regex("""\d{15}\.jsonl""")

private fun isStream(file: File) = NAME.matches(file.name) && file.isFile && file.canonicalFile.name == file.name && file.canonicalFile.parentFile == file.parentFile?.canonicalFile

internal fun copyLive(file: RandomAccessFile, output: OutputStream, waits: () -> Boolean) {
    val buffer = ByteArray(LARGEST)
    var isLast = false
    while (true) {
        val length = file.read(buffer)
        if (length > 0) {
            output.write(buffer, 0, length)
            output.flush()
        } else if (isLast) {
            return
        } else {
            isLast = !waits()
        }
    }
}
