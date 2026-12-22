// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.
package io.github.spetnaz971.directec.ui

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.aspectRatio
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.produceState
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.unit.dp
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import io.github.spetnaz971.directec.R
import io.github.spetnaz971.directec.core.CoreException
import io.github.spetnaz971.directec.core.Resolved
import io.github.spetnaz971.directec.core.Usage
import io.github.spetnaz971.directec.data.Game
import io.github.spetnaz971.directec.data.frameRateCaps
import io.github.spetnaz971.directec.data.powerModes
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.contentOrNull
import kotlinx.serialization.json.intOrNull

/** Settings chosen for a game, null while they are being computed. */
@Composable
fun resolvedSettings(model: AppModel, game: Game): Resolved? {
    val resolved by produceState<Resolved?>(null, game.player, game.inspection) {
        value = try {
            model.resolve(game)
        } catch (_: CoreException) {
            null
        }
    }
    return resolved
}

/** One button to play; the rest can be ignored. */
@Composable
fun GameScreen(model: AppModel, id: String, isWide: Boolean, play: (Game) -> Unit) {
    val games by model.library.games.collectAsStateWithLifecycle()
    // Null for an instant when the game was just removed.
    val game = games.find { it.id == id } ?: return
    Column(Modifier.fillMaxSize().verticalScroll(rememberScrollState()).padding(screenPadding)) {
        ScreenTitle(game.name, model::back)
        if (isWide) {
            Row(horizontalArrangement = Arrangement.spacedBy(20.dp)) {
                Presentation(game, Modifier.width(240.dp))
                Column(Modifier.weight(1f), Arrangement.spacedBy(16.dp)) { Controls(model, game, play) }
            }
        } else {
            Column(verticalArrangement = Arrangement.spacedBy(16.dp)) {
                Controls(model, game, play)
                Presentation(game, Modifier.fillMaxWidth())
            }
        }
    }
}

@Composable
private fun Presentation(game: Game, modifier: Modifier) {
    Column(modifier, Arrangement.spacedBy(12.dp)) {
        Box(Modifier.clip(MaterialTheme.shapes.large)) { Cover(game.name, Modifier.fillMaxWidth().aspectRatio(1.6f)) }
        FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
            apiName(game.api)?.let { Badge(it) }
            Badge(if (game.is32Bit) "32 bits" else "64 bits")
            if (game.playedSeconds > 0) Badge("Joué ${readableDuration(game.playedSeconds)}")
        }
        Help(game.executable)
    }
}

@Composable
private fun Controls(model: AppModel, game: Game, play: (Game) -> Unit) {
    val resolved = resolvedSettings(model, game)
    val first = remember { FocusRequester() }
    LaunchedEffect(Unit) { first.requestFocus() }

    if (game.impossibleAntiCheats.isNotEmpty()) {
        Panel(Modifier.fillMaxWidth(), "Multijoueur bloqué") {
            val names = game.impossibleAntiCheats.joinToString(", ") { antiCheatName(it) }
            Text("$names installe un pilote dans Windows, ce qu'Android ne permet pas. Seul le mode hors ligne peut fonctionner.")
        }
    }
    ActionButton(
        "Jouer",
        { play(game) },
        Modifier.fillMaxWidth().heightIn(min = 72.dp).focusRequester(first),
        isMain = true,
        icon = R.drawable.ic_play,
    )
    Panel(Modifier.fillMaxWidth()) {
        Text("Énergie", style = MaterialTheme.typography.titleMedium)
        Choice(powerModes, resolved?.value("power_mode")?.contentOrNull, {
            model.change(game, mapOf("power_mode" to JsonPrimitive(it)))
        })
        Text("Images par seconde", style = MaterialTheme.typography.titleMedium)
        Choice(frameRateCaps, resolved?.value("fps_cap")?.intOrNull, {
            model.change(game, mapOf("fps_cap" to JsonPrimitive(it)))
        })
        ActionButton("Réglages experts", { model.open(Screen.Expert(game.id)) }, icon = R.drawable.ic_options)
    }
    resolved?.decisions?.filter { !it.byPlayer }?.map { it.reason }?.distinct()?.takeIf { it.isNotEmpty() }?.let {
        Panel(Modifier.fillMaxWidth(), "Choisi pour ce téléphone") { for (reason in it) Text("•  $reason") }
    }
    Management(model, game)
}

@Composable
private fun Management(model: AppModel, game: Game) {
    var isRenaming by remember { mutableStateOf(false) }
    var isRemoving by remember { mutableStateOf(false) }
    var refresh by remember { mutableIntStateOf(0) }
    val usage by produceState<Usage?>(null, game.id, refresh) {
        value = try {
            model.usage(game)
        } catch (_: CoreException) {
            null
        }
    }
    Panel(Modifier.fillMaxWidth(), "Gestion") {
        usage?.let { Help("Windows et sauvegardes : ${readableSize(it.prefix)}  ·  Caches : ${readableSize(it.cache)}") }
        FlowRow(horizontalArrangement = Arrangement.spacedBy(12.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
            ActionButton("Renommer", { isRenaming = true })
            ActionButton("Vider les caches", { model.clearCache(game).invokeOnCompletion { refresh++ } })
            ActionButton("Direct Debug", { model.open(Screen.Log) })
            ActionButton("Retirer", { isRemoving = true }, icon = R.drawable.ic_delete)
        }
    }
    if (isRenaming) {
        var name by remember { mutableStateOf(game.name) }
        AlertDialog(
            onDismissRequest = { isRenaming = false },
            title = { Text("Renommer") },
            text = { OutlinedTextField(name, { name = it }, singleLine = true, label = { Text("Nom du jeu") }) },
            confirmButton = {
                ActionButton("Enregistrer", {
                    model.rename(game, name)
                    isRenaming = false
                }, isMain = true)
            },
            dismissButton = { ActionButton("Annuler", { isRenaming = false }) },
        )
    }
    if (isRemoving) {
        val files = if (game.isCopied) "Les fichiers copiés dans DirectEC seront supprimés." else "Le dossier du jeu ne sera pas touché."
        AlertDialog(
            onDismissRequest = { isRemoving = false },
            title = { Text("Retirer ${game.name} ?") },
            text = { Text("$files Les sauvegardes gardées dans Windows seront perdues.") },
            confirmButton = { ActionButton("Retirer", { model.remove(game) }, isMain = true) },
            dismissButton = { ActionButton("Annuler", { isRemoving = false }) },
        )
    }
}
