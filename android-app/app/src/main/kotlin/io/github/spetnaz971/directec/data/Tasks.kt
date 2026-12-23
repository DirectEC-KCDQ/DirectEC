// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.
package io.github.spetnaz971.directec.data

import io.github.spetnaz971.directec.core.Task
import io.github.spetnaz971.directec.core.TaskStack
import io.github.spetnaz971.directec.core.TaskThread
import io.github.spetnaz971.directec.core.tr
import kotlinx.serialization.SerialName
import kotlinx.serialization.Serializable

/** The names are those of the core. */
@Serializable
enum class TaskPriority(private val french: String) {
    @SerialName("low")
    Low("Basse"),

    @SerialName("normal")
    Normal("Normale"),

    @SerialName("high")
    High("Haute"),
    ;

    val label: String get() = tr(french)

    companion object {
        /** [nice] goes from -20, the first served, to 19. */
        fun of(nice: Int): TaskPriority = when {
            nice < 0 -> High
            nice > 0 -> Low
            else -> Normal
        }
    }
}

enum class TaskOrder(private val french: String) {
    Processor("Processeur"),
    Memory("Mémoire"),
    Priority("Priorité"),
    Name("Nom"),
    ;

    val label: String get() = tr(french)

    /** The most demanding first. */
    fun sort(tasks: List<Task>, loads: Map<Int, Double>): List<Task> {
        val byLoad = compareByDescending<Task> { loads[it.id] ?: 0.0 }.thenBy { it.id }
        return when (this) {
            Processor -> tasks.sortedWith(byLoad)
            Memory -> tasks.sortedByDescending { it.memory + it.swapped }
            Priority -> tasks.sortedWith(compareBy<Task> { it.nice }.then(byLoad))
            Name -> tasks.sortedWith(compareBy(String.CASE_INSENSITIVE_ORDER, Task::name))
        }
    }
}

/** Share of the whole processor, in percent, from the time each used since the last look. */
class LoadMeter(private val processors: Int) {
    private var last = emptyMap<Int, Long>()
    private var lastTime = 0L

    /** [used] and [time] are in milliseconds. */
    fun update(time: Long, used: Map<Int, Long>): Map<Int, Double> {
        val elapsed = (time - lastTime) * processors
        val loads = if (last.isEmpty() || elapsed <= 0) {
            emptyMap()
        } else {
            used.mapNotNull { (id, now) ->
                last[id]?.let { before -> id to ((now - before) * 100.0 / elapsed).coerceIn(0.0, 100.0) }
            }.toMap()
        }
        last = used
        lastTime = time
        return loads
    }
}

/** The programs of the session, and what can be done to them. */
interface TaskSource {
    suspend fun list(): List<Task>

    suspend fun threads(id: Int): List<TaskThread>

    suspend fun stack(id: Int, thread: Int): TaskStack

    suspend fun end(id: Int)

    suspend fun setPriority(id: Int, priority: TaskPriority)

    /** The task manager of Windows, in the game. */
    suspend fun openWindowsManager()
}
