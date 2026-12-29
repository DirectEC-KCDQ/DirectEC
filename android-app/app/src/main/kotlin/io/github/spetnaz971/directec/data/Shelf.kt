// SPDX-License-Identifier: GPL-3.0-only
// Copyright (c) 2026 Spetnaz971.
package io.github.spetnaz971.directec.data

import android.content.Context
import io.github.spetnaz971.directec.core.Core
import io.github.spetnaz971.directec.core.CoreException
import io.github.spetnaz971.directec.core.EpicInstall
import io.github.spetnaz971.directec.core.SteamApp
import io.github.spetnaz971.directec.core.SteamStatus
import java.io.File
import java.io.IOException
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.sync.Mutex
import kotlinx.coroutines.sync.withLock
import kotlinx.coroutines.withContext
import kotlinx.serialization.json.jsonPrimitive

class Shelf(
    private val context: Context,
    private val core: Core,
    private val library: Library,
    private val covers: Covers,
    private val store: SteamStore,
    private val pictureOfEpic: suspend (String) -> ByteArray,
    private val mayAskSteam: () -> Boolean,
) {
    private val icon = File(context.cacheDir, "icon.png")

    private val mutex = Mutex()

    suspend fun nameOf(folder: String, executable: String): String? =
        mutex.withLock { core.artwork(folder, executable, icon.path).name }

    suspend fun readAgain() {
        val pending = library.games.value.filter {
            it.reading < READING ||
                (File(it.executable).name.equals("Schedule I.exe", ignoreCase = true) && "schedule_i" !in it.inspection)
        }
        for (game in pending) {
            val found = try {
                core.inspect(File(game.folder, game.executable).path)
            } catch (_: CoreException) {
                continue
            }
            library.update(game.id) {
                it.copy(
                    inspection = found.game,
                    is32Bit = found.is32Bit,
                    api = found.mainApi,
                    impossibleAntiCheats = found.impossibleAntiCheats,
                    reading = READING,
                )
            }
        }
    }

    suspend fun dressAll() {
        for ((id) in library.games.value) {
            mutex.withLock {
                library.games.value.find { it.id == id }?.takeIf(::couldBeBetter)?.let { find(it) }
            }
        }
    }

    private fun couldBeBetter(game: Game): Boolean =
        game.cover == null || (game.isCoverIcon && mayAskSteam() && !game.isCoverSearched)

    suspend fun dress(game: Game, isAsked: Boolean = false) = mutex.withLock {
        if (!game.isCoverChosen || isAsked) find(game, isAsked)
    }

    private suspend fun find(game: Game, insists: Boolean = false) {
        val artwork = core.artwork(game.folder, game.executable, icon.path)
        val app = game.steamApp ?: artwork.steamApp
        var isSearched = game.isCoverSearched
        val picture = artwork.picture?.let { tryStore(game) { read(File(it)) } }
            ?: game.ownEpic?.game?.cover?.let { address -> tryStore(game) { pictureOfEpic(address) } }
            ?: if (mayAskSteam() && (insists || !isSearched)) {
                try {
                    val known = app ?: store.find(game.name)?.id
                    val bytes = known?.let { store.cover(it) }
                    isSearched = true
                    bytes?.let { tryStore(game) { it } }
                } catch (_: IOException) {
                    null
                }
            } else {
                null
            }
        val small = if (picture == null && artwork.hasIcon) tryStore(game) { read(icon) } else null
        val found = picture ?: small
        replace(game) {
            if (it.isCoverChosen && !insists) it.copy(isCoverSearched = isSearched, steamApp = app) else it.copy(
                cover = found,
                isCoverIcon = small != null,
                isCoverChosen = false,
                isCoverSearched = isSearched,
                steamApp = app,
            )
        }
        found?.takeIf { name -> library.games.value.none { it.cover == name } }?.let { covers.remove(it) }
    }

    suspend fun choose(game: Game, picture: ByteArray) {
        val name = covers.store(game.id, picture)
        replace(game) { it.copy(cover = name, isCoverIcon = false, isCoverChosen = true) }
    }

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

    private suspend fun tryStore(game: Game, picture: suspend () -> ByteArray): String? = try {
        covers.store(game.id, picture())
    } catch (_: IOException) {
        null
    }

    private suspend fun read(file: File): ByteArray =
        withContext(Dispatchers.IO) { file.inputStream().use(::readPicture) }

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

    private fun steamId(app: SteamApp) = steamKey(app.id)

    suspend fun syncEpic(): List<EpicInstall> {
        val roots = epicRoots(context)
        val installed = core.installedEpicGames(roots)
        val byId = installed.associateBy { epicKey(it.game.app) }
        val known = library.games.value.filter { game -> game.ownEpic != null && (game.id in byId || roots.any { File(game.folder).startsWith(it) }) }
        follow(known, byId.keys.toList(), byId.map { (id, one) ->
            id to { describe(id, one.game.name, one.folder, one.executable).copy(ownEpic = one) }
        })
        for ((id, one) in byId) {
            if (library.games.value.any { it.id == id && it.ownEpic != one }) {
                library.update(id) { it.copy(folder = one.folder, executable = one.executable, ownEpic = one) }
            }
        }
        return installed
    }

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
            reading = READING,
        )
    }
}
