// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.
package io.github.spetnaz971.directec.ui

import android.content.res.Configuration
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts.OpenDocument
import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.background
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.aspectRatio
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.lazy.grid.GridCells
import androidx.compose.foundation.lazy.grid.GridItemSpan
import androidx.compose.foundation.lazy.grid.LazyVerticalGrid
import androidx.compose.foundation.lazy.grid.items
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.platform.LocalConfiguration
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import io.github.spetnaz971.directec.R
import io.github.spetnaz971.directec.core.tr
import io.github.spetnaz971.directec.data.Covers
import io.github.spetnaz971.directec.data.Game
import io.github.spetnaz971.directec.data.Need
import io.github.spetnaz971.directec.data.UpdateState
import io.github.spetnaz971.directec.data.Rotation

@Composable
fun missingComponents(model: AppModel): List<Need>? {
    val installed by model.setup.installed.collectAsStateWithLifecycle()
    val hardware by model.hardware.collectAsStateWithLifecycle()
    val phone = hardware ?: return null
    return installed?.let { model.setup.missing(it, phone.gpu) }
}

@Composable
fun GamesScreen(model: AppModel) {
    val games by model.library.games.collectAsStateWithLifecycle()
    val options by model.preferences.options.collectAsStateWithLifecycle()
    val update by model.updates.state.collectAsStateWithLifecycle()
    val missing = missingComponents(model)
    val wantsCovers = options.looksForCovers == null && games.any { it.cover == null || it.isCoverIcon }
    val isLying = isLyingDown()
    var search by rememberSaveable { mutableStateOf("") }
    val found = if (games.size < LONG_LIST) games else games.filter { isFound(search, it.name) }
    LazyVerticalGrid(
        GridCells.Adaptive(140.dp),
        Modifier.fillMaxSize(),
        contentPadding = screenPadding,
        horizontalArrangement = Arrangement.spacedBy(16.dp),
        verticalArrangement = Arrangement.spacedBy(16.dp),
    ) {
        item(span = { GridItemSpan(maxLineSpan) }) {
            ScreenTitle("DirectEC", onBack = null, isHome = true) {
                if (isLying) RotationToggle(model)
                ActionButton(tr("Ajouter un jeu"), model::startImport, Modifier.tip(Tip.AddGame), isMain = true, icon = R.drawable.ic_add)
            }
        }
        if (!isLying) item(key = "rotation", span = { GridItemSpan(maxLineSpan) }) { Box { RotationToggle(model) } }
        if (update is UpdateState.Available || update is UpdateState.Ready) {
            item(key = "update", span = { GridItemSpan(maxLineSpan) }) {
                Panel(Modifier.fillMaxWidth(), tr("Mise à jour")) { UpdateOffer(model, update) }
            }
        }
        if (!missing.isNullOrEmpty()) item(span = { GridItemSpan(maxLineSpan) }) { SetupPanel(model, missing) }
        if (games.isEmpty()) item(span = { GridItemSpan(maxLineSpan) }) { Welcome() }
        if (wantsCovers) item(span = { GridItemSpan(maxLineSpan) }) { CoverQuestion(model) }
        if (games.size >= LONG_LIST) item(key = "search", span = { GridItemSpan(maxLineSpan) }) { SearchField(search) { search = it } }
        if (found.size < games.size && found.isEmpty()) item(span = { GridItemSpan(maxLineSpan) }) { NothingFound(search) }
        items(found, key = Game::id) { game -> GameCard(model.covers, game) { model.open(Screen.GamePage(game.id)) } }
    }
}

@Composable
private fun RotationToggle(model: AppModel) {
    val options by model.preferences.options.collectAsStateWithLifecycle()
    val isConsole = if (options.rotation == Rotation.System) isLyingDown() else options.rotation == Rotation.Console
    TwoSides(Rotation.Vertical.label, Rotation.Console.label, isConsole) { console ->
        model.preferences.change { it.copy(rotation = if (console) Rotation.Console else Rotation.Vertical) }
    }
}

@Composable
private fun isLyingDown() = LocalConfiguration.current.orientation == Configuration.ORIENTATION_LANDSCAPE

@Composable
private fun Welcome() = Panel(Modifier.fillMaxWidth(), tr("Bienvenue")) {
    Text(tr("Ajoute le dossier d'un jeu Windows. DirectEC le configure automatiquement."))
    Help(tr("Tout dossier contenant un fichier .exe et ses données. Sans compte ni publicité."))
}

@Composable
fun SetupPanel(model: AppModel, missing: List<Need>) {
    val states by model.setup.states.collectAsStateWithLifecycle()
    val picker = rememberLauncherForActivityResult(OpenDocument()) { it?.let(model::importComponent) }
    val offered = missing.mapNotNull { it.entry }
    val others = missing.filter { it.entry == null }
    val isBusy = offered.any { states[it.id].isBusy }
    Panel(Modifier.fillMaxWidth(), tr("Préparer DirectEC")) {
        if (offered.isNotEmpty()) {
            Text(tr("Il manque {0}, soit {1} à télécharger.", tr(offered.size, "{0} composant|{0} composants"), readableSize(offered.sumOf { it.bytes })))
            for (entry in offered) states[entry.id]?.let { InstallProgress(entry.name, it) }
            ActionButton(
                if (isBusy) tr("Installation en cours…") else tr("Tout installer"),
                { model.install(offered) },
                isMain = true,
                isEnabled = !isBusy,
            )
            Help(tr("Fichiers fournis par leurs éditeurs ou par DirectEC, vérifiés avant l'installation."))
        }
        if (others.isNotEmpty()) {
            Text(tr("À importer toi-même : {0}.", others.joinToString(", ") { it.name }))
            ActionButton(tr("Importer un composant"), { picker.launch(arrayOf("*/*")) }, isMain = offered.isEmpty(), icon = R.drawable.ic_add)
        }
    }
}

@Composable
private fun GameCard(covers: Covers, game: Game, onClick: () -> Unit) {
    val source = remember { MutableInteractionSource() }
    val shape = MaterialTheme.shapes.large
    Surface(
        onClick,
        Modifier.fillMaxWidth().aspectRatio(COVER_RATIO).focusFrame(source, shape, growth = 1.05f).raised(shape),
        shape = shape,
        color = Color.Transparent,
        border = BorderStroke(1.dp, Brush.verticalGradient(listOf(Color(0x4DFFFFFF), Color(0x14FFFFFF)))),
        interactionSource = source,
    ) {
        Box {
            GameCover(covers, game, Modifier.fillMaxSize(), isTitled = true)
            Box(Modifier.fillMaxSize().background(Shade))
            Row(Modifier.padding(10.dp), Arrangement.spacedBy(6.dp)) {
                if (game.isFromSteam) CoverBadge("Steam")
                if (game.epic != null) CoverBadge("Epic Games")
                if (antiCheatNotice(game) != null) {
                    Badge(tr("Anti-triche"), isWarning = true)
                } else {
                    apiName(game.api)?.let { CoverBadge(it) }
                }
            }
            Text(
                game.name,
                Modifier.align(Alignment.BottomStart).padding(14.dp),
                color = Color.White,
                style = MaterialTheme.typography.titleMedium,
                maxLines = 3,
                overflow = TextOverflow.Ellipsis,
            )
        }
    }
}

private val Shade = Brush.verticalGradient(0f to Color(0x40000000), 0.25f to Color.Transparent, 0.5f to Color.Transparent, 0.78f to Color(0xB8000000), 1f to Color(0xE6000000))

@Composable
private fun CoverBadge(text: String) = Surface(shape = MaterialTheme.shapes.small, color = Color(0xB3120A06), contentColor = Color(0xFFFFDCC4)) {
    Text(text, Modifier.padding(horizontal = 8.dp, vertical = 3.dp), style = MaterialTheme.typography.labelMedium)
}

@Composable
fun EmptyIcon(icon: Int) = Icon(painterResource(icon), null, Modifier.size(48.dp))
