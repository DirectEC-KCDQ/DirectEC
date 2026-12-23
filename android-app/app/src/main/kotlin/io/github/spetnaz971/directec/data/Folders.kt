// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.
package io.github.spetnaz971.directec.data

import android.content.ContentResolver
import android.net.Uri
import android.provider.DocumentsContract
import android.provider.DocumentsContract.Document
import java.io.File
import java.io.IOException
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.currentCoroutineContext
import kotlinx.coroutines.ensureActive
import kotlinx.coroutines.withContext

private const val STORAGE_AUTHORITY = "com.android.externalstorage.documents"

/**
 * Path of a folder picked by the player, null if it is not on the storage of the
 * phone, for example in the cloud.
 */
fun pathOfTree(tree: Uri): String? =
    if (tree.authority == STORAGE_AUTHORITY) pathOfDocument(DocumentsContract.getTreeDocumentId(tree)) else null

/** `primary:Jeux/DMC4` is `/storage/emulated/0/Jeux/DMC4`. */
fun pathOfDocument(id: String): String? {
    val (volume, path) = id.split(':', limit = 2).takeIf { it.size == 2 } ?: return null
    val root = when {
        volume == "primary" -> "/storage/emulated/0"
        volume == "home" -> "/storage/emulated/0/Documents"
        Regex("[0-9A-Fa-f]{4}-[0-9A-Fa-f]{4}|[0-9A-Fa-f]{16}").matches(volume) -> "/storage/$volume"
        else -> return null
    }
    return if (path.isEmpty()) root else "$root/${path.trim('/')}"
}

private class Item(val id: String, val name: String, val isFolder: Boolean, val size: Long)

private fun ContentResolver.children(tree: Uri, parent: String): List<Item> {
    val columns = arrayOf(
        Document.COLUMN_DOCUMENT_ID,
        Document.COLUMN_DISPLAY_NAME,
        Document.COLUMN_MIME_TYPE,
        Document.COLUMN_SIZE,
    )
    val uri = DocumentsContract.buildChildDocumentsUriUsingTree(tree, parent)
    val cursor = query(uri, columns, null, null, null) ?: throw IOException("unreadable folder")
    return cursor.use {
        buildList {
            while (it.moveToNext()) {
                val isFolder = it.getString(2) == Document.MIME_TYPE_DIR
                add(Item(it.getString(0), it.getString(1), isFolder, if (isFolder) 0 else it.getLong(3)))
            }
        }
    }
}

/** Copies a folder picked by the player into [target], which must not exist. */
suspend fun copyTree(resolver: ContentResolver, tree: Uri, target: File, onProgress: (Long, Long) -> Unit) =
    withContext(Dispatchers.IO) {
        val files = mutableListOf<Pair<Item, File>>()
        val folders = ArrayDeque(listOf(DocumentsContract.getTreeDocumentId(tree) to target))
        while (folders.isNotEmpty()) {
            currentCoroutineContext().ensureActive()
            val (id, folder) = folders.removeFirst()
            for (item in resolver.children(tree, id)) {
                // The name comes from another application.
                if (!isPlainName(item.name)) continue
                val destination = File(folder, item.name)
                if (item.isFolder) folders += item.id to destination else files += item to destination
            }
        }
        val total = files.sumOf { it.first.size }
        // Copied aside: an interrupted copy is not mistaken for a game.
        val staging = File(target.path + ".new")
        staging.deleteRecursively()
        try {
            var copied = 0L
            val buffer = ByteArray(1 shl 20)
            for ((item, destination) in files) {
                val output = File(staging, destination.relativeTo(target).path)
                output.parentFile?.mkdirs()
                val uri = DocumentsContract.buildDocumentUriUsingTree(tree, item.id)
                val input = resolver.openInputStream(uri) ?: throw IOException("unreadable file: ${item.name}")
                input.use {
                    output.outputStream().use { stream ->
                        while (true) {
                            currentCoroutineContext().ensureActive()
                            val count = it.read(buffer)
                            if (count < 0) break
                            stream.write(buffer, 0, count)
                            copied += count
                            onProgress(copied, total)
                        }
                    }
                }
            }
            target.parentFile?.mkdirs()
            if (!staging.renameTo(target)) throw IOException("cannot finish the copy")
        } finally {
            staging.deleteRecursively()
        }
    }

fun isPlainName(name: String): Boolean =
    name.isNotEmpty() && name != "." && name != ".." && '/' !in name && '\u0000' !in name
