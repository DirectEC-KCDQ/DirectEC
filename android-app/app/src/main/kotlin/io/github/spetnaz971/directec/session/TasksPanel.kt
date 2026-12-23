// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.
package io.github.spetnaz971.directec.session

import android.os.SystemClock
import androidx.compose.foundation.clickable
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.key
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.produceState
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.unit.dp
import io.github.spetnaz971.directec.core.CoreException
import io.github.spetnaz971.directec.core.Task
import io.github.spetnaz971.directec.core.TaskActivity
import io.github.spetnaz971.directec.core.TaskStack
import io.github.spetnaz971.directec.core.TaskThread
import io.github.spetnaz971.directec.core.Texts
import io.github.spetnaz971.directec.core.tr
import io.github.spetnaz971.directec.data.LoadMeter
import io.github.spetnaz971.directec.data.TaskOrder
import io.github.spetnaz971.directec.data.TaskPriority
import io.github.spetnaz971.directec.data.TaskSource
import io.github.spetnaz971.directec.ui.ActionButton
import io.github.spetnaz971.directec.ui.Choice
import io.github.spetnaz971.directec.ui.Help
import io.github.spetnaz971.directec.ui.SwitchRow
import io.github.spetnaz971.directec.ui.focusFrame
import io.github.spetnaz971.directec.ui.readableSize
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch

private const val PERIOD_MS = 1_500L

/** Games have a hundred of them, most of which sleep. */
private const val MOST_THREADS = 30

private class Loaded<T>(val items: List<T>, val loads: Map<Int, Double>)

/** Read again as long as it is shown. Null until the first time. */
@Composable
private fun <T> watch(vararg keys: Any?, id: (T) -> Int, used: (T) -> Long, read: suspend () -> List<T>): Loaded<T>? {
    val state by produceState<Loaded<T>?>(null, *keys) {
        val meter = LoadMeter(Runtime.getRuntime().availableProcessors())
        while (true) {
            // A program may end while it is looked at.
            val items = try {
                read()
            } catch (_: CoreException) {
                emptyList()
            }
            value = Loaded(items, meter.update(SystemClock.elapsedRealtime(), items.associate { id(it) to used(it) }))
            delay(PERIOD_MS)
        }
    }
    return state
}

private fun percent(load: Double?): String? = load?.let { tr("{0} %", "%.0f".format(Texts.locale, it)) }

private fun join(vararg parts: String?): String = parts.filterNotNull().joinToString("  ·  ")

/** Programs of the game, and those of Windows if the player wants them. */
@Composable
internal fun ColumnScope.TasksPanel(source: TaskSource, resume: () -> Unit) {
    var order by remember { mutableStateOf(TaskOrder.Processor) }
    var showsSystem by remember { mutableStateOf(false) }
    var chosen by remember { mutableStateOf<Int?>(null) }
    var refresh by remember { mutableIntStateOf(0) }
    var problem by remember { mutableStateOf<String?>(null) }
    val scope = rememberCoroutineScope()
    val act: (String, suspend () -> Unit) -> Unit = { failure, action ->
        scope.launch {
            problem = try {
                action()
                null
            } catch (_: CoreException) {
                failure
            }
            refresh++
        }
    }
    val all = watch(source, refresh, id = Task::id, used = Task::cpuMs) { source.list() }
    // The figures stay while the list is read again after an action.
    var shown by remember { mutableStateOf<Loaded<Task>?>(null) }
    LaunchedEffect(all) { if (all != null) shown = all }
    val known = shown
    if (known == null) {
        Text(tr("Lecture en cours…"))
        return
    }
    val total = known.items.sumOf { it.memory + it.swapped }
    Text(
        join(
            tr(known.items.size, "{0} programme|{0} programmes"),
            readableSize(total),
            percent(known.loads.values.sum().takeIf { known.loads.isNotEmpty() }),
        ),
        style = MaterialTheme.typography.titleMedium,
    )
    Choice(TaskOrder.entries.map { it to it.label }, order, { order = it })
    SwitchRow(tr("Afficher ceux de Windows"), showsSystem, { showsSystem = it })
    problem?.let { Text(it, color = MaterialTheme.colorScheme.error) }
    for (task in order.sort(known.items.filter { showsSystem || !it.isSystem }, known.loads)) key(task.id) {
        val facts = join(
            "PID ${task.id}",
            tr(task.threads, "{0} thread|{0} threads"),
            readableSize(task.memory + task.swapped),
            percent(known.loads[task.id]),
        )
        Line(task.name, facts, task.id == chosen, { chosen = task.id.takeIf { it != chosen } }) {
            TaskDetails(source, task, act)
        }
    }
    ActionButton(
        tr("Gestionnaire des tâches de Windows"),
        {
            act(tr("Windows n'a pas pu l'ouvrir.")) {
                source.openWindowsManager()
                resume()
            }
        },
    )
    Help(tr("Il s'ouvre par-dessus le jeu. Windows donne ses propres PID : ils sont différents de ceux d'Android affichés ici."))
}

/** Unfolds what is known of it. */
@Composable
private fun Line(name: String, facts: String, isOpen: Boolean, toggle: () -> Unit, content: @Composable ColumnScope.() -> Unit) {
    val source = remember { MutableInteractionSource() }
    Column(verticalArrangement = Arrangement.spacedBy(10.dp)) {
        Column(
            Modifier.fillMaxWidth().focusFrame(source, MaterialTheme.shapes.small, growth = 1f)
                .clickable(source, null, onClick = toggle).padding(vertical = 6.dp),
        ) {
            Text(
                name, style = MaterialTheme.typography.titleMedium,
                color = if (isOpen) MaterialTheme.colorScheme.primary else MaterialTheme.colorScheme.onSurface,
            )
            Help(facts)
        }
        if (isOpen) Column(Modifier.padding(start = 12.dp), Arrangement.spacedBy(10.dp), content = content)
    }
}

@Composable
private fun TaskDetails(source: TaskSource, task: Task, act: (String, suspend () -> Unit) -> Unit) {
    var isEnding by remember { mutableStateOf(false) }
    var showsThreads by remember { mutableStateOf(false) }
    if (task.swapped > 0) Help(tr("Dont {0} compressés ou déplacés par Android.", readableSize(task.swapped)))
    Text(tr("Priorité"), style = MaterialTheme.typography.titleMedium)
    Choice(TaskPriority.entries.map { it to it.label }, TaskPriority.of(task.nice), { priority ->
        act(tr("Android a refusé cette priorité.")) { source.setPriority(task.id, priority) }
    })
    if (isEnding) {
        Text(
            if (task.isSystem) {
                tr("Arrêter {0} ? Windows en a besoin : le jeu peut se fermer.", task.name)
            } else {
                tr("Arrêter {0} ? Ce qu'il n'a pas sauvegardé sera perdu.", task.name)
            },
        )
    }
    FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
        if (isEnding) {
            ActionButton(tr("Annuler"), { isEnding = false })
            ActionButton(tr("Arrêter"), { act(tr("Ce programme n'a pas pu être arrêté.")) { source.end(task.id) } }, isMain = true)
        } else {
            ActionButton(if (showsThreads) tr("Masquer les threads") else tr("Voir les threads"), { showsThreads = !showsThreads })
            if (task.canEnd) ActionButton(tr("Arrêter"), { isEnding = true })
        }
    }
    if (showsThreads) Threads(source, task)
}

@Composable
private fun Threads(source: TaskSource, task: Task) {
    val known = watch(source, task.id, id = TaskThread::id, used = TaskThread::cpuMs) { source.threads(task.id) } ?: return
    var chosen by remember { mutableStateOf<Int?>(null) }
    val busiest = known.items.sortedWith(compareByDescending<TaskThread> { known.loads[it.id] ?: 0.0 }.thenByDescending { it.cpuMs })
    Help(tr("Touche un thread pour voir sa pile."))
    for (thread in busiest.take(MOST_THREADS)) key(thread.id) {
        val facts = join("TID ${thread.id}", describe(thread.activity), percent(known.loads[thread.id]), tr("priorité {0}", -thread.nice))
        Line(thread.name, facts, thread.id == chosen, { chosen = thread.id.takeIf { it != chosen } }) {
            StackOf(source, task.id, thread.id)
        }
    }
    if (busiest.size > MOST_THREADS) Help(tr("Les {0} plus actifs sur {1}.", MOST_THREADS, busiest.size))
}

private fun describe(activity: TaskActivity): String = when (activity) {
    TaskActivity.Running -> tr("actif")
    TaskActivity.Waiting -> tr("en attente")
    TaskActivity.Blocked -> tr("bloqué par le système")
    TaskActivity.Stopped -> tr("suspendu")
    TaskActivity.Ended -> tr("terminé")
}

/** Read once: a thread changes far faster than anyone reads. */
@Composable
private fun StackOf(source: TaskSource, task: Int, thread: Int) {
    var refresh by remember { mutableIntStateOf(0) }
    val stack by produceState<Result<TaskStack>?>(null, refresh) {
        value = try {
            Result.success(source.stack(task, thread))
        } catch (error: CoreException) {
            Result.failure(error)
        }
    }
    val known = stack ?: return
    known.onFailure { Text(tr("Android refuse de montrer cette pile.")) }
    known.onSuccess {
        Help(tr("Pile : {0} utilisés, la fonction en cours d'abord.", readableSize(it.used)))
        for (frame in it.frames) {
            Text(
                "${frame.module ?: tr("code créé en mémoire")} + ${frame.offset}",
                style = MaterialTheme.typography.bodySmall,
                fontFamily = FontFamily.Monospace,
            )
        }
    }
    ActionButton(tr("Relire"), { refresh++ })
}
