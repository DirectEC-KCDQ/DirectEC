// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.
package io.github.spetnaz971.directec.data

import io.github.spetnaz971.directec.core.json
import io.github.spetnaz971.directec.core.tr
import java.io.File
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.sync.Mutex
import kotlinx.coroutines.sync.withLock
import kotlinx.coroutines.withContext
import kotlinx.serialization.Serializable
import kotlinx.serialization.json.JsonObject

/** A game of the player. */
@Serializable
data class Game(
    val id: String,
    val name: String,
    /** Folder shown to the game as drive G:. */
    val folder: String,
    /** From the folder. */
    val executable: String,
    val fingerprint: String,
    /** What the core found in the executable. */
    val inspection: JsonObject,
    val is32Bit: Boolean,
    val api: String? = null,
    val impossibleAntiCheats: List<String> = emptyList(),
    /** Settings changed by the player; the others are chosen by the profiles. */
    val player: JsonObject = JsonObject(emptyMap()),
    /** The files belong to DirectEC, and go away with the game. */
    val isCopied: Boolean = false,
    val lastPlayed: Long = 0,
    val playedSeconds: Long = 0,
    /** Name of its picture in [Covers]. */
    val cover: String? = null,
    /** Only the icon of its program: shown small. */
    val isCoverIcon: Boolean = false,
    /** Chosen by the player: never replaced by another one. */
    val isCoverChosen: Boolean = false,
    /** The store was asked and has nothing better. */
    val isCoverSearched: Boolean = false,
    /** Number of the game on Steam. */
    val steamApp: Int? = null,
    /** Installed by the Steam client, which starts it. */
    val isFromSteam: Boolean = false,
    /** Installed by the Epic Games launcher, which starts it. */
    val epic: EpicGame? = null,
) {
    /** The client of a store installed it, starts it and removes it. */
    val isFromStore: Boolean get() = isFromSteam || epic != null

    /** Name of its Windows environment. Games of a store share the one of its client. */
    val prefix: String get() = when {
        isFromSteam -> STEAM_PREFIX
        epic != null -> EPIC_PREFIX
        else -> id
    }

    /** Where to look for saves besides Windows. Copies of a store are about all of its games. */
    val ownFolder: String? get() = folder.takeUnless { isFromStore }
}

/** What the core needs to have it started. */
@Serializable
data class EpicGame(val id: String, val folder: String)

const val STEAM_PREFIX = "steam"
const val EPIC_PREFIX = "epic"

/** The games, kept in one file. */
class Library(private val file: File) {
    private val mutex = Mutex()
    private val mutableGames = MutableStateFlow(read())

    /** Last played first. */
    val games: StateFlow<List<Game>> = mutableGames.asStateFlow()

    suspend fun save(game: Game) = change { games -> games.filter { it.id != game.id } + game }

    suspend fun remove(id: String) = change { games -> games.filter { it.id != id } }

    suspend fun update(id: String, transform: (Game) -> Game) = change { games ->
        games.map { if (it.id == id) transform(it) else it }
    }

    private suspend fun change(transform: (List<Game>) -> List<Game>) = mutex.withLock {
        val games = transform(mutableGames.value).sortedWith(
            compareByDescending(Game::lastPlayed).thenBy(String.CASE_INSENSITIVE_ORDER, Game::name),
        )
        withContext(Dispatchers.IO) {
            // Never half written, even if the phone turns off.
            val next = File(file.path + ".new")
            next.writeText(json.encodeToString(games))
            check(next.renameTo(file)) { "cannot save the library" }
        }
        mutableGames.value = games
    }

    private fun read(): List<Game> = if (file.exists()) json.decodeFromString(file.readText()) else emptyList()
}

/** "DevilMayCry4SpecialEdition.exe" becomes "Devil May Cry 4 Special Edition". */
fun readableName(executable: String): String {
    val stem = executable.substringAfterLast('/').substringBeforeLast('.')
        .replace(Regex("(?i)[-_ ]*(win(32|64)|x(86|64)|shipping|launcher)\\b"), "")
    return stem
        .replace(Regex("[-_.]+"), " ")
        .replace(Regex("(?<=[a-zà-ÿ])(?=[A-Z0-9])|(?<=[0-9])(?=[A-Z][a-z])|(?<=[A-Z])(?=[A-Z][a-z])"), " ")
        .replace(Regex("\\s+"), " ")
        .trim()
        .ifEmpty { stem.ifEmpty { tr("Jeu") } }
        .replaceFirstChar(Char::uppercase)
}

/** Identifier accepted by the core, different for each executable. */
fun gameId(name: String, fingerprint: String): String {
    val slug = name.lowercase().replace(Regex("[^a-z0-9]+"), "-").trim('-').take(40).trim('-')
    return listOf(slug, fingerprint.take(8)).filter(String::isNotEmpty).joinToString("-")
}
