// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.
package io.github.spetnaz971.directec.session

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.LinearProgressIndicator
import androidx.compose.material3.MaterialTheme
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
import androidx.compose.ui.unit.dp
import io.github.spetnaz971.directec.core.Smoothness
import io.github.spetnaz971.directec.ui.ActionButton
import io.github.spetnaz971.directec.ui.Emoji
import io.github.spetnaz971.directec.ui.EmojiView
import io.github.spetnaz971.directec.ui.grouped
import java.util.Locale

class SessionActions(
    val resume: () -> Unit,
    val openKeyboard: () -> Unit,
    val toggleMeter: () -> Unit,
    val toggleTouchPad: () -> Unit,
    val close: () -> Unit,
    val skipShaders: () -> Unit,
    /** 0 is no limit. */
    val limitFrameRate: (Int) -> Unit,
    /** Codes of `KeyEvent`, pressed together. */
    val press: (List<Int>) -> Unit,
)

/** What is shown over the game: its start, the meter and the side bar. */
@Composable
fun SessionOverlay(
    name: String,
    state: SessionState,
    smoothness: Smoothness?,
    /** The game runs, but has not drawn anything yet. */
    isLaunching: Boolean,
    /** Null when it is closed. */
    sidebar: SidebarState?,
    actions: SessionActions,
) {
    Box(Modifier.fillMaxSize()) {
        val message = messageOf(state)
        val isPreparing = state is SessionState.Active && state.phase == "shaders" && !state.isClosing
        if (message != null) {
            Waiting(name, message, emojiOf(state), Modifier.background(Color.Black)) {
                if (isPreparing) Shaders(state.shaders, sidebar != null, actions.skipShaders)
            }
        }
        // The game shows through: nothing can hide it if its pictures were not noticed.
        if (isLaunching && message == null && sidebar == null) Waiting(name, "Lancement imminent…", Emoji.Launch)
        if (smoothness != null && message == null) Meter(smoothness, Modifier.align(Alignment.TopStart))
        if (sidebar != null) SessionSidebar(sidebar, actions)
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

private fun emojiOf(state: SessionState): Emoji = when {
    state !is SessionState.Active || state.isClosing -> Emoji.Loading
    state.phase == "booting" -> Emoji.Setup
    state.phase == "shaders" -> Emoji.Shaders
    else -> Emoji.Loading
}

@Composable
private fun Waiting(name: String, message: String, emoji: Emoji, modifier: Modifier = Modifier, more: @Composable () -> Unit = {}) {
    Column(
        modifier.fillMaxSize(),
        verticalArrangement = Arrangement.spacedBy(16.dp, Alignment.CenterVertically),
        horizontalAlignment = Alignment.CenterHorizontally,
    ) {
        Text(name, style = MaterialTheme.typography.headlineMedium, color = Color.White)
        EmojiView(emoji)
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
