// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.
package io.github.spetnaz971.directec.data

import io.github.spetnaz971.directec.core.AppliedTreatment
import io.github.spetnaz971.directec.core.Cause
import io.github.spetnaz971.directec.core.Consultation
import io.github.spetnaz971.directec.core.Core
import io.github.spetnaz971.directec.core.SessionRequest
import io.github.spetnaz971.directec.core.Treatment
import io.github.spetnaz971.directec.core.Visit
import io.github.spetnaz971.directec.core.WindowsModule
import kotlinx.coroutines.NonCancellable
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.flow.first
import kotlinx.coroutines.flow.update
import kotlinx.coroutines.withContext
import kotlinx.serialization.json.JsonElement
import kotlinx.serialization.json.JsonObject

/** What the doctor is doing. */
enum class DoctorWork { Examining, Installing, Treating }

data class DoctorState(
    val gameId: String? = null,
    val symptom: String? = null,
    val consultation: Consultation? = null,
    val work: DoctorWork? = null,
)

/**
 * Direct'Doctor, seen from the application: the core finds and remembers, this class installs what
 * a treatment needs and changes the settings of the game.
 */
class Doctor(
    private val core: Core,
    private val setup: Setup,
    private val library: Library,
    private val sessionOf: suspend (Game) -> SessionRequest,
    private val gpu: suspend () -> String,
) {
    private val mutableState = MutableStateFlow(DoctorState())
    val state: StateFlow<DoctorState> = mutableState.asStateFlow()

    /** What was found belongs to the last session: it is out of date once a game starts. */
    fun leave() {
        mutableState.value = DoctorState()
    }

    suspend fun examine(game: Game, symptom: String?) = work(DoctorWork.Examining) {
        mutableState.update { DoctorState(game.id, symptom, work = it.work) }
        look(game)
    }

    /** False if something could not be installed: [Setup.states] tells why. */
    suspend fun treat(game: Game, cause: Cause, treatment: Treatment, modules: List<WindowsModule>): Boolean =
        work(DoctorWork.Installing) {
            val entries = needs(game, treatment, modules)
            for (entry in entries) if (!setup.install(entry)) return@work false
            mutableState.update { it.copy(work = DoctorWork.Treating) }
            if (treatment.files.isNotEmpty()) core.keepSaves(game.prefix, game.ownFolder)
            // Both or none: the core remembers what the library is given.
            withContext(NonCancellable) {
                change(game) { core.treat(visit(it), cause.id, treatment.key, it.player, System.currentTimeMillis()) }
            }
            look(game)
            true
        }

    suspend fun undo(game: Game, treatment: AppliedTreatment) = work(DoctorWork.Treating) {
        withContext(NonCancellable) { change(game) { core.undoTreatment(treatment.id, it.player) } }
        look(game)
    }

    suspend fun conclude(game: Game, treatment: AppliedTreatment, hasWorked: Boolean) = work(DoctorWork.Examining) {
        core.concludeTreatment(treatment.id, hasWorked, sessionOf(game))
        look(game)
    }

    /** What is left to download for [treatment]. */
    fun needs(game: Game, treatment: Treatment, modules: List<WindowsModule>): List<CatalogEntry> {
        val installed = setup.installed.value.orEmpty().map { it.kind to it.id }.toSet()
        val packages = modules.find { it.id == treatment.module }?.packagesFor(game.is32Bit).orEmpty()
        return setup.catalog.value.components.filter { entry ->
            val isNeeded = entry.id in packages || treatment.component?.let { it.kind == entry.kind && it.id == entry.id } == true
            isNeeded && (entry.kind to entry.id) !in installed
        }
    }

    private suspend fun <T> work(kind: DoctorWork, work: suspend () -> T): T = try {
        mutableState.update { it.copy(work = kind) }
        work()
    } finally {
        mutableState.update { it.copy(work = null) }
    }

    private suspend fun look(game: Game) {
        val found = core.consult(visit(current(game)))
        mutableState.update { it.copy(consultation = found) }
    }

    /** As it is now, not as it was on the screen. */
    private suspend fun current(game: Game): Game = library.games.first().find { it.id == game.id } ?: game

    private suspend fun change(game: Game, changes: suspend (Game) -> Map<String, JsonElement?>) {
        val given = changes(current(game))
        library.update(game.id) { it.changedBy(given) }
    }

    private suspend fun visit(game: Game): Visit {
        val gpu = gpu()
        val offered = setup.catalog.value.components.filter { it.isPinned && it.suits(gpu) }.groupBy({ it.kind }, { it.id })
        return Visit(sessionOf(game), game.folder, game.executable, game.is32Bit, offered, state.value.symptom)
    }
}

/** Null gives the choice back to DirectEC. */
fun Game.changedBy(values: Map<String, JsonElement?>): Game {
    val kept = player.filterKeys { it !in values }
    return copy(player = JsonObject(kept + values.mapNotNull { (key, value) -> value?.let { key to it } }))
}
