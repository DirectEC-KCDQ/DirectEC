// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.
package io.github.spetnaz971.directec.session

import androidx.activity.compose.BackHandler
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.LinearProgressIndicator
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import io.github.spetnaz971.directec.core.Smoothness
import io.github.spetnaz971.directec.ui.ActionButton
import io.github.spetnaz971.directec.ui.SwitchRow
import io.github.spetnaz971.directec.ui.grouped
import java.util.Locale

class SessionActions(
    val resume: () -> Unit,
    val openKeyboard: () -> Unit,
    val toggleMeter: () -> Unit,
    val toggleTouchPad: () -> Unit,
    val close: () -> Unit,
    val skipShaders: () -> Unit,
)

/** What is shown over the game: its start, the meter and the menu. */
@Composable
fun SessionOverlay(
    name: String,
    state: SessionState,
    smoothness: Smoothness?,
    isMenuOpen: Boolean,
    showsTouchPad: Boolean,
    actions: SessionActions,
) {
    Box(Modifier.fillMaxSize()) {
        val message = messageOf(state)
        val isPreparing = state is SessionState.Active && state.phase == "shaders" && !state.isClosing
        if (message != null) {
            Waiting(name, message, isCounted = isPreparing && state.shaders != null) {
                if (isPreparing) Shaders(state.shaders, isMenuOpen, actions.skipShaders)
            }
        }
        if (smoothness != null && message == null) Meter(smoothness, Modifier.align(Alignment.TopStart))
        if (isMenuOpen) Menu(name, smoothness != null, showsTouchPad, actions, Modifier.align(Alignment.CenterEnd))
    }
}

/** What hides the game while there is nothing to see of it. */
internal fun messageOf(state: SessionState): String? = when {
    state !is SessionState.Active -> "Ouverture…"
    state.phase == "closing" -> "Steam envoie tes sauvegardes…\nDirectEC se ferme juste après."
    state.isClosing -> "Fermeture du jeu…"
    state.phase == "preparing" -> "Préparation des composants…"
    state.phase == "booting" -> "Premier démarrage de Windows…\nCela n'arrive qu'une fois par jeu."
    state.phase == "shaders" -> "Préparation des shaders…\nAutant de saccades en moins pendant la partie."
    else -> null
}

@Composable
private fun Waiting(name: String, message: String, isCounted: Boolean, more: @Composable () -> Unit) {
    Column(
        Modifier.fillMaxSize().background(Color.Black),
        verticalArrangement = Arrangement.spacedBy(16.dp, Alignment.CenterVertically),
        horizontalAlignment = Alignment.CenterHorizontally,
    ) {
        Text(name, style = MaterialTheme.typography.headlineMedium, color = Color.White)
        if (!isCounted) CircularProgressIndicator(color = MaterialTheme.colorScheme.primary)
        Text(message, color = Color.White.copy(alpha = 0.8f), textAlign = androidx.compose.ui.text.style.TextAlign.Center)
        more()
    }
}

/** How far the preparation is, and how not to wait for it. */
@Composable
private fun Shaders(progress: ShaderProgress?, isMenuOpen: Boolean, skip: () -> Unit) {
    if (progress != null && progress.total > 0) {
        LinearProgressIndicator({ progress.done / progress.total.toFloat() }, Modifier.widthIn(max = 360.dp))
        Text("${grouped(progress.done)} / ${grouped(progress.total)}", color = Color.White, fontFamily = FontFamily.Monospace)
    }
    val button = remember { FocusRequester() }
    LaunchedEffect(isMenuOpen) { if (!isMenuOpen) button.requestFocus() }
    ActionButton("Passer", skip, Modifier.focusRequester(button))
}

@Composable
private fun Meter(smoothness: Smoothness, modifier: Modifier) {
    val text = String.format(
        Locale.FRENCH, "%.0f FPS  ·  1 %% bas %.0f  ·  pire %.1f ms",
        smoothness.fps, smoothness.onePercentLow, smoothness.worstMs,
    )
    Text(
        text,
        modifier
            .padding(12.dp)
            .background(Color.Black.copy(alpha = 0.6f), RoundedCornerShape(8.dp))
            .padding(horizontal = 10.dp, vertical = 4.dp),
        color = Color.White,
        fontFamily = FontFamily.Monospace,
        style = MaterialTheme.typography.labelLarge,
    )
}

@Composable
private fun Menu(
    name: String,
    showsMeter: Boolean,
    showsTouchPad: Boolean,
    actions: SessionActions,
    modifier: Modifier,
) {
    val first = remember { FocusRequester() }
    LaunchedEffect(Unit) { first.requestFocus() }
    BackHandler(onBack = actions.resume)
    Surface(
        modifier.fillMaxHeight().widthIn(max = 360.dp),
        color = MaterialTheme.colorScheme.surface,
        shape = RoundedCornerShape(topStart = 24.dp, bottomStart = 24.dp),
    ) {
        Column(
            Modifier.verticalScroll(rememberScrollState()).padding(24.dp),
            verticalArrangement = Arrangement.spacedBy(12.dp),
        ) {
            Text(name, style = MaterialTheme.typography.titleLarge, fontWeight = FontWeight.Bold)
            ActionButton("Reprendre", actions.resume, Modifier.focusRequester(first), isMain = true)
            ActionButton("Clavier à l'écran", actions.openKeyboard)
            SwitchRow("Compteur de fluidité", showsMeter, { actions.toggleMeter() })
            SwitchRow("Manette tactile", showsTouchPad, { actions.toggleTouchPad() })
            Row(Modifier.padding(top = 12.dp)) { ActionButton("Fermer le jeu", actions.close) }
            Text(
                "Manette : appuie sur Back et Start ensemble pour ouvrir ce menu.",
                style = MaterialTheme.typography.bodySmall,
                color = MaterialTheme.colorScheme.onSurfaceVariant,
            )
        }
    }
}
