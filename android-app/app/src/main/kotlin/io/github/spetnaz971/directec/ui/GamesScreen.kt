// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.
package io.github.spetnaz971.directec.ui

import androidx.compose.foundation.background
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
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
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import io.github.spetnaz971.directec.R
import io.github.spetnaz971.directec.data.CatalogEntry
import io.github.spetnaz971.directec.data.Game

/** Components to install before the first game, null while unknown. */
@Composable
fun missingComponents(model: AppModel): List<CatalogEntry>? {
    val installed by model.setup.installed.collectAsStateWithLifecycle()
    val hardware by model.hardware.collectAsStateWithLifecycle()
    val phone = hardware ?: return null
    return installed?.let { model.setup.missing(it, phone.gpu) }
}

@Composable
fun GamesScreen(model: AppModel) {
    val games by model.library.games.collectAsStateWithLifecycle()
    val missing = missingComponents(model)
    LazyVerticalGrid(
        GridCells.Adaptive(150.dp),
        Modifier.fillMaxSize(),
        contentPadding = screenPadding,
        horizontalArrangement = Arrangement.spacedBy(16.dp),
        verticalArrangement = Arrangement.spacedBy(16.dp),
    ) {
        item(span = { GridItemSpan(maxLineSpan) }) {
            ScreenTitle("DirectEC", onBack = null) {
                ActionButton("Ajouter un jeu", model::startImport, isMain = true, icon = R.drawable.ic_add)
            }
        }
        if (!missing.isNullOrEmpty()) item(span = { GridItemSpan(maxLineSpan) }) { SetupPanel(model, missing) }
        if (games.isEmpty()) item(span = { GridItemSpan(maxLineSpan) }) { Welcome() }
        items(games, key = Game::id) { game -> GameCard(game) { model.open(Screen.GamePage(game.id)) } }
    }
}

@Composable
private fun Welcome() = Panel(Modifier.fillMaxWidth(), "Bienvenue") {
    Text("Ajoute le dossier d'un jeu Windows : DirectEC trouve son programme et choisit les bons réglages.")
    Help("Tous les jeux fournis avec un fichier .exe et leurs données sont acceptés, sans compte ni publicité.")
}

/** First steps: everything games need, in one button. */
@Composable
fun SetupPanel(model: AppModel, missing: List<CatalogEntry>) {
    val states by model.setup.states.collectAsStateWithLifecycle()
    val isBusy = missing.any { states[it.id].isBusy }
    Panel(Modifier.fillMaxWidth(), "Préparer DirectEC") {
        Text("Il manque ${counted(missing.size, "composant")}, soit ${readableSize(missing.sumOf { it.bytes })} à télécharger.")
        for (entry in missing) states[entry.id]?.let { InstallProgress(entry.name, it) }
        ActionButton(
            if (isBusy) "Installation en cours…" else "Tout installer",
            { model.install(missing) },
            isMain = true,
            isEnabled = !isBusy,
        )
        Help("Chaque fichier vient de son éditeur et son empreinte est vérifiée avant l'installation.")
    }
}

@Composable
private fun GameCard(game: Game, onClick: () -> Unit) {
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
            Cover(game.name, Modifier.fillMaxWidth().aspectRatio(1f))
            Column(Modifier.padding(14.dp), Arrangement.spacedBy(6.dp)) {
                Text(
                    game.name,
                    style = MaterialTheme.typography.titleMedium,
                    maxLines = 1,
                    overflow = TextOverflow.Ellipsis,
                )
                Row(horizontalArrangement = Arrangement.spacedBy(6.dp)) {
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

/** Stands for a game: its initials on the colours of DirectEC. */
@Composable
fun Cover(name: String, modifier: Modifier = Modifier) {
    // Always the same for a game, slightly different from its neighbours.
    val shift = (name.hashCode() and 0xFF) / 255f
    val top = Color(0xFFFF8A2B).copy(green = 0.42f + 0.16f * shift)
    val brush = Brush.linearGradient(listOf(top, Color(0xFF6A2300), Color(0xFF120A06)))
    Box(modifier.background(brush), Alignment.Center) {
        Text(
            initials(name),
            style = MaterialTheme.typography.displayMedium,
            fontWeight = FontWeight.Black,
            color = Color.White,
        )
    }
}

@Composable
fun EmptyIcon(icon: Int) = Icon(painterResource(icon), null, Modifier.size(48.dp))
