// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.
package io.github.spetnaz971.directec.data

import io.github.spetnaz971.directec.core.Component
import io.github.spetnaz971.directec.core.EpicInstall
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
import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive

@Serializable
data class Game(
    val id: String,
    val name: String,
    val folder: String,
    val executable: String,
    val fingerprint: String,
    val inspection: JsonObject,
    val is32Bit: Boolean,
    val api: String? = null,
    val impossibleAntiCheats: List<String> = emptyList(),
    val player: JsonObject = JsonObject(emptyMap()),
    val isCopied: Boolean = false,
    val installer: String? = null,
    val lastPlayed: Long = 0,
    val playedSeconds: Long = 0,
    val cover: String? = null,
    val isCoverIcon: Boolean = false,
    val isCoverChosen: Boolean = false,
    val isCoverSearched: Boolean = false,
    val steamApp: Int? = null,
    val isFromSteam: Boolean = false,
    val epic: EpicGame? = null,
    val ownEpic: EpicInstall? = null,
) {
    val hasAntiCheat: Boolean get() = !(inspection["anti_cheats"] as? JsonArray).isNullOrEmpty()

    val isInstaller: Boolean get() = !isFromStore && executable.substringAfterLast('/').lowercase().let { name ->
        name.endsWith(".msi") || INSTALLERS.any { it in name }
    }

    val isFromStore: Boolean get() = isFromSteam || isFromEpic

    val isFromEpic: Boolean get() = epic != null || ownEpic != null

    val prefix: String get() = when {
        isFromSteam -> STEAM_PREFIX
        epic != null -> EPIC_PREFIX
        else -> id
    }

    val ownFolder: String? get() = folder.takeUnless { isFromSteam || epic != null }
}

@Serializable
data class EpicGame(val id: String, val folder: String)

private val INSTALLERS = listOf("setup", "install")

const val STEAM_PREFIX = "steam"
const val EPIC_PREFIX = "epic"

class Library(private val file: File) {
    private val mutex = Mutex()
    private val mutableGames = MutableStateFlow(read())

    val games: StateFlow<List<Game>> = mutableGames.asStateFlow()

    suspend fun save(game: Game) = change { games -> games.filter { it.id != game.id } + game }

    suspend fun remove(id: String) = change { games -> games.filter { it.id != id } }

    suspend fun update(id: String, transform: (Game) -> Game) = change { games ->
        games.map { if (it.id == id) transform(it) else it }
    }

    suspend fun replace(old: Component, new: Component) {
        val setting = old.kind.replace('-', '_')
        val isUsed = { game: Game -> (game.player[setting] as? JsonPrimitive)?.content == old.id }
        if (games.value.none(isUsed)) return
        change { games ->
            games.map { if (isUsed(it)) it.copy(player = JsonObject(it.player + (setting to JsonPrimitive(new.id)))) else it }
        }
    }

    private suspend fun change(transform: (List<Game>) -> List<Game>) = mutex.withLock {
        val games = transform(mutableGames.value).sortedWith(
            compareByDescending(Game::lastPlayed).thenBy(String.CASE_INSENSITIVE_ORDER, Game::name),
        )
        withContext(Dispatchers.IO) {
            val next = File(file.path + ".new")
            next.writeText(json.encodeToString(games))
            check(next.renameTo(file)) { "cannot save the library" }
        }
        mutableGames.value = games
    }

    private fun read(): List<Game> = if (file.exists()) json.decodeFromString(file.readText()) else emptyList()
}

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

fun gameId(name: String, fingerprint: String): String {
    val slug = name.lowercase().replace(Regex("[^a-z0-9]+"), "-").trim('-').take(40).trim('-')
    return listOf(slug, fingerprint.take(8)).filter(String::isNotEmpty).joinToString("-")
}
