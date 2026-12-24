// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.
package io.github.spetnaz971.directec.ui

import androidx.compose.foundation.Image
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.selection.selectable
import androidx.compose.foundation.selection.selectableGroup
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import io.github.spetnaz971.directec.R
import io.github.spetnaz971.directec.core.tr
import io.github.spetnaz971.directec.data.Timbre
import io.github.spetnaz971.directec.data.Wallpaper
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch

@Composable
fun PersonalizeScreen(model: AppModel) {
    val options by model.preferences.options.collectAsStateWithLifecycle()
    val change = model.preferences::change
    LazyColumn(Modifier.fillMaxSize(), contentPadding = screenPadding, verticalArrangement = Arrangement.spacedBy(16.dp)) {
        item { ScreenTitle(tr("Personnaliser"), model::back) }
        item {
            Panel(Modifier.fillMaxWidth(), tr("Fond d'écran")) {
                Wallpapers(options.wallpaper, { change { old -> old.copy(wallpaper = it) } })
            }
        }
        if (canMoveWallpapers) {
            item {
                Panel(Modifier.fillMaxWidth()) {
                    SwitchRow(
                        tr("Fond animé"), options.movesWallpaper, { change { old -> old.copy(movesWallpaper = it) } },
                        tr("Suit le toucher et les mouvements du téléphone. En pause pendant les jeux."),
                    )
                }
            }
        }
        item {
            Panel(Modifier.fillMaxWidth(), tr("Sons des touches")) {
                Timbres(options.timbre, model.sounds, { change { old -> old.copy(timbre = it) } })
            }
        }
    }
}

@Composable
private fun Timbres(chosen: Timbre, sounds: Sounds, onChoose: (Timbre) -> Unit) {
    LaunchedEffect(sounds) { Timbre.entries.forEach(sounds::prepare) }
    val scope = rememberCoroutineScope()
    val choose = { timbre: Timbre ->
        onChoose(timbre)
        scope.launch {
            delay(SILENCE_MS)
            sounds.sample()
        }
        Unit
    }
    Choice(Timbre.entries.map { it to it.label }, chosen, choose)
    Help(tr("Cristal : clair et aérien. Croisé : plus rond, avec une pointe claire."))
}

private const val SILENCE_MS = 220L

@Composable
private fun Wallpapers(chosen: Wallpaper, onChoose: (Wallpaper) -> Unit) = BoxWithConstraints {
    val perLine = if (maxWidth >= 560.dp) Wallpaper.entries.size else 3
    Column(Modifier.selectableGroup(), Arrangement.spacedBy(16.dp)) {
        for (line in Wallpaper.entries.chunked(perLine)) {
            Row(Modifier.fillMaxWidth(), Arrangement.spacedBy(12.dp)) {
                for (wallpaper in line) Tile(wallpaper, wallpaper == chosen, { onChoose(wallpaper) }, Modifier.weight(1f))
                repeat(perLine - line.size) { Spacer(Modifier.weight(1f)) }
            }
        }
    }
}

@Composable
private fun Tile(wallpaper: Wallpaper, isChosen: Boolean, onChoose: () -> Unit, modifier: Modifier) {
    val source = remember { MutableInteractionSource() }
    val colors = MaterialTheme.colorScheme
    val shape = RoundedCornerShape(14.dp)
    Column(
        modifier.focusFrame(source, RoundedCornerShape(18.dp), 1.04f).hinted(source, RoundedCornerShape(18.dp)).selectable(isChosen, source, null, role = Role.RadioButton, onClick = onChoose).padding(4.dp),
        Arrangement.spacedBy(8.dp),
    ) {
        Box(Modifier.fillMaxWidth().height(74.dp).clip(shape)) {
            Image(rememberTile(wallpaper), null, Modifier.fillMaxSize(), contentScale = ContentScale.Crop)
            Box(Modifier.fillMaxSize().border(if (isChosen) 2.dp else 1.dp, if (isChosen) colors.primary else colors.outlineVariant, shape))
            if (isChosen) {
                Box(Modifier.padding(8.dp).size(22.dp).background(colors.primary, CircleShape), Alignment.Center) {
                    Icon(painterResource(R.drawable.ic_check), null, Modifier.size(14.dp), tint = colors.onPrimary)
                }
            }
        }
        Text(
            wallpaper.label, Modifier.padding(horizontal = 4.dp), maxLines = 1,
            color = if (isChosen) colors.onSecondaryContainer else colors.onSurface,
            style = MaterialTheme.typography.labelLarge.copy(fontWeight = if (isChosen) FontWeight.SemiBold else FontWeight.Medium),
        )
    }
}
