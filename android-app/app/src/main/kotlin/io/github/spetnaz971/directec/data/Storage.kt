// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.
package io.github.spetnaz971.directec.data

import android.app.usage.StorageStatsManager
import android.content.Context
import android.os.storage.StorageManager
import io.github.spetnaz971.directec.core.Core
import java.io.File
import java.io.IOException
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext

/** Room taken by DirectEC, and left on the phone. In bytes. */
data class Storage(
    val total: Long,
    val free: Long,
    /** The APK, and the libraries Android took out of it. */
    val application: Long,
    val components: Long,
    val environments: Long,
    val saves: Long,
    /** Of the games, and of DirectEC itself. */
    val caches: Long,
    /** Games copied in DirectEC, by identifier. Those played from their own folder do not count. */
    val games: Map<String, Long>,
) {
    val used: Long get() = application + components + environments + saves + caches + games.values.sum()
}

private fun sizeOf(file: File): Long = file.walkBottomUp().filter { it.isFile }.sumOf { it.length() }

/** The same numbers as in the settings of Android: total and free. */
suspend fun roomOf(context: Context): Pair<Long, Long> = withContext(Dispatchers.IO) {
    try {
        val stats = context.getSystemService(StorageStatsManager::class.java)
        stats.getTotalBytes(StorageManager.UUID_DEFAULT) to stats.getFreeBytes(StorageManager.UUID_DEFAULT)
    } catch (_: IOException) {
        context.filesDir.totalSpace to context.filesDir.freeSpace
    }
}

suspend fun measureStorage(context: Context, core: Core, games: List<Game>): Storage {
    val usage = core.storage()
    val (total, free) = roomOf(context)
    return withContext(Dispatchers.IO) {
        val info = context.applicationInfo
        Storage(
            total, free,
            application = sizeOf(File(info.sourceDir)) + sizeOf(File(info.nativeLibraryDir)),
            components = usage.components,
            environments = usage.environments,
            saves = usage.saves,
            caches = usage.caches + sizeOf(context.cacheDir),
            games = games.filter(Game::isCopied).associate { it.id to sizeOf(File(it.folder)) },
        )
    }
}

/** Everything DirectEC can make again. */
suspend fun clearCaches(context: Context, core: Core) {
    core.clearCaches()
    withContext(Dispatchers.IO) {
        val left = context.cacheDir.listFiles().orEmpty().filterNot(File::deleteRecursively)
        if (left.isNotEmpty()) throw IOException("cannot delete ${left.first().name}")
    }
}
