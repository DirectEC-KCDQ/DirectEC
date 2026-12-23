// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.
package io.github.spetnaz971.directec.ui

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.key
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

/** What Wine already does by itself, for those who look for it. */
private val included get() = listOf(
    tr("DirectX 1 à 12"), tr("DirectInput et XInput"), tr("DirectSound, DirectMusic et DirectPlay"),
    tr("DirectShow et Media Foundation"), tr("XAudio 2.8 et 2.9"), tr("D3DCompiler 46 et 47"), "GDI+", tr("WinHTTP et WinINet"),
    tr("MSXML 3, 4 et 6"), "MSPatchA",
)

/** A module, as things are for a game. */
private class Offer(
    val module: WindowsModule,
    val isOn: Boolean,
    /** Wine has nothing instead. */
    val isNeeded: Boolean,
    val isUsed: Boolean,
    /** What remains to be downloaded. */
    val missing: List<CatalogEntry>,
    /** Installed, but no game has used it yet. */
    val isNew: Boolean,
)

private fun JsonObject.texts(key: String): List<String> = (this[key] as? JsonArray)?.map { it.jsonPrimitive.content }.orEmpty()

/** Null while unknown. */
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
    return modules?.mapNotNull { module ->
        val absent = module.packagesFor(game.is32Bit).filter { it !in present }
        val entries = absent.mapNotNull { id -> catalog.components.find { it.id == id } }
        // Nothing to download it from.
        if (entries.size < absent.size) return@mapNotNull null
        Offer(
            module,
            chosen?.get(module.id)?.jsonPrimitive?.booleanOrNull == true,
            module.id in needed,
            used.any { name -> module.detect.any(name::startsWith) },
            entries,
            module.packages.any { "windows-modules/$it" in fresh },
        )
    }
}

/** Downloads what modules lack. Hidden while it works: see [Progress]. */
@Composable
private fun InstallButton(model: AppModel, entries: List<CatalogEntry>, isMain: Boolean = false, onStart: () -> Unit = {}) {
    val states by model.setup.states.collectAsStateWithLifecycle()
    val current = entries.mapNotNull { states[it.id] }
    if (current.any { it.isBusy }) return
    val verb = if (current.any { it is InstallState.Failed }) tr("Réessayer") else tr("Installer")
    ActionButton("$verb · ${readableSize(entries.sumOf { it.bytes })}", {
        onStart()
        model.install(entries)
    }, isMain = isMain)
}

@Composable
private fun Progress(model: AppModel, entries: List<CatalogEntry>) {
    val states by model.setup.states.collectAsStateWithLifecycle()
    for (entry in entries) states[entry.id]?.let { InstallProgress(entry.name, it) }
}

/** Shown before the button to play: without these, the game cannot start. */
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

/** Libraries of Microsoft for the games that do not get along with those of Wine. */
@Composable
fun ModulesScreen(model: AppModel, id: String) {
    val games by model.library.games.collectAsStateWithLifecycle()
    val game = games.find { it.id == id } ?: return
    val offers = offers(model, game, resolvedSettings(model, game))
    var search by rememberSaveable { mutableStateOf("") }
    LazyColumn(Modifier.fillMaxSize(), contentPadding = screenPadding, verticalArrangement = Arrangement.spacedBy(16.dp)) {
        item { ScreenTitle(tr("Modules Windows"), model::back) }
        item {
            Help(
                tr("{0}. Remplacent les bibliothèques de Wine par celles de Microsoft, pour ce jeu seulement. Téléchargées chez Microsoft, dont elles suivent la licence. DirectX, XAudio et XACT partagent un seul téléchargement.", game.name),
            )
        }
        item(key = "search") { SearchField(search) { search = it } }
        val found = offers.orEmpty().filter { isFound(search, tr(it.module.name), tr(it.module.note)) }
        val (used, others) = found.sortedByDescending { it.isNew }.partition { it.isNeeded || it.isUsed }
        val present = included.filter { isFound(search, it) }
        if (used.isNotEmpty()) item(key = "used") { Modules(model, game, tr("Utilisés par ce jeu"), used) }
        if (others.isNotEmpty()) item(key = "others") { Modules(model, game, tr("Autres modules"), others) }
        if (offers != null && found.isEmpty() && present.isEmpty()) item(key = "nothing") { NothingFound(search) }
        if (offers != null && present.isNotEmpty()) {
            item(key = "included") {
                Panel(Modifier.fillMaxWidth(), tr("Déjà inclus")) {
                    Help(tr("Rien à installer pour ceux-ci :"))
                    FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
                        for (name in present) Badge(name)
                    }
                }
            }
        }
    }
}

@Composable
private fun Modules(model: AppModel, game: Game, title: String, offers: List<Offer>) {
    Panel(Modifier.fillMaxWidth(), title) {
        for (offer in offers) key(offer.module.id) {
            val module = offer.module
            Column(Modifier.fillMaxWidth(), Arrangement.spacedBy(8.dp)) {
                if (offer.isNeeded) Badge(tr("Indispensable à ce jeu"), isWarning = offer.missing.isNotEmpty())
                if (offer.isNew) {
                    NewMark(if (offer.isOn) tr("Nouveau : utilisé au prochain lancement.") else tr("Nouveau : active-le pour l'utiliser."))
                }
                if (offer.missing.isEmpty()) {
                    SwitchRow(tr(module.name), offer.isOn, { model.useModule(game, module, it) }, tr(module.note))
                } else {
                    Line(tr(module.name), tr(module.note)) {
                        InstallButton(model, offer.missing) { model.useModule(game, module, true) }
                    }
                    Progress(model, offer.missing)
                }
            }
        }
    }
}
