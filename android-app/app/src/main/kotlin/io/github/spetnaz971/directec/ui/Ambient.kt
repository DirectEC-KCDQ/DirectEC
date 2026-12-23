// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.
package io.github.spetnaz971.directec.ui

import androidx.compose.animation.Crossfade
import androidx.compose.foundation.Image
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.material3.MaterialTheme
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.produceState
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.blur
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.ImageBitmap
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.unit.dp
import androidx.lifecycle.compose.collectAsStateWithLifecycle

/** Behind every screen, up to the edges of the phone: a warm light, or the colours of the game shown. */
@Composable
fun Ambient(model: AppModel, screen: Screen) {
    val games by model.library.games.collectAsStateWithLifecycle()
    val cover = (screen as? Screen.GamePage)?.let { page -> games.find { it.id == page.id } }?.takeIf { !it.isCoverIcon }?.cover
    val picture by produceState<ImageBitmap?>(null, cover) { value = cover?.let { model.covers.load(it) } }
    val background = MaterialTheme.colorScheme.background
    val glow = LocalLight.current.glow
    Crossfade(picture, label = "ambient") { shown ->
        Box(
            Modifier.fillMaxSize().drawBehind {
                val center = Offset(size.width * 0.12f, -size.minDimension * 0.15f)
                drawRect(Brush.radialGradient(listOf(glow, Color.Transparent), center, size.maxDimension * 0.62f))
            },
        ) {
            if (shown != null) {
                Image(shown, null, Modifier.fillMaxSize().blur(48.dp), contentScale = ContentScale.Crop, alpha = 0.55f)
                val veil = listOf(background.copy(alpha = 0.35f), background.copy(alpha = 0.92f))
                Box(Modifier.fillMaxSize().background(Brush.verticalGradient(veil)))
            }
        }
    }
}
