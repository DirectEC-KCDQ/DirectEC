// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.
package io.github.spetnaz971.directec.bigpicture

import androidx.compose.animation.AnimatedVisibility
import androidx.compose.animation.EnterTransition
import androidx.compose.animation.core.tween
import androidx.compose.animation.fadeOut
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.widthIn
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.dp
import io.github.spetnaz971.directec.core.tr
import io.github.spetnaz971.directec.ui.ActionButton
import io.github.spetnaz971.directec.ui.ProgressLine
import io.github.spetnaz971.directec.ui.SteamLogo
import io.github.spetnaz971.directec.ui.readableSize

@Composable
fun OpeningCover(stage: BigPicture.Stage, retry: () -> Unit, useClient: () -> Unit, leave: () -> Unit) =
    AnimatedVisibility(stage !is BigPicture.Stage.Shown, enter = EnterTransition.None, exit = fadeOut(tween(220))) {
        Box(Modifier.fillMaxSize().background(Color.Black), Alignment.Center) {
            Column(Modifier.widthIn(max = 480.dp), Arrangement.spacedBy(28.dp), Alignment.CenterHorizontally) {
                SteamLogo(36.dp, color = Color.White)
                when (stage) {
                    is BigPicture.Stage.Failed -> Failed(stage.message, retry, useClient, leave)
                    is BigPicture.Stage.Fetching -> Waiting(
                        stage.received.toFloat() / stage.total.coerceAtLeast(1),
                        tr("Première ouverture : {0} sur {1}", readableSize(stage.received), readableSize(stage.total)),
                    )
                    else -> Waiting(null, tr("Ouverture de Big Picture"))
                }
            }
        }
    }

@Composable
private fun Waiting(share: Float?, text: String) = Column(horizontalAlignment = Alignment.CenterHorizontally) {
    ProgressLine(share, Modifier.width(240.dp))
    Text(
        text, Modifier.padding(top = 16.dp), MaterialTheme.colorScheme.onSurfaceVariant, textAlign = TextAlign.Center,
        style = MaterialTheme.typography.bodyMedium,
    )
}

@Composable
private fun Failed(message: String, retry: () -> Unit, useClient: () -> Unit, leave: () -> Unit) {
    Text(message, color = MaterialTheme.colorScheme.onSurface, textAlign = TextAlign.Center, style = MaterialTheme.typography.bodyLarge)
    Row(horizontalArrangement = Arrangement.spacedBy(12.dp)) {
        ActionButton(tr("Réessayer"), retry, isMain = true, isStart = true)
        ActionButton(tr("Client Windows"), useClient)
        ActionButton(tr("Retour"), leave)
    }
}
