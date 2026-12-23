// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.
package io.github.spetnaz971.directec.session

import androidx.compose.foundation.background
import androidx.compose.foundation.gestures.detectDragGestures
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.IntrinsicSize
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.displayCutout
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.windowInsetsPadding
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.MaterialTheme
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.setValue
import androidx.compose.ui.BiasAlignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.layout.onSizeChanged
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.IntSize
import androidx.compose.ui.unit.dp
import io.github.spetnaz971.directec.core.Smoothness
import io.github.spetnaz971.directec.data.Corner
import io.github.spetnaz971.directec.data.Hud
import io.github.spetnaz971.directec.data.HudPlace
import io.github.spetnaz971.directec.data.Readings
import io.github.spetnaz971.directec.data.hudLines
import io.github.spetnaz971.directec.ui.NightColors
import io.github.spetnaz971.directec.ui.OutlinedText

/** Everything the figures over the game need. */
data class HudState(val hud: Hud, val smoothness: Smoothness, val readings: Readings)

/**
 * A line for a few figures, a table for more. A finger drags it, and [move] is told where it is
 * left. Only the background becomes transparent: figures that fade with it would be of no use.
 */
@Composable
fun HudView(state: HudState, move: (HudPlace) -> Unit) {
    val lines = hudLines(state.hud.measures, state.smoothness, state.readings)
    if (lines.isEmpty()) return
    val opacity = 1 - state.hud.transparency / 100f
    val place = state.hud.place ?: placeOf(state.hud.corner)
    val latest by rememberUpdatedState(place)
    val latestMove by rememberUpdatedState(move)
    var dragged by remember { mutableStateOf<HudPlace?>(null) }
    var screen by remember { mutableStateOf(IntSize.Zero) }
    var size by remember { mutableStateOf(IntSize.Zero) }
    val drop = {
        dragged?.let { latestMove(it) }
        dragged = null
    }
    Box(Modifier.fillMaxSize().windowInsetsPadding(WindowInsets.displayCutout).padding(10.dp).onSizeChanged { screen = it }) {
        val shown = dragged ?: place
        val modifier = Modifier
            .align(BiasAlignment(shown.x * 2 - 1, shown.y * 2 - 1))
            .onSizeChanged { size = it }
            .pointerInput(Unit) {
                detectDragGestures(onDragStart = { dragged = latest }, onDragEnd = drop, onDragCancel = drop) { change, by ->
                    change.consume()
                    val from = dragged ?: latest
                    dragged = HudPlace(
                        shifted(from.x, by.x, screen.width - size.width),
                        shifted(from.y, by.y, screen.height - size.height),
                    )
                }
            }
            .background(Color.Black.copy(alpha = opacity), RoundedCornerShape(10.dp))
            .padding(horizontal = 8.dp, vertical = 5.dp)
        if (lines.size <= LONGEST_LINE) {
            Row(modifier, Arrangement.spacedBy(12.dp)) {
                for ((name, value) in lines) Row(horizontalArrangement = Arrangement.spacedBy(6.dp)) { Figure(name, value) }
            }
        } else {
            Column(modifier.width(IntrinsicSize.Max)) {
                for ((name, value) in lines) {
                    Row(Modifier.fillMaxWidth(), Arrangement.spacedBy(16.dp)) {
                        Figure(name, value, Modifier.weight(1f))
                    }
                }
            }
        }
    }
}

@Composable
private fun Figure(name: String, value: String?, modifier: Modifier = Modifier) {
    // Digits of the same width: the figures do not dance.
    val style = MaterialTheme.typography.labelMedium.copy(fontFamily = FontFamily.Monospace, fontWeight = FontWeight.Bold)
    OutlinedText(name, style.copy(color = NightColors.primary), modifier)
    OutlinedText(value ?: "—", style.copy(color = Color.White))
}

private fun placeOf(corner: Corner): HudPlace = when (corner) {
    Corner.TopStart -> HudPlace(0f, 0f)
    Corner.TopEnd -> HudPlace(1f, 0f)
    Corner.BottomStart -> HudPlace(0f, 1f)
    Corner.BottomEnd -> HudPlace(1f, 1f)
}

/** Never out of the screen. Without [room] to move, there is nowhere to go. */
private fun shifted(share: Float, by: Float, room: Int): Float =
    if (room > 0) (share + by / room).coerceIn(0f, 1f) else share

private const val LONGEST_LINE = 3
