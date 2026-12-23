// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.
package io.github.spetnaz971.directec.session

import androidx.compose.animation.core.LinearEasing
import androidx.compose.animation.core.animateFloat
import androidx.compose.animation.core.infiniteRepeatable
import androidx.compose.animation.core.rememberInfiniteTransition
import androidx.compose.animation.core.tween
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.widthIn
import androidx.compose.material3.LinearProgressIndicator
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.TileMode
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.dp
import io.github.spetnaz971.directec.core.Achievement
import io.github.spetnaz971.directec.core.tr
import io.github.spetnaz971.directec.data.Controls
import io.github.spetnaz971.directec.data.Finishing
import io.github.spetnaz971.directec.data.Hud
import io.github.spetnaz971.directec.data.TaskSource
import io.github.spetnaz971.directec.ui.ActionButton
import io.github.spetnaz971.directec.ui.Emoji
import io.github.spetnaz971.directec.ui.EmojiView
import io.github.spetnaz971.directec.ui.OutlinedText
import io.github.spetnaz971.directec.ui.grouped

class SessionActions(
    val resume: () -> Unit,
    val openKeyboard: () -> Unit,
    val changeHud: (Hud) -> Unit,
    val close: () -> Unit,
    val skipShaders: () -> Unit,
    /** 0 is no limit. */
    val limitFrameRate: (Int) -> Unit,
    /** Codes of `KeyEvent`, pressed together. */
    val press: (List<Int>) -> Unit,
    val controls: ControlActions = ControlActions(),
    /** Null where there is nothing to manage. */
    val tasks: TaskSource? = null,
    val layout: SidebarLayout = SidebarLayout(),
    val finishImages: (Finishing) -> Unit = {},
    val paste: () -> Unit = {},
    /** Some phones can feed a game without filling the battery. */
    val openBatterySettings: () -> Unit = {},
)

/** What the side bar changes of the way to play. */
class ControlActions(
    val change: (Controls) -> Unit = {},
    /** Lets the player move the buttons of the screen, beginning with the one named. */
    val arrange: (String?) -> Unit = {},
    /** A bit of [Pad], or null to give up. */
    val await: (Int?) -> Unit = {},
    /** An identifier of [Peripheral], or null for the phone. */
    val testRumble: (Int?) -> Unit = {},
)

/** The buttons of the screen are being moved. */
class Arranging(
    /** Whether one is chosen. */
    val hasChosen: Boolean,
    val resize: (Float) -> Unit,
    val reset: () -> Unit,
    val end: () -> Unit,
    /** Whether the arrows are apart. Null when something else is chosen. */
    val isSplit: Boolean? = null,
    val split: () -> Unit = {},
)

/** What is shown over the game: its start, the figures and the side bar. */
@Composable
fun SessionOverlay(
    name: String,
    state: SessionState,
    /** Null when it is hidden. */
    hud: HudState?,
    /** The game runs, but has not drawn anything yet. */
    isLaunching: Boolean,
    /** Null when it is closed. */
    sidebar: SidebarState?,
    actions: SessionActions,
    arranging: Arranging? = null,
    /** The one just obtained. */
    achievement: Achievement? = null,
) {
    Box(Modifier.fillMaxSize()) {
        val message = messageOf(state)
        val isPreparing = state is SessionState.Active && state.phase == "shaders" && !state.isClosing
        if (message != null) {
            Waiting(name, message, emojiOf(state)) {
                if (isPreparing) Shaders(state.shaders, sidebar != null, actions.skipShaders)
            }
        }
        // The game shows through: nothing can hide it if its pictures were not noticed.
        if (isLaunching && message == null && sidebar == null) Launching(name)
        if (hud != null && message == null) HudView(hud)
        if (achievement != null && message == null) AchievementBanner(achievement, Modifier.align(Alignment.TopCenter).padding(top = 20.dp))
        if (sidebar != null) SessionSidebar(sidebar, actions)
        if (arranging != null) ArrangeBar(arranging, Modifier.align(Alignment.TopCenter).padding(top = 90.dp))
    }
}

/** What hides the game while there is nothing to see of it. */
internal fun messageOf(state: SessionState): String? = when {
    state !is SessionState.Active -> tr("Ouverture…")
    state.phase == "closing" -> tr("La boutique envoie tes sauvegardes…\nDirectEC se ferme juste après.")
    state.isClosing -> tr("Fermeture du jeu…")
    state.phase == "preparing" -> tr("Préparation des composants…")
    state.phase == "booting" -> tr("Premier démarrage de Windows…\nCela n'arrive qu'une fois par jeu.")
    state.phase == "shaders" -> tr("Préparation des shaders…\nAutant de saccades en moins pendant la partie.")
    else -> null
}

private fun emojiOf(state: SessionState): Emoji = when {
    state !is SessionState.Active || state.isClosing -> Emoji.Loading
    state.phase == "booting" -> Emoji.Setup
    state.phase == "shaders" -> Emoji.Shaders
    else -> Emoji.Loading
}

@Composable
private fun Waiting(name: String, message: String, emoji: Emoji, more: @Composable () -> Unit) {
    Column(
        Modifier.fillMaxSize().background(Color.Black),
        verticalArrangement = Arrangement.spacedBy(16.dp, Alignment.CenterVertically),
        horizontalAlignment = Alignment.CenterHorizontally,
    ) {
        Text(name, style = MaterialTheme.typography.headlineMedium, color = Color.White)
        EmojiView(emoji)
        Text(message, color = Color.White.copy(alpha = 0.8f), textAlign = TextAlign.Center)
        more()
    }
}

@Composable
private fun Launching(name: String) = Column(
    Modifier.fillMaxSize(),
    verticalArrangement = Arrangement.spacedBy(16.dp, Alignment.CenterVertically),
    horizontalAlignment = Alignment.CenterHorizontally,
) {
    VividText(name, MaterialTheme.typography.headlineMedium)
    EmojiView(Emoji.Launch)
    VividText(tr("Lancement imminent…"), MaterialTheme.typography.titleLarge)
}

/**
 * Light runs through its letters. Android does not let the text know the colours of the
 * game, which it draws in another layer: hence the outline.
 */
@Composable
private fun VividText(text: String, style: TextStyle) {
    val transition = rememberInfiniteTransition(label = "light")
    val position by transition.animateFloat(0f, 1f, infiniteRepeatable(tween(LIGHT_MS, easing = LinearEasing)), label = "position")
    val width = with(LocalDensity.current) { 160.dp.toPx() }
    val start = position * 2 * width
    val light = Brush.linearGradient(
        listOf(Color.White, MaterialTheme.colorScheme.primary),
        Offset(start, 0f), Offset(start + width, 0f), TileMode.Mirror,
    )
    OutlinedText(text, style.copy(brush = light, textAlign = TextAlign.Center))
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
    ActionButton(tr("Passer"), skip, Modifier.focusRequester(button))
}

/** Time the light takes to come back to the same letter. */
private const val LIGHT_MS = 2400
