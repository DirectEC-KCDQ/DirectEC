// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.
package io.github.spetnaz971.directec.session

import androidx.compose.animation.core.Animatable
import androidx.compose.animation.core.tween
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.widthIn
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import io.github.spetnaz971.directec.R
import io.github.spetnaz971.directec.core.Achievement
import io.github.spetnaz971.directec.core.tr

private const val ENTRANCE_MS = 250

/** Small, and gone by itself. It takes no touch from the game. */
@Composable
fun AchievementBanner(achievement: Achievement, modifier: Modifier = Modifier) {
    val entrance = remember(achievement.id) { Animatable(0f) }
    LaunchedEffect(achievement.id) { entrance.animateTo(1f, tween(ENTRANCE_MS)) }
    val colors = MaterialTheme.colorScheme
    Surface(
        modifier.graphicsLayer {
            alpha = entrance.value
            translationY = (entrance.value - 1) * size.height / 2
        },
        MaterialTheme.shapes.medium,
        colors.surfaceContainerHigh,
        colors.onSurface,
    ) {
        Row(Modifier.padding(horizontal = 16.dp, vertical = 10.dp), Arrangement.spacedBy(12.dp), Alignment.CenterVertically) {
            Icon(painterResource(R.drawable.ic_trophy), null, Modifier.size(28.dp), tint = colors.primary)
            Column(Modifier.widthIn(max = 320.dp)) {
                Text(tr("Succès débloqué"), style = MaterialTheme.typography.labelMedium, color = colors.primary)
                Text(achievement.name, style = MaterialTheme.typography.titleMedium, maxLines = 1, overflow = TextOverflow.Ellipsis)
            }
        }
    }
}
