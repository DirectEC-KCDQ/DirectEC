// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.
package io.github.spetnaz971.directec.ui

import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts.CreateDocument
import androidx.activity.result.contract.ActivityResultContracts.OpenDocument
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.produceState
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.unit.dp
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import io.github.spetnaz971.directec.core.CoreException
import io.github.spetnaz971.directec.core.SaveCopy
import io.github.spetnaz971.directec.core.tr
import io.github.spetnaz971.directec.data.Game
import java.time.Instant

private fun reasonOf(copy: SaveCopy): String = when (copy.reason) {
    "session" -> tr("Après une partie")
    "before-restore" -> tr("Avant un retour en arrière")
    "imported" -> tr("Importée")
    else -> copy.reason
}

private fun date(milliseconds: Long) = readableDate(Instant.ofEpochMilli(milliseconds))

/** The copies made after each session, and how to go back to one. */
/** Games of a store share their environment, and so their copies. */
private fun sharedName(game: Game): String? = when {
    game.isFromSteam -> tr("Jeux de Steam")
    game.epic != null -> tr("Jeux d'Epic Games")
    else -> null
}

@Composable
fun SavesScreen(model: AppModel, id: String) {
    val games by model.library.games.collectAsStateWithLifecycle()
    val game = games.find { it.id == id } ?: return
    var refresh by remember { mutableIntStateOf(0) }
    var chosen by remember { mutableStateOf<SaveCopy?>(null) }
    var exported by remember { mutableStateOf<SaveCopy?>(null) }
    var answer by remember { mutableStateOf<String?>(null) }
    val copies by produceState<List<SaveCopy>?>(null, refresh) {
        value = try {
            model.saves(game)
        } catch (_: CoreException) {
            emptyList()
        }
    }
    val export = rememberLauncherForActivityResult(CreateDocument("application/zip")) { target ->
        exported?.let { copy -> if (target != null) model.exportSaves(game, copy, target) }
        exported = null
    }
    val import = rememberLauncherForActivityResult(OpenDocument()) {
        if (it != null) model.importSaves(game, it).invokeOnCompletion { refresh++ }
    }
    LazyColumn(Modifier.fillMaxSize(), contentPadding = screenPadding, verticalArrangement = Arrangement.spacedBy(16.dp)) {
        item { ScreenTitle(tr("Sauvegardes"), model::back) }
        item {
            Panel(Modifier.fillMaxWidth(), sharedName(game) ?: game.name) {
                Text(tr("DirectEC copie les sauvegardes après chaque partie, et garde les douze derniers états différents."))
                if (game.isFromSteam) Help(tr("Steam envoie déjà les siennes dans son cloud. Ces copies concernent tous les jeux de Steam à la fois."))
                if (game.epic != null) Help(tr("Epic Games envoie celles de certains jeux dans son cloud. Ces copies concernent tous ses jeux à la fois."))
                FlowRow(horizontalArrangement = Arrangement.spacedBy(12.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
                    ActionButton(tr("Copier maintenant"), {
                        model.keepSaves(game) {
                            answer = if (it) tr("Copie faite.") else tr("Rien de nouveau à copier.")
                            refresh++
                        }
                    }, isMain = true)
                    ActionButton(tr("Importer"), { import.launch(arrayOf("application/zip")) })
                }
                answer?.let { Help(it) }
            }
        }
        if (copies?.isEmpty() == true) item { Text(tr("Aucune copie pour l'instant : joue une première partie.")) }
        items(copies.orEmpty(), key = { it.id }) { copy ->
            Panel(Modifier.fillMaxWidth()) {
                Text(date(copy.modified), style = MaterialTheme.typography.titleMedium)
                Help("${reasonOf(copy)}  ·  ${tr(copy.files, "{0} fichier|{0} fichiers")}  ·  ${readableSize(copy.bytes)}")
                FlowRow(horizontalArrangement = Arrangement.spacedBy(12.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
                    ActionButton(tr("Revenir à cet état"), { chosen = copy })
                    ActionButton(tr("Exporter"), {
                        exported = copy
                        export.launch("${game.name}.directec-saves.zip")
                    })
                }
            }
        }
    }
    chosen?.let { copy ->
        val newest = copies.orEmpty().maxOf { it.modified }
        AlertDialog(
            onDismissRequest = { chosen = null },
            title = { Text(tr("Revenir à cet état ?")) },
            text = {
                val older = if (copy.modified < newest) tr(" Ta partie la plus récente date du {0}.", date(newest)) else ""
                Text(tr("Ces sauvegardes datent du {0}.{1} L'état actuel sera gardé dans la liste.", date(copy.modified), older))
            },
            confirmButton = {
                ActionButton(tr("Revenir"), {
                    chosen = null
                    model.restoreSaves(game, copy).invokeOnCompletion { refresh++ }
                }, isMain = true)
            },
            dismissButton = { ActionButton(tr("Annuler"), { chosen = null }) },
        )
    }
}
