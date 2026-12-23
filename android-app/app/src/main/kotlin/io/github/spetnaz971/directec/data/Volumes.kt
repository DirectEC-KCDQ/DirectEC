// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.
package io.github.spetnaz971.directec.data

import android.content.Context
import android.os.Environment
import android.os.StatFs
import android.os.storage.StorageManager
import java.io.File
import java.io.IOException
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext

/** A memory card or a USB disk. */
data class Volume(
    val name: String,
    /** Where DirectEC may write, null if it cannot. */
    val folder: String?,
    /** Whether the player could still allow it. */
    val canAsk: Boolean,
    val free: Long,
)

private fun canWrite(folder: File): Boolean = try {
    folder.mkdirs()
    File.createTempFile("directec", null, folder).delete()
} catch (_: IOException) {
    false
}

/** What is plugged in, without the storage of the phone. */
suspend fun volumesOf(context: Context): List<Volume> = withContext(Dispatchers.IO) {
    val manager = context.getSystemService(StorageManager::class.java)
    // Android gives each application a folder on the cards, for which nothing has to be allowed.
    val own = context.getExternalFilesDirs(null).filterNotNull()
    manager.storageVolumes.filter { !it.isPrimary && it.state == Environment.MEDIA_MOUNTED }.mapNotNull { volume ->
        val root = volume.directory ?: return@mapNotNull null
        val isAllowed = Environment.isExternalStorageManager(root)
        val folder = own.find { it.startsWith(root) } ?: File(root, "DirectEC").takeIf { isAllowed }
        val free = try {
            StatFs(root.path).availableBytes
        } catch (_: IllegalArgumentException) {
            // Unplugged in the meantime.
            return@mapNotNull null
        }
        Volume(volume.getDescription(context), folder?.takeIf(::canWrite)?.path, !isAllowed, free)
    }
}
