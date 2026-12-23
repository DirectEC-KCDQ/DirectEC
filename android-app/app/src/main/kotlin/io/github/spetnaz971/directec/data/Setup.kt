// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.
package io.github.spetnaz971.directec.data

import android.content.Context
import android.net.Uri
import androidx.core.content.edit
import io.github.spetnaz971.directec.core.Component
import io.github.spetnaz971.directec.core.Core
import io.github.spetnaz971.directec.core.CoreException
import io.github.spetnaz971.directec.core.messageOf
import java.io.File
import java.io.IOException
import java.security.MessageDigest
import kotlin.coroutines.cancellation.CancellationException
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.NonCancellable
import kotlinx.coroutines.coroutineScope
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.flow.update
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext

private const val RUNTIME_LIBS = "runtime/runtime-libs.zip"
private const val POLL_MS = 200L
private const val FRESH = "fresh"
private const val STARTING = "starting"

/** What happens to a component being installed. */
sealed interface InstallState {
    data class Downloading(val bytes: Long, val total: Long) : InstallState

    data object Installing : InstallState

    data class Failed(val message: String) : InstallState
}

/** Installs components, from the catalogue or from the files of the player. */
class Setup(private val context: Context, private val core: Core, catalog: Catalog) {
    private val mutableCatalog = MutableStateFlow(catalog)

    /** The components DirectEC was tested with. */
    val catalog: StateFlow<Catalog> = mutableCatalog.asStateFlow()

    /** Uses a published catalogue if it is more recent. */
    fun offer(published: Catalog?) = mutableCatalog.update { it.updatedBy(published) }

    private val downloads = File(context.cacheDir, "downloads")
    private val mutableInstalled = MutableStateFlow<List<Component>?>(null)
    private val mutableStates = MutableStateFlow<Map<String, InstallState>>(emptyMap())

    private val marks = context.getSharedPreferences("components", Context.MODE_PRIVATE)
    private val mutableFresh = MutableStateFlow(marks.getStringSet(FRESH, null).orEmpty().toSet())

    /** Keys of the components that no game has used since they were installed. */
    val fresh: StateFlow<Set<String>> = mutableFresh.asStateFlow()

    /** Null until known. */
    val installed: StateFlow<List<Component>?> = mutableInstalled.asStateFlow()

    /** By identifier of the catalogue, or name of the file. */
    val states: StateFlow<Map<String, InstallState>> = mutableStates.asStateFlow()

    suspend fun refresh() {
        mutableInstalled.value = core.components()
    }

    /** Components without which no game starts on this phone. */
    fun missing(installed: List<Component>, gpu: String): List<Need> =
        // Any version will do: the player may have imported another one.
        catalog.value.needs(installed.map { it.kind }.toSet(), gpu)

    /** Installs the libraries of the APK, again after each update of theirs. */
    suspend fun installRuntimeLibraries() {
        val digest = MessageDigest.getInstance("SHA-256")
        val archive = File(context.cacheDir, "runtime-libs.zip")
        val hash = withContext(Dispatchers.IO) {
            context.assets.open(RUNTIME_LIBS).use { input ->
                archive.outputStream().use { output ->
                    val buffer = ByteArray(1 shl 16)
                    while (true) {
                        val count = input.read(buffer)
                        if (count < 0) break
                        digest.update(buffer, 0, count)
                        output.write(buffer, 0, count)
                    }
                }
            }
            digest.digest().joinToString("") { "%02x".format(it) }
        }
        val stamp = File(context.filesDir, "runtime-libs.sha256")
        val isCurrent = stamp.exists() && stamp.readText() == hash &&
            core.components().any { it.kind == "runtime-libs" }
        if (!isCurrent) {
            val current = core.install("runtime-libs", archive.path, hash, null)
            // The libraries of an older application would only take room.
            core.components().filter { it.kind == current.kind && it.id != current.id }.forEach { core.remove(it) }
            stamp.writeText(hash)
        }
        archive.delete()
        refresh()
    }

    /** Returns false if it failed; the reason is in [states]. */
    suspend fun install(entry: CatalogEntry): Boolean = follow(entry.id) {
        if (!entry.isPinned) throw IOException("${entry.id} cannot be checked")
        val archive = File(downloads, entry.sha256)
        show(entry.id, InstallState.Downloading(0, entry.bytes))
        download(entry.urls, archive) { show(entry.id, InstallState.Downloading(it, entry.bytes)) }
        show(entry.id, InstallState.Installing)
        try {
            add { core.install(entry.id, archive.path, entry.sha256, entry.id) }
        } finally {
            // Wrong or installed: not needed any more.
            archive.delete()
        }
    }

    /** Installs a file picked by the player. */
    suspend fun import(uri: Uri, name: String): Boolean = follow(name) {
        show(name, InstallState.Installing)
        val archive = File(context.cacheDir, "import-${System.nanoTime()}")
        try {
            withContext(Dispatchers.IO) {
                val input = context.contentResolver.openInputStream(uri) ?: throw IOException("unreadable file")
                input.use { archive.outputStream().use { output -> it.copyTo(output) } }
            }
            // Packages name themselves, a driver alone does not.
            val label = name.removeSuffix(".so").takeIf { it != name }
            add { core.install(name, archive.path, null, label) }
        } finally {
            withContext(NonCancellable + Dispatchers.IO) { archive.delete() }
        }
    }

    /** The same files again are nothing new. */
    private suspend fun add(install: suspend () -> Component) {
        val before = core.components()
        val component = install()
        if (before.none { it.key == component.key && it.sha256 == component.sha256 }) changeFresh(fresh.value + component.key)
    }

    private fun changeFresh(keys: Set<String>) {
        mutableFresh.value = keys
        marks.edit { putStringSet(FRESH, keys) }
    }

    /** A game starts with these. This process may be gone when it ends. */
    fun starting(components: List<Component>) = marks.edit { putStringSet(STARTING, components.map { it.key }.toSet()) }

    /** The game that was starting has ended. If it did run, its components are not new any more. */
    fun ended(hasRun: Boolean) {
        val used = marks.getStringSet(STARTING, null).orEmpty().toSet()
        marks.edit { remove(STARTING) }
        if (hasRun) changeFresh(fresh.value - used)
    }

    suspend fun remove(component: Component) {
        core.remove(component)
        changeFresh(fresh.value - component.key)
        refresh()
    }

    fun dismiss(id: String) = mutableStates.update { it - id }

    private fun show(id: String, state: InstallState) = mutableStates.update { it + (id to state) }

    private suspend fun follow(id: String, work: suspend () -> Unit): Boolean = try {
        coroutineScope {
            // The core does not see cancellations by itself.
            val watcher = launch {
                try {
                    while (true) delay(POLL_MS)
                } finally {
                    withContext(NonCancellable) { core.cancel(id) }
                }
            }
            work()
            watcher.cancel()
        }
        dismiss(id)
        refresh()
        true
    } catch (cancelled: CancellationException) {
        dismiss(id)
        throw cancelled
    } catch (error: CoreException) {
        show(id, InstallState.Failed(messageOf(error)))
        false
    } catch (error: IOException) {
        show(id, InstallState.Failed(messageOf(error)))
        false
    }
}
