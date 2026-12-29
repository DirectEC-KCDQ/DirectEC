// SPDX-License-Identifier: GPL-3.0-only
// Copyright (c) 2026 Spetnaz971.
package io.github.spetnaz971.directec.ui

import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts.OpenMultipleDocuments
import androidx.compose.runtime.key
import androidx.compose.runtime.remember
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.text.input.rememberTextFieldState
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.produceState
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.unit.dp
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import io.github.spetnaz971.directec.core.CoreException
import io.github.spetnaz971.directec.core.Resolved
import io.github.spetnaz971.directec.core.WindowsModule
import io.github.spetnaz971.directec.core.tr
import io.github.spetnaz971.directec.data.CatalogEntry
import io.github.spetnaz971.directec.data.Game
import io.github.spetnaz971.directec.data.InstallState
import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.booleanOrNull
import kotlinx.serialization.json.jsonPrimitive

val moduleCategories: Map<String, String> get() = linkedMapOf(
    "visual-cpp" to "Visual C++",
    "direct3d" to "DirectX",
    "shaders" to tr("Compilateurs de shaders"),
    "sound" to tr("Son"),
    "video" to tr("Vidéo et médias"),
    "input" to tr("Commandes"),
    "network" to tr("Réseau"),
    "display" to tr("Texte et affichage"),
    "system" to tr("Système et scripts"),
    "games" to tr("Bibliothèques de jeux"),
)

private class Offer(
    val module: WindowsModule,
    val isOn: Boolean,
    val isNeeded: Boolean,
    val isUsed: Boolean,
    val missing: List<CatalogEntry>,
    val isNew: Boolean,
)

private fun JsonObject.texts(key: String): List<String> = (this[key] as? JsonArray)?.map { it.jsonPrimitive.content }.orEmpty()

@Composable
private fun offers(model: AppModel, game: Game, resolved: Resolved?): List<Offer>? {
    val modules by produceState<List<WindowsModule>?>(null) {
        value = try {
            model.modules()
        } catch (_: CoreException) {
            null
        }
    }
    val installed by model.setup.installed.collectAsStateWithLifecycle()
    val catalog by model.setup.catalog.collectAsStateWithLifecycle()
    val fresh by model.setup.fresh.collectAsStateWithLifecycle()
    val present = installed?.map { it.id }?.toSet() ?: return null
    val chosen = (resolved ?: return null).settings["modules"] as? JsonObject
    val needed = game.inspection.texts("needed_modules")
    val used = game.inspection.texts("redistributables")
    val loaded = game.inspection.texts("libraries").toSet()
    val local = if (game.is32Bit) emptyList() else listOf(
        WindowsModule("local-winmm-x64", "sound", "WinMM Microsoft x64",
            tr("Sélectionnez les deux DLL x64 de confiance ensemble. Désactivez ce module pour rétablir Wine."),
            listOf("local-winmm-x64"), emptyList(), listOf("winmm.dll", "winmmbase.dll")),
        WindowsModule("local-dxgi-x64", "direct3d", "DXGI Microsoft x64",
            tr("Remplace DXGI de DXVK pour ce jeu. Importez uniquement une DLL x64 de confiance."),
            listOf("local-dxgi-x64"), emptyList(), listOf("dxgi.dll")),
    )
    return (modules ?: return null).plus(local).mapNotNull { module ->
        if (!module.isIncluded && module.packagesFor(game.is32Bit).isEmpty()) return@mapNotNull null
        val absent = if (module in local) emptyList() else module.packagesFor(game.is32Bit).filter { it !in present }
        val entries = absent.mapNotNull { id -> catalog.components.find { it.id == id } }
        if (entries.size < absent.size) return@mapNotNull null
        Offer(
            module,
            chosen?.get(module.id)?.jsonPrimitive?.booleanOrNull == true,
            module.id in needed,
            used.any { name -> module.detect.any(name::startsWith) } || module.files.any(loaded::contains),
            entries,
            module.packages.any { "windows-modules/$it" in fresh },
        )
    }
}

@Composable
private fun InstallButton(model: AppModel, entries: List<CatalogEntry>, isMain: Boolean = false, onStart: () -> Unit = {}) {
    val states by model.setup.states.collectAsStateWithLifecycle()
    val current = entries.mapNotNull { states[it.id] }
    if (current.any { it.isBusy }) return
    ActionButton("${installVerb(current)} · ${readableSize(entries.sumOf { it.bytes })}", {
        onStart()
        model.install(entries)
    }, isMain = isMain)
}

@Composable
private fun Progress(model: AppModel, entries: List<CatalogEntry>) {
    val states by model.setup.states.collectAsStateWithLifecycle()
    for (entry in entries) states[entry.id]?.let { InstallProgress(entry.name, it) }
}

@Composable
fun MissingModules(model: AppModel, game: Game, resolved: Resolved) {
    val missing = offers(model, game, resolved)?.filter { it.isOn && it.missing.isNotEmpty() }
    if (missing.isNullOrEmpty()) return
    Panel(Modifier.fillMaxWidth(), tr("Module Windows à installer")) {
        val names = missing.joinToString(", ") { tr(it.module.name) }
        Text("$names : ${if (missing.any { it.isNeeded }) tr("ce jeu ne démarre pas sans.") else tr("choisi pour ce jeu, mais pas encore installé.")}")
        val entries = missing.flatMap { it.missing }.distinct()
        Progress(model, entries)
        InstallButton(model, entries, isMain = true)
    }
}

private fun Offer.isFound(search: String, category: String) =
    isFound(search, tr(module.name), tr(module.note), category, module.files.joinToString(" "))

@Composable
fun ModulesScreen(model: AppModel, id: String) {
    val games by model.library.games.collectAsStateWithLifecycle()
    val game = games.find { it.id == id } ?: return
    val offers = offers(model, game, resolvedSettings(model, game))
    val searched = rememberTextFieldState()
    val search = searched.content
    val categories = moduleCategories
    var open by rememberSaveable { mutableStateOf(listOf<String>()) }
    LazyColumn(Modifier.fillMaxSize(), contentPadding = screenPadding, verticalArrangement = Arrangement.spacedBy(16.dp)) {
        item { ScreenTitle(tr("Modules Windows"), model::back) }
        item {
            Help(tr("{0}. Les modules inclus sont toujours actifs. Les autres s'ajoutent à ce jeu seulement, depuis le site de leur éditeur et sous sa licence.", game.name))
        }
        item(key = "search") { SearchField(searched) }
        val found = offers.orEmpty().filter { it.isFound(search, categories[it.module.category].orEmpty()) }.sortedByDescending { it.isNew }
        val (used, others) = found.partition { it.isNeeded || it.isUsed }
        if (used.isNotEmpty()) {
            item(key = "used") {
                Panel(Modifier.fillMaxWidth(), tr("Utilisés par ce jeu")) {
                    val (included, added) = used.partition { it.module.isIncluded }
                    Ruled(added.sortedByDescending { it.isNeeded }) { ModuleRow(model, game, it) }
                    if (included.isNotEmpty()) {
                        if (added.isNotEmpty()) Rule()
                        Help(tr("Rien à installer pour ceux-ci :"))
                        FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
                            for (offer in included) Badge(tr(offer.module.name))
                        }
                    }
                }
            }
        }
        if (others.isNotEmpty()) {
            item(key = "others") {
                Panel(Modifier.fillMaxWidth(), if (used.isEmpty()) null else tr("Autres modules")) {
                    val sorted = categories.keys.associateWith { id -> others.filter { it.module.category == id } }
                    Ruled(sorted.filterValues { it.isNotEmpty() }.toList()) { (id, inside) ->
                        Column(Modifier.fillMaxWidth(), Arrangement.spacedBy(12.dp)) {
                            Fold(
                                categories.getValue(id), search.isNotBlank() || id in open, { open = if (it) open + id else open - id },
                                detail = inside.joinToString(", ") { tr(it.module.name) }, count = inside.size,
                            ) {
                                for (offer in inside) ModuleRow(model, game, offer)
                            }
                        }
                    }
                }
            }
        }
        if (offers != null && found.isEmpty()) item(key = "nothing") { NothingFound(search) }
    }
}

@Composable
private fun ModuleRow(model: AppModel, game: Game, offer: Offer) = Column(Modifier.fillMaxWidth(), Arrangement.spacedBy(8.dp)) {
    val module = offer.module
    if (offer.isNeeded) Badge(tr("Indispensable à ce jeu"), isWarning = offer.missing.isNotEmpty())
    if (offer.isNew) NewMark(if (offer.isOn) tr("Nouveau : utilisé au prochain lancement.") else tr("Nouveau : active-le pour l'utiliser."))
    val note = "${tr(module.note)}\n${filesOf(module)}"
    when {
        module.id in setOf("local-winmm-x64", "local-dxgi-x64") -> key(module.id) {
            var imported by remember { mutableStateOf(false) }
            val installed by produceState(false, module.id, imported) {
                value = imported || model.hasLocalModule(module)
            }
            val picker = rememberLauncherForActivityResult(OpenMultipleDocuments()) { files ->
                if (files.isNotEmpty()) model.importLocalModule(module, files) { imported = true }
            }
            if (installed) {
                SwitchRow(tr(module.name), offer.isOn, { model.useModule(game, module, it) }, note)
            } else {
                Line(tr(module.name), note) { ActionButton(tr("Importer"), { picker.launch(arrayOf("*/*")) }) }
            }
        }
        module.isIncluded -> Line(tr(module.name), note) { Badge(tr("Inclus")) }
        offer.missing.isEmpty() -> SwitchRow(tr(module.name), offer.isOn, { model.useModule(game, module, it) }, note)
        else -> {
            Line(tr(module.name), note) { InstallButton(model, offer.missing) { model.useModule(game, module, true) } }
            Progress(model, offer.missing)
        }
    }
}

private fun filesOf(module: WindowsModule): String {
    val rest = module.files.size - SHOWN_FILES
    if (rest <= 1) return module.files.joinToString(", ")
    return tr("{0} et {1} autres", module.files.take(SHOWN_FILES).joinToString(", "), rest)
}

private const val SHOWN_FILES = 4
