// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.
package io.github.spetnaz971.directec.session

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.text.TextAutoSize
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
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.text.SpanStyle
import androidx.compose.ui.text.buildAnnotatedString
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.LineBreak
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.text.withStyle
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.em
import androidx.compose.ui.unit.sp
import io.github.spetnaz971.directec.core.Achievement
import io.github.spetnaz971.directec.core.tr
import io.github.spetnaz971.directec.data.Controls
import io.github.spetnaz971.directec.data.Finishing
import io.github.spetnaz971.directec.data.Hud
import io.github.spetnaz971.directec.data.TaskSource
import io.github.spetnaz971.directec.ui.ActionButton
import io.github.spetnaz971.directec.ui.NightColors
import io.github.spetnaz971.directec.ui.grouped

class SessionActions(
    val resume: () -> Unit,
    val openKeyboard: () -> Unit,
    val changeHud: (Hud) -> Unit,
    val close: () -> Unit,
    val skipShaders: () -> Unit,
    val limitFrameRate: (Int) -> Unit,
    val press: (List<Int>) -> Unit,
    val controls: ControlActions = ControlActions(),
    val tasks: TaskSource? = null,
    val layout: SidebarLayout = SidebarLayout(),
    val finishImages: (Finishing) -> Unit = {},
    val paste: () -> Unit = {},
    val openBatterySettings: () -> Unit = {},
)

class ControlActions(
    val change: (Controls) -> Unit = {},
    val arrange: (String?) -> Unit = {},
    val await: (Int?) -> Unit = {},
    val testRumble: () -> Unit = {},
    val allowRumble: () -> Unit = {},
)

class Arranging(
    val hasChosen: Boolean,
    val resize: (Float) -> Unit,
    val reset: () -> Unit,
    val end: () -> Unit,
    val isSplit: Boolean? = null,
    val split: () -> Unit = {},
)

@Composable
fun SessionOverlay(
    name: String,
    state: SessionState,
    isLaunching: Boolean,
    sidebar: SidebarState?,
    actions: SessionActions,
    arranging: Arranging? = null,
    achievement: Achievement? = null,
) {
    Box(Modifier.fillMaxSize()) {
        val message = messageOf(state)
        val isPreparing = state is SessionState.Active && state.phase in setOf("translating", "shaders") && !state.isClosing
        if (message != null) {
            val progress = (state as? SessionState.Active)?.shaders?.takeIf { isPreparing && it.total > 0 }
            val dawn = progress?.let { Dawn.Reaching(it.done / it.total.toFloat()) } ?: Dawn.Travelling
            Starting(name, message, dawn, Night) {
                if (isPreparing) Shaders(progress, sidebar != null, actions.skipShaders)
            }
        }
        if (isLaunching && message == null && sidebar == null) Starting(name, tr("Lancement imminent…"), Dawn.Risen, Veil)
        if (achievement != null && message == null) AchievementBanner(achievement, Modifier.align(Alignment.TopCenter).padding(top = 20.dp))
        if (sidebar != null) SessionSidebar(sidebar, actions)
        if (arranging != null) ArrangeBar(arranging, Modifier.align(Alignment.TopCenter).padding(top = 90.dp))
    }
}

internal fun messageOf(state: SessionState): String? = when {
    state !is SessionState.Active -> tr("Ouverture…")
    state.phase == "closing" -> tr("Synchronisation des sauvegardes…\nDirectEC se fermera ensuite.")
    state.isClosing -> tr("Fermeture du jeu…")
    state.phase == "preparing" -> tr("Préparation des composants…")
    state.phase == "booting" -> tr("Premier démarrage de Windows…\nUne seule fois par jeu.")
    state.phase == "translating" -> tr("Traduction du code du jeu…\nPour une partie plus fluide.")
    state.phase == "shaders" -> tr("Préparation des shaders…\nPour une partie plus fluide.")
    else -> null
}

@Composable
private fun Starting(name: String, message: String, dawn: Dawn, sky: Color, more: @Composable () -> Unit = {}) = Horizon(dawn, sky) { top ->
    Column(
        Modifier.fillMaxWidth().height(top).padding(horizontal = 32.dp).padding(bottom = if (maxWidth > maxHeight) 88.dp else 128.dp),
        Arrangement.spacedBy(10.dp, Alignment.Bottom),
        Alignment.CenterHorizontally,
    ) {
        Text(
            name, color = Color.White, textAlign = TextAlign.Center, maxLines = 2, overflow = TextOverflow.Ellipsis,
            style = MaterialTheme.typography.headlineLarge.copy(lineBreak = LineBreak.Heading, lineHeight = 1.12.em),
            autoSize = TextAutoSize.StepBased(24.sp, 40.sp, 2.sp),
        )
        val color = if (dawn == Dawn.Risen) NightColors.secondary else Color.White.copy(alpha = 0.78f)
        Text(message, color = color, textAlign = TextAlign.Center, style = MaterialTheme.typography.bodyLarge)
    }
    Column(
        Modifier.fillMaxWidth().padding(top = top + 32.dp),
        Arrangement.spacedBy(8.dp),
        Alignment.CenterHorizontally,
    ) { more() }
}

private val Night = NightColors.background
private val Veil = Color(0xD1050506)

@Composable
private fun Shaders(progress: ShaderProgress?, isMenuOpen: Boolean, skip: () -> Unit) {
    if (progress != null) {
        val done = SpanStyle(Color.White, fontWeight = FontWeight.SemiBold)
        val text = buildAnnotatedString {
            withStyle(done) { append(grouped(progress.done)) }
            append(" / ${grouped(progress.total)}")
        }
        Text(text, color = Color.White.copy(alpha = 0.7f), style = MaterialTheme.typography.bodyMedium)
    }
    val button = remember { FocusRequester() }
    LaunchedEffect(isMenuOpen) { if (!isMenuOpen) button.requestFocus() }
    ActionButton(tr("Passer"), skip, Modifier.focusRequester(button))
}
