// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.
package io.github.spetnaz971.directec.ui

import android.content.Intent
import android.net.Uri
import android.provider.Settings
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts.OpenDocumentTree
import androidx.activity.result.contract.ActivityResultContracts.StartActivityForResult
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.material3.LinearProgressIndicator
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.produceState
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.unit.dp
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import io.github.spetnaz971.directec.R
import io.github.spetnaz971.directec.core.Executable
import io.github.spetnaz971.directec.core.tr
import java.io.File

@Composable
fun AddGameScreen(model: AppModel) {
    val state by model.import.collectAsStateWithLifecycle()
    LazyColumn(Modifier.fillMaxSize(), contentPadding = screenPadding, verticalArrangement = Arrangement.spacedBy(16.dp)) {
        item {
            ScreenTitle(tr("Ajouter un jeu"), {
                model.cancelImport()
                model.back()
            })
        }
        when (val step = state) {
            Import.Picking -> {
                item { PickFolder(model) }
                item { DroppedFolders(model) }
            }
            is Import.Located -> item { ChooseWay(model, step) }
            is Import.Copying -> item { Copying(step, model::cancelImport) }
            Import.Searching -> item {
                Panel(Modifier.fillMaxWidth()) {
                    EmojiRow(Emoji.Setup) {
                        Text(tr("Recherche du programme…"))
                        LinearProgressIndicator(Modifier.fillMaxWidth())
                    }
                }
            }
            is Import.Choosing -> executables(step) { model.add(step, it) }
        }
    }
}

@Composable
private fun PickFolder(model: AppModel) {
    val picker = rememberLauncherForActivityResult(OpenDocumentTree()) { it?.let(model::locate) }
    Panel(Modifier.fillMaxWidth(), tr("Dossier du jeu")) {
        Text(tr("Choisis le dossier qui contient le fichier .exe et toutes les données du jeu."))
        ActionButton(tr("Parcourir"), { picker.launch(null) }, Modifier.tip(Tip.Browse), isMain = true, icon = R.drawable.ic_folder)
    }
}

@Composable
private fun DroppedFolders(model: AppModel) {
    val folders by produceState(emptyList<File>()) { value = model.droppedFolders() }
    Panel(Modifier.fillMaxWidth(), tr("Depuis un ordinateur")) {
        for (folder in folders) {
            Row(Modifier.fillMaxWidth(), Arrangement.spacedBy(12.dp), Alignment.CenterVertically) {
                Text(folder.name, Modifier.weight(1f), style = MaterialTheme.typography.titleMedium)
                ActionButton(tr("Utiliser"), { model.useInPlace(folder) })
            }
        }
        Text(tr("Branche le téléphone en USB et copie le dossier du jeu ici, le plus rapide pour les gros jeux :"))
        Help(model.dropFolder?.path ?: tr("Stockage indisponible"))
    }
}

@Composable
private fun ChooseWay(model: AppModel, located: Import.Located) {
    val context = LocalContext.current
    var canRead by remember { mutableStateOf(model.canReadStorage) }
    val path = located.path
    val permission = rememberLauncherForActivityResult(StartActivityForResult()) {
        canRead = model.canReadStorage
        if (canRead && path != null) model.useInPlace(File(path))
    }
    Panel(Modifier.fillMaxWidth(), located.name) {
        if (path != null) {
            Text(tr("Jouer sur place"), style = MaterialTheme.typography.titleMedium)
            Help(tr("Rien n'est copié. Android demande d'autoriser DirectEC à accéder aux fichiers."))
            ActionButton(
                if (canRead) tr("Jouer sur place") else tr("Autoriser et jouer sur place"),
                {
                    if (canRead) {
                        model.useInPlace(File(path))
                    } else {
                        val page = Uri.fromParts("package", context.packageName, null)
                        permission.launch(Intent(Settings.ACTION_MANAGE_APP_ALL_FILES_ACCESS_PERMISSION, page))
                    }
                },
                isMain = true,
            )
        }
        Text(tr("Copier dans DirectEC"), style = MaterialTheme.typography.titleMedium)
        Help(tr("Aucune autorisation, et des chargements plus rapides. Il faut la place du jeu en plus."))
        ActionButton(tr("Copier"), { model.copy(located) }, isMain = path == null)
    }
}

@Composable
private fun Copying(state: Import.Copying, onCancel: () -> Unit) = Panel(Modifier.fillMaxWidth(), tr("Copie du jeu")) {
    EmojiRow(Emoji.Loading) {
        if (state.total > 0) {
            Text(tr("{0} sur {1}", readableSize(state.copied), readableSize(state.total)))
            LinearProgressIndicator({ state.copied.toFloat() / state.total }, Modifier.fillMaxWidth())
        } else {
            Text(tr("Lecture du dossier…"))
            LinearProgressIndicator(Modifier.fillMaxWidth())
        }
    }
    ActionButton(tr("Annuler"), onCancel)
}

private fun androidx.compose.foundation.lazy.LazyListScope.executables(
    choice: Import.Choosing,
    onPick: (Executable) -> Unit,
) {
    val (tools, games) = choice.executables.partition { it.isTool }
    item {
        Text(tr("Quel est le programme du jeu ?"), style = MaterialTheme.typography.titleLarge)
        Help(tr("Le plus probable est en premier."))
    }
    items(games, key = { it.path }) { ExecutableRow(it, onPick) }
    if (tools.isNotEmpty()) {
        item { Help(tr("Installateurs et outils")) }
        items(tools, key = { it.path }) { ExecutableRow(it, onPick) }
    }
}

@Composable
private fun ExecutableRow(executable: Executable, onPick: (Executable) -> Unit) = Panel(Modifier.fillMaxWidth()) {
    Row(Modifier.fillMaxWidth(), Arrangement.spacedBy(12.dp), Alignment.CenterVertically) {
        Column(Modifier.weight(1f)) {
            Text(executable.path.substringAfterLast('/'), style = MaterialTheme.typography.titleMedium)
            Help("${executable.path}  ·  ${readableSize(executable.bytes)}")
        }
        ActionButton(tr("Choisir"), { onPick(executable) })
    }
}
