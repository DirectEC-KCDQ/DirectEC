// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.
package io.github.spetnaz971.directec.session

import androidx.activity.compose.BackHandler
import androidx.compose.animation.AnimatedVisibility
import androidx.compose.animation.core.MutableTransitionState
import androidx.compose.animation.fadeIn
import androidx.compose.animation.slideInHorizontally
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import io.github.spetnaz971.directec.core.Finding
import io.github.spetnaz971.directec.core.Smoothness
import io.github.spetnaz971.directec.core.Texts
import io.github.spetnaz971.directec.core.tr
import io.github.spetnaz971.directec.core.trCore
import io.github.spetnaz971.directec.data.Controls
import io.github.spetnaz971.directec.data.Corner
import io.github.spetnaz971.directec.data.Hud
import io.github.spetnaz971.directec.data.KeyboardLayout
import io.github.spetnaz971.directec.data.Measure
import io.github.spetnaz971.directec.data.Readings
import io.github.spetnaz971.directec.data.hudLines
import io.github.spetnaz971.directec.data.hudPresets
import io.github.spetnaz971.directec.ui.ActionButton
import io.github.spetnaz971.directec.ui.Choice
import io.github.spetnaz971.directec.ui.Emoji
import io.github.spetnaz971.directec.ui.EmojiRow
import io.github.spetnaz971.directec.ui.Help
import io.github.spetnaz971.directec.ui.Panel
import io.github.spetnaz971.directec.ui.SliderRow
import io.github.spetnaz971.directec.ui.SwitchRow

/** What the side bar shows of the game being played. */
data class SidebarState(
    val name: String,
    val smoothness: Smoothness,
    /** As "21:45  ·  78 %". */
    val phone: String,
    val isHot: Boolean,
    val hud: Hud,
    val readings: Readings,
    val showsTouchPad: Boolean,
    /** Frame rates that can be chosen now, with their names. */
    val limits: List<Pair<Int, String>>,
    val limit: Int,
    /** The lower limit the heat imposes for now. */
    val coolingLimit: Int?,
    val deliversShaders: Boolean,
    val findings: List<Finding>,
    val controls: Controls = Controls(),
    val peripherals: List<Peripheral> = emptyList(),
    val hasGyroscope: Boolean = false,
    val keyboard: KeyboardLayout = KeyboardLayout.French,
    /** The button of the game waiting for one of the controller. */
    val awaited: Int? = null,
)

private enum class Page(private val french: String) {
    Game("Jeu"),
    Hud("HUD"),
    Touch("Tactile et gyro"),
    Controls("Commandes"),
    ;

    val label: String get() = tr(french)
}

/** Slides over the right side of the game, which stays visible. */
@Composable
fun SessionSidebar(state: SidebarState, actions: SessionActions) {
    BackHandler(onBack = actions.resume)
    val visibility = remember { MutableTransitionState(false).apply { targetState = true } }
    Box(Modifier.fillMaxSize()) {
        // Touching the game goes back to it.
        AnimatedVisibility(visibility, enter = fadeIn()) {
            Box(
                Modifier
                    .fillMaxSize()
                    .background(Brush.horizontalGradient(listOf(Color.Transparent, Color.Black.copy(alpha = 0.7f))))
                    .clickable(interactionSource = null, indication = null, onClick = actions.resume),
            )
        }
        AnimatedVisibility(visibility, Modifier.align(Alignment.CenterEnd), enter = slideInHorizontally { it }) {
            Bar(state, actions)
        }
    }
}

@Composable
private fun Bar(state: SidebarState, actions: SessionActions) {
    val first = remember { FocusRequester() }
    var page by rememberSaveable { mutableStateOf(Page.Game) }
    LaunchedEffect(Unit) { first.requestFocus() }
    Surface(
        Modifier.fillMaxHeight().width(430.dp),
        color = MaterialTheme.colorScheme.background,
        contentColor = MaterialTheme.colorScheme.onBackground,
        shape = RoundedCornerShape(topStart = 28.dp, bottomStart = 28.dp),
    ) {
        Column(Modifier.verticalScroll(rememberScrollState()).padding(20.dp), Arrangement.spacedBy(16.dp)) {
            Column(verticalArrangement = Arrangement.spacedBy(4.dp)) {
                Text(state.name, style = MaterialTheme.typography.titleLarge, maxLines = 1, overflow = TextOverflow.Ellipsis)
                Help(state.phone)
                if (state.isHot) {
                    EmojiRow(Emoji.Hot) {
                        Text(tr("Le téléphone chauffe : une limite d'images plus basse le soulage."), color = MaterialTheme.colorScheme.primary)
                    }
                }
            }
            ActionButton(tr("Reprendre"), actions.resume, Modifier.fillMaxWidth().focusRequester(first), isMain = true)
            Choice(Page.entries.map { it to it.label }, page, { page = it })
            when (page) {
                Page.Game -> GamePage(state, actions)
                Page.Hud -> HudPanel(state, actions.changeHud)
                Page.Touch -> TouchPage(state, actions.controls)
                Page.Controls -> ControlsPage(state, actions)
            }
            Closing(actions.close)
            Help(tr("Manette : Select et Start ensemble ouvrent cette barre."))
        }
    }
}

@Composable
private fun GamePage(state: SidebarState, actions: SessionActions) {
    Panel(Modifier.fillMaxWidth(), tr("Fluidité")) {
        Row(Modifier.fillMaxWidth(), Arrangement.SpaceBetween) {
            Figure("%.0f".format(Texts.locale, state.smoothness.fps), tr("images/s"))
            Figure("%.0f".format(Texts.locale, state.smoothness.onePercentLow), tr("1 % les plus lentes"))
            Figure("%.1f ms".format(Texts.locale, state.smoothness.worstMs), tr("pire image"))
        }
        if (state.limits.size > 1) {
            Text(tr("Limite pour cette partie"), style = MaterialTheme.typography.titleMedium)
            Choice(state.limits, state.limit, actions.limitFrameRate)
        }
        SwitchRow(
            tr("Protection contre la surchauffe"), state.hud.avoidsHeat,
            { actions.changeHud(state.hud.copy(avoidsHeat = it)) },
            tr("À 95 % de chauffe, la limite descend à 30 images par seconde, jamais en dessous. Elle remonte par paliers quand le téléphone a refroidi."),
        )
        if (state.coolingLimit != null) {
            Text(tr("Limite baissée à {0} le temps de refroidir.", state.coolingLimit), color = MaterialTheme.colorScheme.primary)
        }
    }
    Panel(Modifier.fillMaxWidth(), "Direct Shader Delivery") {
        Text(
            if (state.deliversShaders) {
                tr("Activé. Les shaders rencontrés maintenant seront prêts au prochain lancement.")
            } else {
                tr("Désactivé pour ce jeu.")
            },
        )
        Help(tr("Se règle avant de jouer, dans « Moteur PC »."))
    }
    if (state.findings.isNotEmpty()) {
        Panel(Modifier.fillMaxWidth(), "Direct Debug") {
            for (finding in state.findings) {
                Text(trCore(finding.title), style = MaterialTheme.typography.titleMedium)
                Help(tr(finding.advice))
            }
        }
    }
}

@Composable
private fun HudPanel(state: SidebarState, change: (Hud) -> Unit) = Panel(Modifier.fillMaxWidth(), "HUD") {
    val hud = state.hud
    var isChoosing by remember { mutableStateOf(false) }
    SwitchRow(tr("Afficher sur le jeu"), hud.isShown, { change(hud.copy(isShown = it)) })
    if (!hud.isShown) return@Panel
    Choice(hudPresets, hud.measures, { change(hud.copy(measures = it)) })
    ActionButton(if (isChoosing) tr("Masquer les mesures") else tr("Choisir les mesures"), { isChoosing = !isChoosing })
    if (isChoosing) {
        for (measure in Measure.entries) {
            val lines = hudLines(setOf(measure), state.smoothness, state.readings)
            SwitchRow(measure.label, measure in hud.measures, { isOn ->
                change(hud.copy(measures = if (isOn) hud.measures + measure else hud.measures - measure))
            }, helpFor(measure, lines))
        }
    }
    SliderRow(tr("Transparence"), hud.transparency, 0..100, 10, { change(hud.copy(transparency = it)) }, tr("Transparence du HUD"))
    Text(tr("Position"), style = MaterialTheme.typography.titleMedium)
    Choice(Corner.entries.map { it to it.label }, hud.corner, { change(hud.copy(corner = it)) })
}

/** What the measure says now, or why it says nothing. */
private fun helpFor(measure: Measure, lines: List<Pair<String, String?>>): String {
    val known = lines.filter { it.second != null }
    return when {
        known.isEmpty() -> tr("Ton téléphone ne donne pas cette mesure aux applications.")
        measure == Measure.ChipHeat && known.size == 1 && known[0].first == tr("Chauffe") ->
            tr("Ton téléphone cache ces températures. À la place, la chauffe : {0}. À 100 %, il se bride.", known[0].second)
        known.size == 1 -> tr("En ce moment : {0}", known[0].second)
        else -> known.joinToString("  ·  ") { (name, value) -> "$name $value" }
    }
}

@Composable
private fun Figure(value: String, label: String) = Column {
    Text(value, style = MaterialTheme.typography.headlineMedium)
    Help(label)
}

/** A game does not always save when it is asked to stop. */
@Composable
private fun Closing(close: () -> Unit) {
    var isAsking by remember { mutableStateOf(false) }
    if (!isAsking) {
        ActionButton(tr("Fermer le jeu"), { isAsking = true }, Modifier.fillMaxWidth())
        return
    }
    val safest = remember { FocusRequester() }
    LaunchedEffect(Unit) { safest.requestFocus() }
    Panel(Modifier.fillMaxWidth(), tr("Fermer le jeu ?")) {
        Text(tr("Ce que le jeu n'a pas encore sauvegardé sera perdu."))
        Row(horizontalArrangement = Arrangement.spacedBy(12.dp)) {
            ActionButton(tr("Rester"), { isAsking = false }, Modifier.focusRequester(safest))
            ActionButton(tr("Fermer"), close, isMain = true)
        }
    }
}
