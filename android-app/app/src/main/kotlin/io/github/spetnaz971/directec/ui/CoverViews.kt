// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.
package io.github.spetnaz971.directec.ui

import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.PickVisualMediaRequest
import androidx.activity.result.contract.ActivityResultContracts.PickVisualMedia
import androidx.compose.foundation.Image
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.LinearProgressIndicator
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.produceState
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.blur
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.geometry.CornerRadius
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.ImageBitmap
import androidx.compose.ui.graphics.drawscope.DrawScope
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import io.github.spetnaz971.directec.R
import io.github.spetnaz971.directec.core.tr
import io.github.spetnaz971.directec.data.Covers
import io.github.spetnaz971.directec.data.Game
import io.github.spetnaz971.directec.data.StoreGame
import java.io.File
import kotlinx.coroutines.launch

/** Shape of a game box. */
const val COVER_RATIO = 2f / 3f

/** Wider than that, a picture cut to the shape of a box shows nothing any more. */
private const val WIDEST_CUT = 0.9f

/** Middle of what is drawn over a title, from the top. */
private const val TITLED_CENTER = 0.4f

@Composable
fun GameCover(covers: Covers, game: Game, modifier: Modifier = Modifier, isTitled: Boolean = false) {
    val picture by produceState<ImageBitmap?>(null, game.cover) { value = game.cover?.let { covers.load(it) } }
    Cover(game.name, picture, game.isCoverIcon, modifier, isTitled)
}

@Composable
fun FileCover(covers: Covers, name: String, path: String?, modifier: Modifier = Modifier) {
    val picture by produceState<ImageBitmap?>(null, path) { value = path?.let { covers.read(File(it)) } }
    Cover(name, picture, isIcon = false, modifier)
}

/** The picture of a game, or its initials on the colours of DirectEC, higher when a title [isTitled] lies below. */
@Composable
fun Cover(name: String, picture: ImageBitmap?, isIcon: Boolean, modifier: Modifier = Modifier, isTitled: Boolean = false) {
    // Always the same for a game, slightly different from its neighbours.
    val shift = (name.hashCode() and 0xFF) / 255f
    val top = Color(0xFFFF8A2B).copy(green = 0.42f + 0.16f * shift)
    val brush = Brush.linearGradient(listOf(top, Color(0xFF6A2300), Color(0xFF120A06)))
    BoxWithConstraints(modifier.background(brush).drawBehind { if (picture == null) tiles(if (isTitled) TITLED_CENTER else 0.5f) }, Alignment.Center) {
        when {
            picture == null -> Text(
                initials(name),
                Modifier.offset(y = if (isTitled) maxHeight * (TITLED_CENTER - 0.5f) else 0.dp),
                // Three wide letters fit, whatever the size of the cover.
                fontSize = with(LocalDensity.current) { (maxWidth * 0.26f).toSp() },
                fontFamily = Outfit,
                fontWeight = FontWeight.Black,
                maxLines = 1,
                color = Color.White,
            )
            isIcon -> Image(
                picture,
                null,
                Modifier.offset(y = if (isTitled) maxHeight * (TITLED_CENTER - 0.5f) else 0.dp).fillMaxSize(0.5f),
                contentScale = ContentScale.Fit,
            )
            picture.width > picture.height * WIDEST_CUT -> {
                // The whole picture, on an enlarged one that fills the rest.
                Image(picture, null, Modifier.fillMaxSize().blur(16.dp), contentScale = ContentScale.Crop, alpha = 0.6f)
                Image(picture, null, Modifier.fillMaxWidth(), contentScale = ContentScale.FillWidth)
            }
            else -> Image(picture, null, Modifier.fillMaxSize(), contentScale = ContentScale.Crop)
        }
    }
}

/** Four tiles that come apart on the left, like those of the logo. */
private fun DrawScope.tiles(center: Float) {
    val side = size.width * 0.42f
    val gap = size.width * 0.03f
    val start = Offset(size.width * 0.26f, size.height * center - gap / 2 - side)
    val light = Color.White.copy(alpha = 0.07f)
    val round = CornerRadius(size.width * 0.035f)
    for (row in 0..1) {
        val top = start.y + row * (side + gap)
        for (column in 0..1) drawRoundRect(light, Offset(start.x + column * (side + gap), top), Size(side, side), round)
        for ((x, y, part) in Crumbs) {
            drawRect(light, Offset(start.x - x * side, top + y * side), Size(part * side, part * side))
        }
    }
}

/** Distance to the tile, height and size, in parts of a tile. */
private val Crumbs = listOf(
    Triple(0.2f, 0.12f, 0.14f), Triple(0.24f, 0.42f, 0.14f), Triple(0.19f, 0.72f, 0.14f),
    Triple(0.4f, 0.26f, 0.1f), Triple(0.42f, 0.6f, 0.1f), Triple(0.56f, 0.45f, 0.07f),
)

/** The three ways to change a cover. */
@Composable
fun CoverDialog(model: AppModel, game: Game, onClose: () -> Unit) {
    var isSearching by remember { mutableStateOf(false) }
    if (isSearching) {
        StoreDialog(model, game, onClose)
        return
    }
    val picker = rememberLauncherForActivityResult(PickVisualMedia()) {
        if (it != null) model.chooseCover(game, it)
        onClose()
    }
    AlertDialog(
        onDismissRequest = onClose,
        title = { Text(tr("Pochette")) },
        text = {
            Column(verticalArrangement = Arrangement.spacedBy(12.dp)) {
                ActionButton(
                    tr("Image du téléphone"),
                    { picker.launch(PickVisualMediaRequest(PickVisualMedia.ImageOnly)) },
                    Modifier.fillMaxWidth(),
                    icon = R.drawable.ic_folder,
                )
                ActionButton(tr("Chercher sur Steam"), { isSearching = true }, Modifier.fillMaxWidth(), icon = R.drawable.ic_steam)
                ActionButton(
                    tr("Détection automatique"),
                    {
                        model.findCover(game)
                        onClose()
                    },
                    Modifier.fillMaxWidth(),
                )
                Help(tr("Une image nommée « cover.jpg » dans le dossier du jeu est utilisée automatiquement."))
            }
        },
        confirmButton = { ActionButton(tr("Fermer"), onClose) },
    )
}

private sealed interface Search {
    data object Ready : Search

    data object Running : Search

    /** Null if Steam did not answer. */
    data class Done(val games: List<StoreGame>?) : Search
}

@Composable
private fun StoreDialog(model: AppModel, game: Game, onClose: () -> Unit) {
    val scope = rememberCoroutineScope()
    var name by remember { mutableStateOf(game.name) }
    var search by remember { mutableStateOf<Search>(Search.Ready) }
    AlertDialog(
        onDismissRequest = onClose,
        title = { Text(tr("Chercher sur Steam")) },
        text = {
            Column(Modifier.verticalScroll(rememberScrollState()), Arrangement.spacedBy(12.dp)) {
                OutlinedTextField(name, { name = it }, singleLine = true, label = { Text(tr("Nom du jeu")) })
                Help(tr("Seul ce nom est envoyé à la boutique Steam, sans compte."))
                when (val state = search) {
                    Search.Ready -> Unit
                    Search.Running -> LinearProgressIndicator(Modifier.fillMaxWidth())
                    is Search.Done -> {
                        val games = state.games
                        if (games == null) Text(tr("Steam ne répond pas. Vérifie le réseau, puis réessaie."))
                        if (games?.isEmpty() == true) Text(tr("Aucun jeu de ce nom."))
                        for (found in games.orEmpty()) {
                            ActionButton(
                                found.name,
                                {
                                    model.chooseCover(game, found)
                                    onClose()
                                },
                                Modifier.fillMaxWidth(),
                            )
                        }
                    }
                }
            }
        },
        confirmButton = {
            ActionButton(
                tr("Chercher"),
                {
                    search = Search.Running
                    scope.launch { search = Search.Done(model.searchStore(name.trim())) }
                },
                isMain = true,
                isEnabled = name.isNotBlank() && search != Search.Running,
            )
        },
        dismissButton = { ActionButton(tr("Annuler"), onClose) },
    )
}

/** Asked once, when it would be useful. */
@Composable
fun CoverQuestion(model: AppModel) = Panel(Modifier.fillMaxWidth(), tr("Des pochettes pour tes jeux ?")) {
    Text(tr("DirectEC peut les chercher sur la boutique Steam. Seul le nom du jeu est envoyé, sans compte."))
    FlowRow(horizontalArrangement = Arrangement.spacedBy(12.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
        ActionButton(tr("Chercher automatiquement"), { model.lookForCovers(true) }, isMain = true)
        ActionButton(tr("Non merci"), { model.lookForCovers(false) })
    }
}
