// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.
package io.github.spetnaz971.directec.data

import android.content.Context
import io.github.spetnaz971.directec.core.Core
import io.github.spetnaz971.directec.core.CoreException
import io.github.spetnaz971.directec.core.EpicApp
import io.github.spetnaz971.directec.core.EpicStatus
import io.github.spetnaz971.directec.core.SteamApp
import io.github.spetnaz971.directec.core.SteamStatus
import java.io.File
import java.io.IOException
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.sync.Mutex
import kotlinx.coroutines.sync.withLock
import kotlinx.coroutines.withContext
import kotlinx.serialization.json.jsonPrimitive

/** Gives the games their cover, and brings in those of the stores. */
class Shelf(
    context: Context,
    private val core: Core,
    private val library: Library,
    private val covers: Covers,
    private val store: SteamStore,
    private val mayAskSteam: () -> Boolean,
) {
    private val icon = File(context.cacheDir, "icon.png")

    /** One game at a time: they share the file of the icon. */
    private val mutex = Mutex()

    /** The name written in the program by its publisher. */
    suspend fun nameOf(folder: String, executable: String): String? =
        mutex.withLock { core.artwork(folder, executable, icon.path).name }

    /** For the games that could have a better one than now. */
    suspend fun dressAll() {
        for ((id) in library.games.value) {
            mutex.withLock {
                // As it is now: another call may just have found its cover.
                library.games.value.find { it.id == id }?.takeIf(::couldBeBetter)?.let { find(it) }
            }
        }
    }

    private fun couldBeBetter(game: Game): Boolean =
        game.cover == null || (game.isCoverIcon && mayAskSteam() && !game.isCoverSearched)

    /**
     * The picture next to the game, else the one of the Steam client, else the one of the
     * store if the player agreed, else the icon of the program. [isAsked] when the player
     * wants it instead of the picture they chose.
     */
    suspend fun dress(game: Game, isAsked: Boolean = false) = mutex.withLock {
        if (!game.isCoverChosen || isAsked) find(game, isAsked)
    }

    /** The store is asked once for each game, unless the player [insists]. */
    private suspend fun find(game: Game, insists: Boolean = false) {
        val artwork = core.artwork(game.folder, game.executable, icon.path)
        val app = game.steamApp ?: artwork.steamApp
        var isSearched = game.isCoverSearched
        val picture = artwork.picture?.let { tryStore(game) { read(File(it)) } }
            ?: if (mayAskSteam() && (insists || !isSearched)) {
                try {
                    val known = app ?: store.find(game.name)?.id
                    val bytes = known?.let { store.cover(it) }
                    isSearched = true
                    bytes?.let { tryStore(game) { it } }
                } catch (_: IOException) {
                    // Offline: there will be another day.
                    null
                }
            } else {
                null
            }
        val small = if (picture == null && artwork.hasIcon) tryStore(game) { read(icon) } else null
        replace(game) {
            it.copy(
                cover = picture ?: small,
                isCoverIcon = small != null,
                isCoverChosen = false,
                isCoverSearched = isSearched,
                steamApp = app,
            )
        }
    }

    suspend fun choose(game: Game, picture: ByteArray) {
        val name = covers.store(game.id, picture)
        replace(game) { it.copy(cover = name, isCoverIcon = false, isCoverChosen = true) }
    }

    /** False if Steam has no picture. */
    suspend fun choose(game: Game, from: StoreGame): Boolean {
        val bytes = store.cover(from.id) ?: return false
        choose(game, bytes)
        return true
    }

    private suspend fun replace(game: Game, change: (Game) -> Game) {
        var old: String? = null
        var new: String? = null
        library.update(game.id) {
            old = it.cover
            change(it).also { changed -> new = changed.cover }
        }
        old?.takeIf { it != new }?.let { covers.remove(it) }
    }

    /** Null if it is not a picture: anyone can name a file "cover.jpg". */
    private suspend fun tryStore(game: Game, picture: suspend () -> ByteArray): String? = try {
        covers.store(game.id, picture())
    } catch (_: IOException) {
        null
    }

    private suspend fun read(file: File): ByteArray =
        withContext(Dispatchers.IO) { file.inputStream().use(::readPicture) }

    /** The games of the library follow those of the Steam client. */
    suspend fun syncSteam(): SteamStatus {
        val status = core.steam()
        val apps = status.apps.map { it.app }
        follow(library.games.value.filter { it.isFromSteam }, apps.map { steamId(it) }, apps.filter { it.isInstalled }.map { app ->
            steamId(app) to {
                val executable = core.executables(app.folder).firstOrNull { !it.isTool }?.path
                executable?.let { describe(steamId(app), app.name, app.folder, it).copy(steamApp = app.id, isFromSteam = true) }
            }
        })
        return status
    }

    private fun steamId(app: SteamApp) = "steam-${app.id}"

    /** The same for the Epic Games launcher, which says which program to start. */
    suspend fun syncEpic(): EpicStatus {
        val status = core.epic()
        follow(library.games.value.filter { it.epic != null }, status.apps.map { epicId(it) }, status.apps.filter { it.isInstalled }.map { app ->
            epicId(app) to { describe(epicId(app), app.name, app.folder, app.executable).copy(epic = EpicGame(app.id, app.windowsFolder)) }
        })
        return status
    }

    private fun epicId(app: EpicApp) = "epic-${app.id.replace(Regex("[^A-Za-z0-9]"), "-")}"

    /** Removes the games that are gone, and adds the new ones. */
    private suspend fun follow(known: List<Game>, present: List<String>, installed: List<Pair<String, suspend () -> Game?>>) {
        for (game in known.filter { it.id !in present }) {
            library.remove(game.id)
            game.cover?.let { covers.remove(it) }
        }
        for ((id, describe) in installed) {
            if (known.any { it.id == id }) continue
            val game = try {
                describe()
            } catch (_: CoreException) {
                // Moved or damaged: the others are still shown.
                null
            } ?: continue
            library.save(game)
            dress(game)
        }
    }

    private suspend fun describe(id: String, name: String, folder: String, executable: String): Game {
        val inspection = core.inspect(File(folder, executable).path)
        return Game(
            id = id,
            name = name,
            folder = folder,
            executable = executable,
            fingerprint = inspection.game.getValue("fingerprint").jsonPrimitive.content,
            inspection = inspection.game,
            is32Bit = inspection.is32Bit,
            api = inspection.mainApi,
            impossibleAntiCheats = inspection.impossibleAntiCheats,
        )
    }
}
