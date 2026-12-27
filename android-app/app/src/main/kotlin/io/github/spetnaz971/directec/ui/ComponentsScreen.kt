// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.
package io.github.spetnaz971.directec.ui

import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts.OpenDocument
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.text.input.rememberTextFieldState
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.produceState
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.unit.dp
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import io.github.spetnaz971.directec.R
import io.github.spetnaz971.directec.core.Component
import io.github.spetnaz971.directec.core.CoreException
import io.github.spetnaz971.directec.core.Hardware
import io.github.spetnaz971.directec.core.WindowsModule
import io.github.spetnaz971.directec.core.tr
import io.github.spetnaz971.directec.data.AdrenoTarget
import io.github.spetnaz971.directec.data.CatalogEntry
import io.github.spetnaz971.directec.data.ChipTarget
import io.github.spetnaz971.directec.data.DriverTarget
import io.github.spetnaz971.directec.data.Game
import io.github.spetnaz971.directec.data.InstallState
import io.github.spetnaz971.directec.data.buildTraits
import io.github.spetnaz971.directec.data.componentKinds
import io.github.spetnaz971.directec.data.describeTraits
import io.github.spetnaz971.directec.data.target
import io.github.spetnaz971.directec.data.titleOf
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.booleanOrNull
import kotlinx.serialization.json.contentOrNull

val InstallState?.isBusy: Boolean get() = this is InstallState.Downloading || this is InstallState.Installing

fun installVerb(states: List<InstallState?>, first: String = tr("Installer")): String =
    if (states.any { it is InstallState.Failed }) tr("Réessayer") else first

@Composable
fun InstallProgress(name: String, state: InstallState) {
    Column(Modifier.fillMaxWidth(), Arrangement.spacedBy(4.dp)) {
        when (state) {
            is InstallState.Downloading -> {
                Text(tr("{0} : {1} sur {2}", tr(name), readableSize(state.bytes), readableSize(state.total)))
                ProgressLine(state.bytes.toFloat() / state.total)
            }
            InstallState.Installing -> {
                Text(tr("{0} : installation…", tr(name)))
                ProgressLine(null)
            }
            is InstallState.Failed -> Text("$name : ${state.message}", color = MaterialTheme.colorScheme.error)
        }
    }
}

@Composable
fun ComponentsScreen(model: AppModel) {
    val installed by model.setup.installed.collectAsStateWithLifecycle()
    val states by model.setup.states.collectAsStateWithLifecycle()
    val hardware by model.hardware.collectAsStateWithLifecycle()
    val missing = missingComponents(model)
    LaunchedEffect(Unit) { model.refreshCatalog() }
    val picker = rememberLauncherForActivityResult(OpenDocument()) { it?.let(model::importComponent) }
    var removed by remember { mutableStateOf<Component?>(null) }
    val published by model.setup.catalog.collectAsStateWithLifecycle()
    val catalog = published.components.filter { entry ->
        hardware?.let { entry.suits(it.gpu) } == true && installed?.none { it.id == entry.id } == true &&
            missing?.none { it.entry?.id == entry.id } == true
    }
    val fresh by model.setup.fresh.collectAsStateWithLifecycle()
    val games by model.library.games.collectAsStateWithLifecycle()
    val gpu = hardware?.gpu.orEmpty()
    val targetOf = { id: String -> published.components.find { it.id == id }?.target ?: AdrenoTarget.named(id) }
    val placeOf = { target: DriverTarget? -> target?.placeFor(gpu) ?: Int.MAX_VALUE }
    val modules by produceState(emptyList<WindowsModule>()) {
        value = try {
            model.modules()
        } catch (_: CoreException) {
            emptyList()
        }
    }
    var open by rememberSaveable { mutableStateOf(listOf<String>()) }
    val searched = rememberTextFieldState()
    val search = searched.content
    val known = published.components.map { it.id }

    LazyColumn(Modifier.fillMaxSize(), contentPadding = screenPadding, verticalArrangement = Arrangement.spacedBy(12.dp)) {
        item {
            ScreenTitle(tr("Composants"), onBack = null) {
                ActionButton(tr("Importer"), { picker.launch(arrayOf("*/*")) }, Modifier.tip(Tip.Components), icon = R.drawable.ic_add)
            }
            Help(tr("Fichiers acceptés : .zip, .wcp, .7z ou .tar pour tous les composants, .so pour un pilote graphique."))
        }
        if (!missing.isNullOrEmpty()) item { SetupPanel(model, missing) }
        item(key = "search") { SearchField(searched) }
        items(states.entries.filter { it.key !in known }, key = { "file-${it.key}" }) { (name, state) ->
            Panel(Modifier.fillMaxWidth()) {
                InstallProgress(name, state)
                if (state is InstallState.Failed) ActionButton(tr("Fermer"), { model.setup.dismiss(name) })
            }
        }
        val kinds = componentKinds.toList().sortedByDescending { (kind, _) -> fresh.any { it.startsWith("$kind/") } }
        var isEmpty = true
        for ((kind, title) in kinds) {
            val users = modules.takeIf { kind == "windows-modules" }.orEmpty()
            fun files(id: String) = users.filter { id in it.packages }.joinToString(" ") { it.files.joinToString(" ") }
            val components = installed?.filter { it.kind == kind && isFound(search, title, published.titleOf(it), describeTraits(it.traits), targetOf(it.id)?.label.takeIf { kind == DRIVERS }, files(it.id)) }.orEmpty()
                .sortedWith(compareByDescending<Component> { it.key in fresh }.thenBy { if (kind == DRIVERS) placeOf(targetOf(it.id)) else 0 })
            val available = catalog.filter { it.kind == kind && isFound(search, title, tr(it.name), describeTraits(it.traits), it.note?.let(::tr), it.target?.label.orEmpty() + files(it.id)) }
                .sortedBy { if (kind == DRIVERS) placeOf(it.target) else 0 }
            val foreign = published.components.takeIf { kind == DRIVERS && (AdrenoTarget.modelOf(gpu) != null || ChipTarget.isKnown(gpu)) }.orEmpty()
                .filter { it.kind == kind && !it.suits(gpu) && installed?.none { one -> one.id == it.id } == true }
                .filter { isFound(search, title, tr(it.name), it.target?.label, it.note?.let(::tr), "") }
            val isBuiltIn = kind == "upscaler" && isFound(search, title, "Opti'FrameGen", "SGSR 2", null, "")
            if (components.isEmpty() && available.isEmpty() && foreign.isEmpty() && !isBuiltIn) continue
            isEmpty = false
            val rows = @Composable { present: List<Component>, others: List<CatalogEntry> ->
                Ruled(present) { component ->
                    if (component.key in fresh) NewMark(nextStep(component, usersOf(component, games, modules)))
                    InstalledRow(published.titleOf(component), component, kind != "runtime-libs", mark(targetOf(component.id).takeIf { kind == DRIVERS }, gpu)) {
                        removed = component
                    }
                }
                if (present.isNotEmpty() && others.isNotEmpty()) Rule()
                Ruled(others) { AvailableRow(model, it, states[it.id], mark(it.target, gpu)) }
            }
            item(key = kind) {
                Panel(Modifier.fillMaxWidth(), title) {
                    if (kind == DRIVERS) hardware?.let { Detected(it) }
                    if (users.isEmpty()) {
                        if (isBuiltIn) {
                            Line("Opti'FrameGen", tr("SGSR 2 compris. Fonctionne avec DXVK et VKD3D-Proton Direct'EC.")) { Badge(tr("Intégré")) }
                            if (components.isNotEmpty() || available.isNotEmpty()) Rule()
                        }
                        rows(components, available)
                        val (siblings, strangers) = foreign.partition { it.target is AdrenoTarget && AdrenoTarget.modelOf(gpu) != null }
                        for ((group, name) in listOf(siblings to tr("Pour d'autres Adreno"), strangers to tr("Pour d'autres puces graphiques"))) {
                            if (group.isEmpty()) continue
                            if (components.isNotEmpty() || available.isNotEmpty() || group !== siblings && siblings.isNotEmpty()) Rule()
                            val fold = "$kind $name"
                            val isShown = search.isNotBlank() || fold in open || group.any { states[it.id] != null }
                            Fold(
                                name, isShown, { open = if (it) open + fold else open - fold },
                                detail = tr("Prévus pour un autre SoC que le tien."), count = group.size,
                            ) { rows(emptyList(), group) }
                        }
                        val traits = components.flatMap { it.traits } + available.flatMap { it.traits }
                        Legend(buildTraits(traits).map { it.explanation })
                        return@Panel
                    }
                    fun category(id: String) = users.find { id in it.packages }?.category ?: OTHERS
                    val sorted = (moduleCategories + (OTHERS to tr("Autres"))).mapNotNull { (id, name) ->
                        val present = components.filter { category(it.id) == id }
                        val others = available.filter { category(it.id) == id }
                        if (present.isEmpty() && others.isEmpty()) null else Triple(id to name, present, others)
                    }
                    Ruled(sorted) { (category, present, others) ->
                        val (id, name) = category
                        val names = present.map(published::titleOf) + others.map { tr(it.name) }
                        val isShown = search.isNotBlank() || id in open || present.any { it.key in fresh } || others.any { states[it.id] != null }
                        Column(Modifier.fillMaxWidth(), Arrangement.spacedBy(12.dp)) {
                            Fold(
                                name, isShown, { open = if (it) open + id else open - id },
                                detail = names.joinToString(", "), count = names.size,
                            ) { rows(present, others) }
                        }
                    }
                }
            }
        }
        if (isEmpty && installed != null && search.isNotBlank()) item(key = "nothing") { NothingFound(search) }
    }

    removed?.let { component ->
        Window(
            onDismissRequest = { removed = null },
            title = { Text(tr("Supprimer {0} ?", published.titleOf(component))) },
            text = { Text(tr("Les jeux concernés devront utiliser une autre version.")) },
            confirmButton = {
                ActionButton(tr("Supprimer"), {
                    model.remove(component)
                    removed = null
                }, isMain = true)
            },
            dismissButton = { ActionButton(tr("Annuler"), { removed = null }) },
        )
    }
}

fun usersOf(component: Component, games: List<Game>, modules: List<WindowsModule>): List<Game> {
    if (component.kind != "windows-modules") {
        if (component.kind == "upscaler") {
            return games.filter { (it.player["dlss"] as? JsonPrimitive)?.contentOrNull in listOf("fsr31", "fsr4") }
        }
        val setting = component.kind.replace('-', '_')
        return games.filter { (it.player[setting] as? JsonPrimitive)?.contentOrNull == component.id }
    }
    val names = modules.filter { component.id in it.packages }.map { it.id }
    return games.filter { game ->
        val chosen = game.player["modules"] as? JsonObject
        names.any { (chosen?.get(it) as? JsonPrimitive)?.booleanOrNull == true }
    }
}

private fun nextStep(component: Component, users: List<Game>): String = when {
    users.isNotEmpty() -> tr("Nouveau : utilisé au prochain lancement de {0}.", users.joinToString(", ") { it.name })
    component.kind == "windows-modules" -> tr("Nouveau : active-le dans « Moteur PC », « Modules Windows ».")
    component.imported -> tr("Nouveau : choisis-le dans « Moteur PC » pour l'utiliser.")
    else -> tr("Nouveau : pas encore utilisé.")
}

private const val OTHERS = "others"
private const val DRIVERS = "gpu-driver"

@Composable
private fun Detected(hardware: Hardware) {
    val names = listOfNotNull(hardware.gpu.replace(" (TM)", ""), chipName(hardware.soc)).filter { it.isNotBlank() }
    if (names.isNotEmpty()) Help(tr("{0} détecté", names.joinToString("  ·  ")))
}

private fun mark(target: DriverTarget?, gpu: String): (@Composable () -> Unit)? = target?.let {
    { Badge(it.labelFor(gpu), isSoft = !it.fits(gpu)) }
}

@Composable
private fun AvailableRow(model: AppModel, entry: CatalogEntry, state: InstallState?, mark: (@Composable () -> Unit)?) {
    val about = tr("{0} · licence {1}", readableSize(entry.bytes), entry.license)
    Line(tr(entry.name), listOfNotNull(about, describeTraits(entry.traits)).joinToString(" · "), mark) {
        if (!state.isBusy) ActionButton(installVerb(listOf(state)), { model.install(listOf(entry)) })
    }
    entry.note?.let { Help(tr(it)) }
    state?.let { InstallProgress(entry.name, it) }
}

@Composable
private fun InstalledRow(title: String, component: Component, canRemove: Boolean, mark: (@Composable () -> Unit)?, onRemove: () -> Unit) {
    val origin = if (component.imported) tr("importé") else tr("installé")
    val facts = listOfNotNull(origin, readableSize(component.unpackedBytes), describeTraits(component.traits))
    Line(title, facts.joinToString(" · "), mark) {
        if (canRemove) IconAction(R.drawable.ic_delete, tr("Supprimer {0}", title), onRemove)
    }
}

@Composable
fun Line(title: String, detail: String, mark: (@Composable () -> Unit)? = null, action: @Composable () -> Unit) {
    Row(Modifier.fillMaxWidth(), Arrangement.spacedBy(12.dp), Alignment.CenterVertically) {
        Column(Modifier.weight(1f)) {
            Text(title, style = MaterialTheme.typography.titleMedium)
            if (mark == null) {
                Help(detail)
            } else {
                FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp), itemVerticalAlignment = Alignment.CenterVertically) {
                    Help(detail)
                    mark()
                }
            }
        }
        action()
    }
}
