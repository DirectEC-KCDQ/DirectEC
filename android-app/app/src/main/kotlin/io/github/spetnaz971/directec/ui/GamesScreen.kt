// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.
package io.github.spetnaz971.directec.ui

import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts.OpenDocument
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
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
import androidx.compose.runtime.remember
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import io.github.spetnaz971.directec.R
import io.github.spetnaz971.directec.data.Covers
import io.github.spetnaz971.directec.data.Game
import io.github.spetnaz971.directec.data.Need

/** Components to install before the first game, null while unknown. */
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
    val missing = missingComponents(model)
    val wantsCovers = options.looksForCovers == null && games.any { it.cover == null || it.isCoverIcon }
    LazyVerticalGrid(
        GridCells.Adaptive(130.dp),
        Modifier.fillMaxSize(),
        contentPadding = screenPadding,
        horizontalArrangement = Arrangement.spacedBy(16.dp),
        verticalArrangement = Arrangement.spacedBy(16.dp),
    ) {
        item(span = { GridItemSpan(maxLineSpan) }) {
            ScreenTitle("DirectEC", onBack = null) {
                ActionButton("Ajouter un jeu", model::startImport, Modifier.tip(Tip.AddGame), isMain = true, icon = R.drawable.ic_add)
            }
        }
        if (!missing.isNullOrEmpty()) item(span = { GridItemSpan(maxLineSpan) }) { SetupPanel(model, missing) }
        if (games.isEmpty()) item(span = { GridItemSpan(maxLineSpan) }) { Welcome() }
        if (wantsCovers) item(span = { GridItemSpan(maxLineSpan) }) { CoverQuestion(model) }
        items(games, key = Game::id) { game -> GameCard(model.covers, game) { model.open(Screen.GamePage(game.id)) } }
    }
}

@Composable
private fun Welcome() = Panel(Modifier.fillMaxWidth(), "Bienvenue") {
    Text("Ajoute le dossier d'un jeu Windows : DirectEC trouve son programme et choisit les bons réglages.")
    Help("Tous les jeux fournis avec un fichier .exe et leurs données sont acceptés, sans compte ni publicité.")
}

/** First steps: what games need, in one button when it can be downloaded. */
@Composable
fun SetupPanel(model: AppModel, missing: List<Need>) {
    val states by model.setup.states.collectAsStateWithLifecycle()
    val picker = rememberLauncherForActivityResult(OpenDocument()) { it?.let(model::importComponent) }
    val offered = missing.mapNotNull { it.entry }
    val others = missing.filter { it.entry == null }
    val isBusy = offered.any { states[it.id].isBusy }
    Panel(Modifier.fillMaxWidth(), "Préparer DirectEC") {
        if (offered.isNotEmpty()) {
            Text("Il manque ${counted(offered.size, "composant")}, soit ${readableSize(offered.sumOf { it.bytes })} à télécharger.")
            for (entry in offered) states[entry.id]?.let { InstallProgress(entry.name, it) }
            ActionButton(
                if (isBusy) "Installation en cours…" else "Tout installer",
                { model.install(offered) },
                isMain = true,
                isEnabled = !isBusy,
            )
            Help("Chaque fichier vient de son éditeur et son empreinte est vérifiée avant l'installation.")
        }
        if (others.isNotEmpty()) {
            Text("À importer toi-même : ${others.joinToString(", ") { it.name }}.")
            ActionButton("Importer un composant", { picker.launch(arrayOf("*/*")) }, isMain = offered.isEmpty(), icon = R.drawable.ic_add)
        }
    }
}

@Composable
private fun GameCard(covers: Covers, game: Game, onClick: () -> Unit) {
    val source = remember { MutableInteractionSource() }
    val shape = MaterialTheme.shapes.large
    Surface(
        onClick,
        Modifier.fillMaxWidth().focusFrame(source, shape, growth = 1.05f),
        shape = shape,
        color = MaterialTheme.colorScheme.surfaceContainer,
        interactionSource = source,
    ) {
        Column {
            GameCover(covers, game, Modifier.fillMaxWidth().aspectRatio(COVER_RATIO))
            Column(Modifier.padding(14.dp), Arrangement.spacedBy(6.dp)) {
                Text(
                    game.name,
                    style = MaterialTheme.typography.titleMedium,
                    maxLines = 2,
                    overflow = TextOverflow.Ellipsis,
                )
                Row(horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                    if (game.isFromSteam) Badge("Steam")
                    if (game.impossibleAntiCheats.isNotEmpty()) {
                        Badge("Anti-triche", isWarning = true)
                    } else {
                        apiName(game.api)?.let { Badge(it) }
                    }
                }
            }
        }
    }
}

@Composable
fun EmptyIcon(icon: Int) = Icon(painterResource(icon), null, Modifier.size(48.dp))
