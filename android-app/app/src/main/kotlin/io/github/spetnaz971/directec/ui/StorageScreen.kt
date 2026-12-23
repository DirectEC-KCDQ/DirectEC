// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.
package io.github.spetnaz971.directec.ui

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.unit.dp
import androidx.lifecycle.Lifecycle
import androidx.lifecycle.compose.LocalLifecycleOwner
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import androidx.lifecycle.repeatOnLifecycle
import io.github.spetnaz971.directec.R
import io.github.spetnaz971.directec.core.Component
import io.github.spetnaz971.directec.core.tr
import io.github.spetnaz971.directec.data.InstallState
import io.github.spetnaz971.directec.data.Storage
import kotlinx.coroutines.delay

private const val REFRESH_MS = 2_000L

@Composable
fun StorageScreen(model: AppModel) {
    val games by model.library.games.collectAsStateWithLifecycle()
    val installed by model.setup.installed.collectAsStateWithLifecycle()
    val states by model.setup.states.collectAsStateWithLifecycle()
    var refresh by remember { mutableIntStateOf(0) }
    var storage by remember { mutableStateOf<Storage?>(null) }
    var room by remember { mutableStateOf<Pair<Long, Long>?>(null) }
    var removed by remember { mutableStateOf<Component?>(null) }
    var isClearing by remember { mutableStateOf(false) }
    val owner = LocalLifecycleOwner.current
    LaunchedEffect(refresh, installed, games) { storage = model.storage() }
    LaunchedEffect(owner) {
        owner.repeatOnLifecycle(Lifecycle.State.STARTED) {
            while (true) {
                room = model.room()
                delay(REFRESH_MS)
            }
        }
    }
    LazyColumn(Modifier.fillMaxSize(), contentPadding = screenPadding, verticalArrangement = Arrangement.spacedBy(16.dp)) {
        item { ScreenTitle(tr("Stockage"), model::back) }
        val known = storage
        val (total, free) = room ?: return@LazyColumn
        item {
            Panel(Modifier.fillMaxWidth(), tr("Ce téléphone")) {
                val used = known?.used ?: 0
                val colors = MaterialTheme.colorScheme
                Text(tr("{0} libres sur {1}", readableSize(free), readableSize(total)), style = MaterialTheme.typography.titleMedium)
                val parts = listOf(
                    Triple(tr("DirectEC et ses jeux"), used, colors.primary),
                    Triple(tr("Autres applications et fichiers"), (total - free - used).coerceAtLeast(0), colors.outline),
                    Triple(tr("Libre"), free, colors.surfaceContainerHighest),
                )
                Parts(parts.map { it.second to it.third })
                for ((name, bytes, color) in parts) SizeRow(name, bytes, color)
            }
        }
        if (known == null) {
            item { Text(tr("Mesure en cours…")) }
            return@LazyColumn
        }
        item {
            Panel(Modifier.fillMaxWidth(), "DirectEC") {
                SizeRow(tr("Application (APK)"), known.application)
                SizeRow(tr("Composants"), known.components)
                SizeRow(tr("Windows, et les jeux installés par Steam"), known.environments)
                SizeRow(tr("Copies des sauvegardes"), known.saves)
                SizeRow(tr("Cache"), known.caches)
                val isBusy = states.values.any { it is InstallState.Downloading || it == InstallState.Installing }
                ActionButton(tr("Vider le cache"), { isClearing = true }, isEnabled = known.caches > 0 && !isBusy)
                if (isBusy) Help(tr("Possible dès la fin de l'installation en cours."))
            }
        }
        item {
            Panel(Modifier.fillMaxWidth(), tr("Jeux copiés dans DirectEC")) {
                val copied = games.filter { it.id in known.games }
                if (copied.isEmpty()) Text(tr("Aucun."))
                for (game in copied.sortedByDescending { known.games.getValue(it.id) }) {
                    LinkRow(game.name, readableSize(known.games.getValue(game.id)), { model.open(Screen.GamePage(game.id)) })
                }
                Help(tr("Un jeu joué depuis son propre dossier ne prend pas de place ici. La page d'un jeu permet de le supprimer."))
            }
        }
        item {
            Panel(Modifier.fillMaxWidth(), tr("Composants additionnels")) {
                val removable = installed.orEmpty().filter { it.kind != "runtime-libs" }.sortedByDescending { it.unpackedBytes }
                if (removable.isEmpty()) Text(tr("Aucun."))
                for (component in removable) {
                    Row(Modifier.fillMaxWidth(), Arrangement.spacedBy(12.dp), Alignment.CenterVertically) {
                        Text(tr(component.version), Modifier.weight(1f))
                        Help(readableSize(component.unpackedBytes))
                        IconAction(R.drawable.ic_delete, tr("Supprimer {0}", tr(component.version)), { removed = component })
                    }
                }
            }
        }
    }
    removed?.let { component ->
        Question(
            tr("Supprimer {0} ?", tr(component.version)),
            tr("Les jeux qui l'utilisent ne démarreront plus sans un autre. Tu pourras le réinstaller depuis « Composants »."),
            tr("Supprimer"), { removed = null },
        ) { model.remove(component) }
    }
    if (isClearing) {
        Question(
            tr("Vider le cache ?"),
            tr("Les shaders appris par tes jeux partent aussi : attends-toi à des saccades au prochain lancement. Les jeux, les sauvegardes et les composants restent."),
            tr("Vider le cache"), { isClearing = false },
        ) { model.clearCaches().invokeOnCompletion { refresh++ } }
    }
}

@Composable
private fun Question(title: String, text: String, action: String, onDismiss: () -> Unit, onConfirm: () -> Unit) = AlertDialog(
    onDismissRequest = onDismiss,
    title = { Text(title) },
    text = { Text(text) },
    confirmButton = {
        ActionButton(action, {
            onDismiss()
            onConfirm()
        }, isMain = true)
    },
    dismissButton = { ActionButton(tr("Annuler"), onDismiss) },
)

/** Sizes side by side. The rows below say the same in words. */
@Composable
private fun Parts(parts: List<Pair<Long, Color>>) = Row(
    Modifier.fillMaxWidth().height(20.dp).clip(MaterialTheme.shapes.small).clearAndSetSemantics {},
    Arrangement.spacedBy(2.dp),
) {
    val total = parts.sumOf { it.first }.coerceAtLeast(1)
    for ((bytes, color) in parts) {
        // Always visible, however small.
        if (bytes > 0) Box(Modifier.weight(maxOf(bytes.toFloat() / total, 0.01f)).fillMaxHeight().background(color))
    }
}

/** How much of something is done. */
@Composable
fun Bar(share: Float) {
    val colors = MaterialTheme.colorScheme
    Box(Modifier.fillMaxWidth().height(12.dp).clip(CircleShape).background(colors.surfaceContainerHighest).clearAndSetSemantics {}) {
        Box(Modifier.fillMaxWidth(share.coerceIn(0f, 1f)).fillMaxHeight().background(colors.primary))
    }
}

@Composable
private fun SizeRow(name: String, bytes: Long, color: Color? = null) = Row(
    Modifier.fillMaxWidth(), Arrangement.spacedBy(12.dp), Alignment.CenterVertically,
) {
    if (color != null) Box(Modifier.size(12.dp).clip(CircleShape).background(color))
    Column(Modifier.weight(1f)) { Text(name) }
    Text(readableSize(bytes), style = MaterialTheme.typography.titleMedium)
}
