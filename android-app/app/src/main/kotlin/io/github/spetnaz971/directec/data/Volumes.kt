// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.
package io.github.spetnaz971.directec.data

import android.content.Context
import android.os.Environment
import android.os.StatFs
import android.os.storage.StorageManager
import io.github.spetnaz971.directec.core.tr
import java.io.File
import java.io.IOException
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext

data class Volume(
    val name: String,
    val folder: String?,
    val canAsk: Boolean,
    val free: Long,
)

private fun canWrite(folder: File): Boolean = try {
    folder.mkdirs()
    File.createTempFile("directec", null, folder).delete()
} catch (_: IOException) {
    false
}

data class InstallPlace(
    val volume: String?,
    val name: String,
    val free: Long,
)

suspend fun placesOf(context: Context): List<InstallPlace> {
    val (_, free) = roomOf(context)
    val disks = volumesOf(context).mapNotNull { volume -> volume.folder?.let { InstallPlace(it, volume.name, volume.free) } }
    return listOf(InstallPlace(null, tr("Téléphone"), free)) + disks
}

suspend fun volumesOf(context: Context): List<Volume> = withContext(Dispatchers.IO) {
    val manager = context.getSystemService(StorageManager::class.java)
    val own = context.getExternalFilesDirs(null).filterNotNull()
    manager.storageVolumes.filter { !it.isPrimary && it.state == Environment.MEDIA_MOUNTED }.mapNotNull { volume ->
        val root = volume.directory ?: return@mapNotNull null
        val isAllowed = Environment.isExternalStorageManager(root)
        val folder = own.find { it.startsWith(root) } ?: File(root, "DirectEC").takeIf { isAllowed }
        val free = try {
            StatFs(root.path).availableBytes
        } catch (_: IllegalArgumentException) {
            return@mapNotNull null
        }
        Volume(volume.getDescription(context), folder?.takeIf(::canWrite)?.path, !isAllowed, free)
    }
}
