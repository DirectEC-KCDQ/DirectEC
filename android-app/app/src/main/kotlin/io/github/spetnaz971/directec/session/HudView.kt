// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.
package io.github.spetnaz971.directec.session

import androidx.compose.foundation.background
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
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import io.github.spetnaz971.directec.core.Smoothness
import io.github.spetnaz971.directec.data.Corner
import io.github.spetnaz971.directec.data.Hud
import io.github.spetnaz971.directec.data.Readings
import io.github.spetnaz971.directec.data.hudLines
import io.github.spetnaz971.directec.ui.NightColors
import io.github.spetnaz971.directec.ui.OutlinedText

/** Everything the figures over the game need. */
data class HudState(val hud: Hud, val smoothness: Smoothness, val readings: Readings)

/**
 * A line for a few figures, a table for more. It never takes the touches of the game. Only the
 * background becomes transparent: figures that fade with it would be of no use.
 */
@Composable
fun HudView(state: HudState) {
    val lines = hudLines(state.hud.measures, state.smoothness, state.readings)
    if (lines.isEmpty()) return
    val opacity = 1 - state.hud.transparency / 100f
    Box(Modifier.fillMaxSize().windowInsetsPadding(WindowInsets.displayCutout).padding(10.dp)) {
        val modifier = Modifier
            .align(alignmentOf(state.hud.corner))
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

private fun alignmentOf(corner: Corner): Alignment = when (corner) {
    Corner.TopStart -> Alignment.TopStart
    Corner.TopEnd -> Alignment.TopEnd
    Corner.BottomStart -> Alignment.BottomStart
    Corner.BottomEnd -> Alignment.BottomEnd
}

private const val LONGEST_LINE = 3
