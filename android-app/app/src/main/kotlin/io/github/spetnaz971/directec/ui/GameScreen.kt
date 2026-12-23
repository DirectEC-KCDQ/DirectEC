// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.
package io.github.spetnaz971.directec.ui

import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.aspectRatio
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Surface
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
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.dp
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import io.github.spetnaz971.directec.R
import io.github.spetnaz971.directec.core.CoreException
import io.github.spetnaz971.directec.core.Resolved
import io.github.spetnaz971.directec.core.Usage
import io.github.spetnaz971.directec.core.tr
import io.github.spetnaz971.directec.data.Game
import io.github.spetnaz971.directec.data.powerEffects
import io.github.spetnaz971.directec.data.powerModes
import io.github.spetnaz971.directec.data.resolutions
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
                Presentation(model, game, Modifier.width(200.dp))
                Column(Modifier.weight(1f), Arrangement.spacedBy(16.dp)) { Controls(model, game, play) }
            }
        } else {
            Column(verticalArrangement = Arrangement.spacedBy(16.dp)) {
                Controls(model, game, play)
                Presentation(model, game, Modifier.fillMaxWidth())
            }
        }
    }
}

@Composable
private fun Presentation(model: AppModel, game: Game, modifier: Modifier) {
    var isChanging by remember { mutableStateOf(false) }
    val source = remember { MutableInteractionSource() }
    val shape = MaterialTheme.shapes.large
    Column(modifier, Arrangement.spacedBy(12.dp)) {
        Surface(
            { isChanging = true },
            Modifier.widthIn(max = 240.dp).fillMaxWidth().tip(Tip.Cover).focusFrame(source, shape)
                .semantics { contentDescription = tr("Changer la pochette") },
            shape = shape,
            interactionSource = source,
        ) {
            GameCover(model.covers, game, Modifier.fillMaxWidth().aspectRatio(COVER_RATIO))
        }
        FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
            apiName(game.api)?.let { Badge(it) }
            Badge(if (game.is32Bit) tr("32 bits") else tr("64 bits"))
            if (game.playedSeconds > 0) Badge(tr("Joué {0}", readableDuration(game.playedSeconds)))
        }
        Help(game.executable)
    }
    if (isChanging) CoverDialog(model, game) { isChanging = false }
}

@Composable
private fun Controls(model: AppModel, game: Game, play: (Game) -> Unit) {
    val resolved = resolvedSettings(model, game)
    val first = remember { FocusRequester() }
    LaunchedEffect(Unit) { first.requestFocus() }

    antiCheatNotice(game)?.let { notice ->
        Panel(Modifier.fillMaxWidth(), tr("Multijoueur bloqué")) {
            EmojiRow(Emoji.Blocked) { Text(notice) }
            Help(tr("DirectEC ne contourne aucun anti-triche. Jouer en ligne peut entraîner un bannissement."))
        }
    }
    if (resolved != null) MissingModules(model, game, resolved)
    ActionButton(
        tr("Jouer"),
        { play(game) },
        Modifier.fillMaxWidth().heightIn(min = 72.dp).focusRequester(first).tip(Tip.Play),
        isMain = true,
        icon = R.drawable.ic_play,
    )
    ResolutionPanel(model, game, resolved)
    Panel(Modifier.fillMaxWidth().tip(Tip.Power)) {
        Text(tr("Énergie"), style = MaterialTheme.typography.titleMedium)
        val power = resolved?.value("power_mode")?.contentOrNull
        Choice(powerModes, power, { model.change(game, mapOf("power_mode" to JsonPrimitive(it))) })
        powerEffects[power]?.let { Help(it) }
        ActionButton(tr("Moteur PC"), { model.open(Screen.Engine(game.id)) }, icon = R.drawable.ic_options)
    }
    resolved?.decisions?.filter { !it.byPlayer }?.map { it.reason }?.distinct()?.takeIf { it.isNotEmpty() }?.let {
        Panel(Modifier.fillMaxWidth(), tr("Choisi pour ce téléphone")) { for (reason in it) Text("•  ${tr(reason)}") }
    }
    if (game.isFromSteam) AchievementsPanel(model, game)
    ShadersPanel(model, game)
    Management(model, game)
}

@Composable
private fun ResolutionPanel(model: AppModel, game: Game, resolved: Resolved?) {
    val hardware by model.hardware.collectAsStateWithLifecycle()
    Panel(Modifier.fillMaxWidth()) {
        Text(tr("Résolution"), style = MaterialTheme.typography.titleMedium)
        val chosen = resolved?.let { (it.value("width")?.intOrNull ?: 0) to (it.value("height")?.intOrNull ?: 0) }
        Choice(resolutions, chosen, { (width, height) ->
            model.change(game, mapOf("width" to JsonPrimitive(width), "height" to JsonPrimitive(height)))
        })
        val shown = if (chosen?.first == 0) hardware?.let { it.displayWidth to it.displayHeight } else chosen
        shown?.let { (width, height) -> Help(tr("{0} × {1}", width, height)) }
    }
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
    Panel(Modifier.fillMaxWidth(), tr("Gestion")) {
        usage?.let { Help(tr("Windows et sauvegardes : {0}  ·  Caches : {1}", readableSize(it.prefix), readableSize(it.cache))) }
        FlowRow(horizontalArrangement = Arrangement.spacedBy(12.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
            ActionButton(tr("Renommer"), { isRenaming = true })
            ActionButton(tr("Vider les caches"), { model.clearCache(game).invokeOnCompletion { refresh++ } })
            ActionButton(tr("Sauvegardes"), { model.open(Screen.Saves(game.id)) })
            ActionButton("Direct Debug", { model.open(Screen.Log) })
            if (!game.isFromStore) ActionButton(tr("Retirer"), { isRemoving = true }, icon = R.drawable.ic_delete)
        }
    }
    if (isRenaming) {
        var name by remember { mutableStateOf(game.name) }
        AlertDialog(
            onDismissRequest = { isRenaming = false },
            title = { Text(tr("Renommer")) },
            text = { OutlinedTextField(name, { name = it }, singleLine = true, label = { Text(tr("Nom du jeu")) }) },
            confirmButton = {
                ActionButton(tr("Enregistrer"), {
                    model.rename(game, name)
                    isRenaming = false
                }, isMain = true)
            },
            dismissButton = { ActionButton(tr("Annuler"), { isRenaming = false }) },
        )
    }
    if (isRemoving) {
        var keepsSaves by remember { mutableStateOf(true) }
        val files = if (game.isCopied) tr("Les fichiers copiés dans DirectEC seront supprimés.") else tr("Le dossier du jeu ne sera pas touché.")
        AlertDialog(
            onDismissRequest = { isRemoving = false },
            title = { Text(tr("Retirer {0} ?", game.name)) },
            text = {
                Column(verticalArrangement = Arrangement.spacedBy(12.dp)) {
                    Text(files)
                    SwitchRow(
                        tr("Garder une copie des sauvegardes"), keepsSaves, { keepsSaves = it },
                        tr("Elles seront restaurées si ce jeu est ajouté de nouveau."),
                    )
                }
            },
            confirmButton = { ActionButton(tr("Retirer"), { model.remove(game, keepsSaves) }, isMain = true) },
            dismissButton = { ActionButton(tr("Annuler"), { isRemoving = false }) },
        )
    }
}
