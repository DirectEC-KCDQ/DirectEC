// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.
package io.github.spetnaz971.directec.session

import android.os.SystemClock
import androidx.compose.foundation.focusable
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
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
import androidx.compose.ui.focus.onFocusChanged
import androidx.compose.ui.graphics.Color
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
import io.github.spetnaz971.directec.ui.Help
import io.github.spetnaz971.directec.ui.readableSize
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch

private const val PERIOD_MS = 1_500L

private const val MOST_THREADS = 30

private class Loaded<T>(val items: List<T>, val loads: Map<Int, Double>, val isRead: Boolean)

@Composable
private fun <T> watch(vararg keys: Any?, id: (T) -> Int, used: (T) -> Long, read: suspend () -> List<T>): Loaded<T>? {
    val state by produceState<Loaded<T>?>(null, *keys) {
        val meter = LoadMeter(Runtime.getRuntime().availableProcessors())
        while (true) {
            var isRead = true
            val items = try {
                read()
            } catch (_: CoreException) {
                isRead = false
                emptyList()
            }
            value = Loaded(items, meter.update(SystemClock.elapsedRealtime(), items.associate { id(it) to used(it) }), isRead)
            delay(PERIOD_MS)
        }
    }
    return state
}

private fun percent(load: Double?): String? = load?.let { tr("{0} %", "%.0f".format(Texts.locale, it)) }

private fun join(vararg parts: String?): String = parts.filterNotNull().joinToString("  ·  ")

@Composable
internal fun TasksPage(source: TaskSource, layout: SidebarLayout) {
    val known = watch(source, id = Task::id, used = Task::cpuMs) { source.list() } ?: return Text(tr("Lecture en cours…"))
    val summary = join(
        tr(known.items.size, "{0} programme|{0} programmes"),
        readableSize(known.items.sumOf { it.memory + it.swapped }),
        percent(known.loads.values.sum().takeIf { known.loads.isNotEmpty() }),
    )
    LaunchedEffect(summary) { layout.heading = summary }
    StepRow(tr("Trier"), TaskOrder.entries.map { it to it.label }, layout.order) { layout.order = it }
    for (task in layout.order.sort(known.items.filter { layout.showsSystem || !it.isSystem }, known.loads)) key(task.id) {
        GoRow(layout, Spot(Part.Program, "${task.id}", task.name), facts(task, known.loads[task.id]))
    }
    SwitchCard(tr("Afficher ceux de Windows"), layout.showsSystem, { layout.showsSystem = it })
}

private fun facts(task: Task, load: Double?) =
    join(tr(task.threads, "{0} thread|{0} threads"), readableSize(task.memory + task.swapped), percent(load))

@Composable
internal fun ProgramPage(source: TaskSource, id: Int, layout: SidebarLayout) {
    var refresh by remember { mutableIntStateOf(0) }
    var problem by remember { mutableStateOf<String?>(null) }
    var isEnding by remember { mutableStateOf(false) }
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
    var shown by remember { mutableStateOf<Loaded<Task>?>(null) }
    LaunchedEffect(all) {
        if (all == null || !all.isRead) return@LaunchedEffect
        shown = all
        if (all.items.none { it.id == id }) layout.back()
    }
    val known = shown ?: return
    val task = known.items.find { it.id == id } ?: return
    LoadedRow("PID ${task.id}", facts(task, known.loads[task.id]))
    if (task.swapped > 0) Help(tr("Dont {0} compressés ou déplacés par Android.", readableSize(task.swapped)), Modifier.padding(horizontal = 4.dp))
    problem?.let { Text(it, color = MaterialTheme.colorScheme.error) }
    Heading(tr("Priorité"))
    Segments(TaskPriority.entries.map { it to it.label }, TaskPriority.of(task.nice), { priority ->
        act(tr("Android a refusé cette priorité.")) { source.setPriority(task.id, priority) }
    })
    if (isEnding) {
        Text(
            if (task.isSystem) {
                tr("Arrêter {0} ? Windows utilise ce processus : le jeu peut se fermer.", task.name)
            } else {
                tr("Arrêter {0} ? Les données non enregistrées seront perdues.", task.name)
            },
        )
    }
    Pair {
        val half = Modifier.weight(1f).heightIn(min = TARGET)
        if (isEnding) {
            ActionButton(tr("Annuler"), { isEnding = false }, half)
            ActionButton(tr("Arrêter"), { act(tr("Ce programme n'a pas pu être arrêté.")) { source.end(task.id) } }, half, isHarmful = true)
        } else {
            val spot = Spot(Part.Threads, "${task.id}")
            ActionButton(tr("Voir les threads"), { layout.open(spot) }, half.leadsTo(layout, spot), isTight = true)
            if (task.canEnd) ActionButton(tr("Arrêter"), { isEnding = true }, half, isHarmful = true)
        }
    }
}

@Composable
internal fun ThreadsPage(source: TaskSource, task: Int, layout: SidebarLayout) {
    val known = watch(source, task, id = TaskThread::id, used = TaskThread::cpuMs) { source.threads(task) } ?: return Text(tr("Lecture en cours…"))
    val busiest = known.items.sortedWith(compareByDescending<TaskThread> { known.loads[it.id] ?: 0.0 }.thenByDescending { it.cpuMs })
    Help(tr("Touche un thread pour voir sa pile."), Modifier.padding(horizontal = 4.dp))
    for (thread in busiest.take(MOST_THREADS)) key(thread.id) {
        val facts = join("TID ${thread.id}", describe(thread.activity), percent(known.loads[thread.id]), tr("priorité {0}", -thread.nice))
        GoRow(layout, Spot(Part.Stack, "$task/${thread.id}", thread.name), facts)
    }
    if (busiest.size > MOST_THREADS) Help(tr("Les {0} plus actifs sur {1}.", MOST_THREADS, busiest.size), Modifier.padding(horizontal = 4.dp))
}

private fun describe(activity: TaskActivity): String = when (activity) {
    TaskActivity.Running -> tr("actif")
    TaskActivity.Waiting -> tr("en attente")
    TaskActivity.Blocked -> tr("bloqué par le système")
    TaskActivity.Stopped -> tr("suspendu")
    TaskActivity.Ended -> tr("terminé")
}

@Composable
internal fun StackPage(source: TaskSource, task: Int, thread: Int) {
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
        Help(tr("Pile : {0} utilisés, fonction en cours en premier.", readableSize(it.used)))
        for (frame in it.frames) {
            var isRead by remember { mutableStateOf(false) }
            Text(
                "${frame.module ?: tr("code créé en mémoire")} + ${frame.offset}",
                Modifier.fillMaxWidth().onFocusChanged { state -> isRead = state.isFocused }.focusable(),
                color = if (isRead) MaterialTheme.colorScheme.primary else Color.Unspecified,
                style = MaterialTheme.typography.bodySmall,
                fontFamily = FontFamily.Monospace,
            )
        }
    }
    ActionButton(tr("Relire"), { refresh++ }, Modifier.fillMaxWidth().heightIn(min = TARGET))
}
