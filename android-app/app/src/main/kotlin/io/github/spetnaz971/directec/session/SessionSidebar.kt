// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.
package io.github.spetnaz971.directec.session

import android.view.KeyEvent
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
import androidx.compose.foundation.layout.FlowRow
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
import androidx.compose.material3.Slider
import androidx.compose.material3.SliderState
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import io.github.spetnaz971.directec.core.Finding
import io.github.spetnaz971.directec.core.Smoothness
import io.github.spetnaz971.directec.data.Corner
import io.github.spetnaz971.directec.data.Hud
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
import io.github.spetnaz971.directec.ui.SwitchRow
import java.util.Locale
import kotlin.math.roundToInt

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
)

/** Keys a game may ask for when there is no keyboard. */
private val KEYS = listOf(
    "Échap" to listOf(KeyEvent.KEYCODE_ESCAPE),
    "Entrée" to listOf(KeyEvent.KEYCODE_ENTER),
    "Tab" to listOf(KeyEvent.KEYCODE_TAB),
    "Alt + Entrée" to listOf(KeyEvent.KEYCODE_ALT_LEFT, KeyEvent.KEYCODE_ENTER),
)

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
                        Text("Le téléphone chauffe : une limite d'images plus basse le soulage.", color = MaterialTheme.colorScheme.primary)
                    }
                }
            }
            ActionButton("Reprendre", actions.resume, Modifier.fillMaxWidth().focusRequester(first), isMain = true)
            Panel(Modifier.fillMaxWidth(), "Fluidité") {
                Row(Modifier.fillMaxWidth(), Arrangement.SpaceBetween) {
                    Figure("%.0f".format(Locale.FRENCH, state.smoothness.fps), "images/s")
                    Figure("%.0f".format(Locale.FRENCH, state.smoothness.onePercentLow), "1 % les plus lentes")
                    Figure("%.1f ms".format(Locale.FRENCH, state.smoothness.worstMs), "pire image")
                }
                if (state.limits.size > 1) {
                    Text("Limite pour cette partie", style = MaterialTheme.typography.titleMedium)
                    Choice(state.limits, state.limit, actions.limitFrameRate)
                    SwitchRow(
                        "Protection contre la surchauffe", state.hud.avoidsHeat,
                        { actions.changeHud(state.hud.copy(avoidsHeat = it)) },
                        "Baisse la limite d'un cran avant que le téléphone ne se bride, puis la remonte quand il a refroidi.",
                    )
                    if (state.coolingLimit != null) {
                        Text("Limite baissée à ${state.coolingLimit} le temps de refroidir.", color = MaterialTheme.colorScheme.primary)
                    }
                }
            }
            HudPanel(state, actions.changeHud)
            Panel(Modifier.fillMaxWidth(), "Commandes") {
                SwitchRow("Manette tactile", state.showsTouchPad, { actions.toggleTouchPad() })
                FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
                    ActionButton("Clavier à l'écran", actions.openKeyboard)
                    for ((name, keys) in KEYS) ActionButton(name, { actions.press(keys) })
                }
            }
            Panel(Modifier.fillMaxWidth(), "Direct Shader Delivery") {
                Text(
                    if (state.deliversShaders) {
                        "Activé. Les shaders rencontrés maintenant seront prêts au prochain lancement."
                    } else {
                        "Désactivé pour ce jeu."
                    },
                )
                Help("Se règle avant de jouer, dans « Moteur PC ».")
            }
            if (state.findings.isNotEmpty()) {
                Panel(Modifier.fillMaxWidth(), "Direct Debug") {
                    for (finding in state.findings) {
                        Text(finding.title, style = MaterialTheme.typography.titleMedium)
                        Help(finding.advice)
                    }
                }
            }
            Closing(actions.close)
            Help("Manette : Select et Start ensemble ouvrent cette barre.")
        }
    }
}

@Composable
private fun HudPanel(state: SidebarState, change: (Hud) -> Unit) = Panel(Modifier.fillMaxWidth(), "HUD") {
    val hud = state.hud
    var isChoosing by remember { mutableStateOf(false) }
    SwitchRow("Afficher sur le jeu", hud.isShown, { change(hud.copy(isShown = it)) })
    if (!hud.isShown) return@Panel
    Choice(hudPresets, hud.measures, { change(hud.copy(measures = it)) })
    ActionButton(if (isChoosing) "Masquer les mesures" else "Choisir les mesures", { isChoosing = !isChoosing })
    if (isChoosing) {
        for (measure in Measure.entries) {
            val lines = hudLines(setOf(measure), state.smoothness, state.readings)
            SwitchRow(measure.label, measure in hud.measures, { isOn ->
                change(hud.copy(measures = if (isOn) hud.measures + measure else hud.measures - measure))
            }, helpFor(measure, lines))
        }
    }
    Text("Transparence : ${hud.transparency} %", style = MaterialTheme.typography.titleMedium)
    val slider = remember { SliderState(hud.transparency.toFloat(), steps = 9, trackRange = 0f..100f) }
    Slider(
        slider,
        {
            slider.value = it
            change(hud.copy(transparency = it.roundToInt()))
        },
        Modifier.semantics { contentDescription = "Transparence du HUD" },
    )
    Text("Position", style = MaterialTheme.typography.titleMedium)
    Choice(Corner.entries.map { it to it.label }, hud.corner, { change(hud.copy(corner = it)) })
}

/** What the measure says now, or why it says nothing. */
private fun helpFor(measure: Measure, lines: List<Pair<String, String?>>): String {
    val known = lines.filter { it.second != null }
    return when {
        known.isEmpty() -> "Ton téléphone ne donne pas cette mesure aux applications."
        measure == Measure.ChipHeat && known.size == 1 && known[0].first == "Chauffe" ->
            "Ton téléphone cache ces températures. À la place, la chauffe : ${known[0].second}. À 100 %, il se bride."
        known.size == 1 -> "En ce moment : ${known[0].second}"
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
        ActionButton("Fermer le jeu", { isAsking = true }, Modifier.fillMaxWidth())
        return
    }
    val safest = remember { FocusRequester() }
    LaunchedEffect(Unit) { safest.requestFocus() }
    Panel(Modifier.fillMaxWidth(), "Fermer le jeu ?") {
        Text("Ce que le jeu n'a pas encore sauvegardé sera perdu.")
        Row(horizontalArrangement = Arrangement.spacedBy(12.dp)) {
            ActionButton("Rester", { isAsking = false }, Modifier.focusRequester(safest))
            ActionButton("Fermer", close, isMain = true)
        }
    }
}
