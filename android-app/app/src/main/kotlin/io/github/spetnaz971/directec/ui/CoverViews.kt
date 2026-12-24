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
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.AlertDialog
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
import androidx.compose.ui.draw.drawWithContent
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.FilterQuality
import androidx.compose.ui.graphics.ImageBitmap
import androidx.compose.ui.graphics.drawscope.DrawScope
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.graphics.drawscope.clipRect
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.em
import io.github.spetnaz971.directec.R
import io.github.spetnaz971.directec.core.tr
import io.github.spetnaz971.directec.data.Covers
import io.github.spetnaz971.directec.data.Game
import io.github.spetnaz971.directec.data.StoreGame
import java.io.File
import kotlinx.coroutines.launch

const val COVER_RATIO = 2f / 3f

private const val WIDEST_CUT = 0.9f

private const val TITLED_CENTER = 0.4f

@Composable
fun GameCover(covers: Covers, game: Game, modifier: Modifier = Modifier, isTitled: Boolean = false) {
    val picture by produceState<ImageBitmap?>(null, game.cover) { value = game.cover?.let { covers.load(it) } }
    Cover(game.name, picture, modifier, isTitled)
}

@Composable
fun FileCover(covers: Covers, name: String, path: String?, modifier: Modifier = Modifier) {
    val picture by produceState<ImageBitmap?>(null, path) { value = path?.let { covers.read(File(it)) } }
    Cover(name, picture, modifier)
}

@Composable
fun Cover(name: String, picture: ImageBitmap?, modifier: Modifier = Modifier, isTitled: Boolean = false) {
    val dawn = Dawns[(name.hashCode() and 0xFFFF) % Dawns.size]
    BoxWithConstraints(modifier.background(Color(0xFF140905)).drawBehind {
        if (picture == null) dawn(dawn)
        if (picture == null && isTitled) drawRect(Shade)
    }.drawWithContent {
        drawContent()
        if (picture != null && isTitled) drawRect(Shade)
    }, Alignment.Center) {
        val aboveTitle = Modifier.offset(y = if (isTitled) maxHeight * (TITLED_CENTER - 0.5f) else 0.dp)
        when {
            picture == null -> Text(
                initials(name),
                Modifier.align(Alignment.TopStart).padding(start = maxWidth * 0.1f, top = maxHeight * if (isTitled) 0.4f else 0.46f),
                fontSize = with(LocalDensity.current) { (maxWidth * 0.33f).toSp() },
                lineHeight = 1.em,
                letterSpacing = (-0.03).em,
                fontFamily = Outfit,
                fontWeight = FontWeight.Bold,
                maxLines = 1,
                color = Color.White,
            )
            picture.width > picture.height * WIDEST_CUT -> {
                Image(picture, null, Modifier.fillMaxSize().blur(16.dp), contentScale = ContentScale.Crop, alpha = 0.6f)
                Image(picture, null, aboveTitle.fillMaxWidth(), contentScale = ContentScale.FillWidth, filterQuality = FilterQuality.High)
            }
            else -> Image(picture, null, Modifier.fillMaxSize(), contentScale = ContentScale.Crop)
        }
    }
}

private val Shade = Brush.verticalGradient(0f to Color.Transparent, 0.5f to Color.Transparent, 0.78f to Color(0xA6000000), 1f to Color(0xD9000000))

private class CoverDawn(val light: Offset, val disc: Offset)

private val Dawns = listOf(
    CoverDawn(Offset(0.78f, 0.08f), Offset(0.69f, 0.93f)),
    CoverDawn(Offset(0.16f, 0.14f), Offset(0.29f, 0.98f)),
    CoverDawn(Offset(0.88f, 0.46f), Offset(0.79f, 1.1f)),
    CoverDawn(Offset(0.3f, 0f), Offset(0.43f, 1.02f)),
    CoverDawn(Offset(0.5f, 0.2f), Offset(0.5f, 1.06f)),
)

private fun DrawScope.dawn(dawn: CoverDawn) {
    fun at(place: Offset) = Offset(size.width * place.x, size.height * place.y)
    val colors = arrayOf(0f to Color(0xFFFF8A33), 0.26f to Color(0xFFC24A00), 0.58f to Color(0xFF4A1D00), 1f to Color(0xFF140905))
    drawRect(Brush.radialGradient(*colors, center = at(dawn.light), radius = size.height * 0.92f))
    val radius = size.width * 0.92f
    clipRect {
        drawCircle(Color(0xC70C0605), radius, at(dawn.disc))
        drawCircle(Color(0xB3FFD0AC), radius, at(dawn.disc), style = Stroke(1.dp.toPx()))
    }
}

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
                Field(name, { name = it }, label = tr("Nom du jeu"))
                Help(tr("Seul ce nom est envoyé à la boutique Steam, sans compte."))
                when (val state = search) {
                    Search.Ready -> Unit
                    Search.Running -> ProgressLine(null)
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

@Composable
fun CoverQuestion(model: AppModel) = Panel(Modifier.fillMaxWidth(), tr("Ajouter des pochettes ?")) {
    Text(tr("DirectEC peut les chercher sur la boutique Steam. Seul le nom du jeu est envoyé, sans compte."))
    FlowRow(horizontalArrangement = Arrangement.spacedBy(12.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
        ActionButton(tr("Chercher automatiquement"), { model.lookForCovers(true) }, isMain = true)
        ActionButton(tr("Non merci"), { model.lookForCovers(false) })
    }
}
