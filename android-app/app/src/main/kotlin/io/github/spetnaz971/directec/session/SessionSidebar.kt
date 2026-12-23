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
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.selection.selectable
import androidx.compose.foundation.selection.selectableGroup
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.TextAutoSize
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.mutableStateSetOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.rotate
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusProperties
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.input.InputMode
import androidx.compose.ui.platform.LocalInputModeManager
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.semantics.stateDescription
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import io.github.spetnaz971.directec.R
import io.github.spetnaz971.directec.core.Finding
import io.github.spetnaz971.directec.core.Smoothness
import io.github.spetnaz971.directec.core.Texts
import io.github.spetnaz971.directec.core.tr
import io.github.spetnaz971.directec.core.trCore
import io.github.spetnaz971.directec.data.Controls
import io.github.spetnaz971.directec.data.Corner
import io.github.spetnaz971.directec.data.Finishing
import io.github.spetnaz971.directec.data.Hud
import io.github.spetnaz971.directec.data.KeyboardLayout
import io.github.spetnaz971.directec.data.Measure
import io.github.spetnaz971.directec.data.Readings
import io.github.spetnaz971.directec.data.generatedImages
import io.github.spetnaz971.directec.data.hudLines
import io.github.spetnaz971.directec.data.hudPresets
import io.github.spetnaz971.directec.data.sharpnesses
import io.github.spetnaz971.directec.ui.ActionButton
import io.github.spetnaz971.directec.ui.Choice
import io.github.spetnaz971.directec.ui.Emoji
import io.github.spetnaz971.directec.ui.EmojiRow
import io.github.spetnaz971.directec.ui.Help
import io.github.spetnaz971.directec.ui.Panel
import io.github.spetnaz971.directec.ui.SliderRow
import io.github.spetnaz971.directec.ui.SwitchRow
import io.github.spetnaz971.directec.ui.focusFrame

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
    /** The rate at which the phone holds the screen, lower than what was asked for. */
    val heldRate: Int? = null,
    val deliversShaders: Boolean,
    val findings: List<Finding>,
    val controls: Controls = Controls(),
    val peripherals: List<Peripheral> = emptyList(),
    val hasGyroscope: Boolean = false,
    val keyboard: KeyboardLayout = KeyboardLayout.French,
    /** The button of the game waiting for one of the controller. */
    val awaited: Int? = null,
    val finishing: Finishing = Finishing(),
    /** What [SteadySpeed] gives up for now. */
    val step: Step? = null,
)

internal enum class Page(private val french: String, val icon: Int) {
    Commands("Commandes", R.drawable.ic_games),
    Performance("Performances", R.drawable.ic_speed),
    Settings("Réglages", R.drawable.ic_options),
    Leave("Quitter", R.drawable.ic_exit),
    ;

    val label: String get() = tr(french)
}

/** What can be unfolded in a menu. */
internal enum class Part(private val french: String) {
    Pad("Boutons virtuels"),
    Gyroscope("Visée gyroscopique"),
    Devices("Périphériques"),
    Controller("Manette"),
    Rumble("Vibrations"),
    Keyboard("Clavier"),
    Smoothness("Fluidité"),
    Images("Opti'FrameGen et agrandissement"),
    Debug("Direct Debug"),
    Tasks("Gestionnaire de processus"),
    Hud("HUD"),
    Shaders("Direct Shaders Delivery"),
    ;

    val label: String get() = tr(french)
}

/** What the player unfolded, kept while the side bar is closed. */
class SidebarLayout {
    internal var page by mutableStateOf(Page.Commands)
    internal val open = mutableStateSetOf(Part.Pad, Part.Smoothness, Part.Debug, Part.Hud)
}

/** Folds under its title, so that the bar only shows what is needed. */
@Composable
internal fun Section(layout: SidebarLayout, part: Part, content: @Composable ColumnScope.() -> Unit) {
    val isOpen = part in layout.open
    val source = remember { MutableInteractionSource() }
    val state = if (isOpen) tr("Ouvert") else tr("Replié")
    Panel(Modifier.fillMaxWidth()) {
        Row(
            Modifier
                .fillMaxWidth()
                .focusFrame(source, MaterialTheme.shapes.small, growth = 1f)
                .clickable(source, null, role = Role.Button) { if (isOpen) layout.open -= part else layout.open += part }
                .semantics { stateDescription = state },
            verticalAlignment = Alignment.CenterVertically,
        ) {
            Text(part.label, Modifier.weight(1f), style = MaterialTheme.typography.titleLarge)
            Icon(
                painterResource(R.drawable.ic_next), null, Modifier.size(24.dp).rotate(if (isOpen) -90f else 90f),
                tint = MaterialTheme.colorScheme.primary,
            )
        }
        if (isOpen) content()
    }
}

/** All four fit, in any language. */
@Composable
private fun Menus(page: Page, onSelect: (Page) -> Unit) = Row(Modifier.fillMaxWidth().selectableGroup(), Arrangement.spacedBy(6.dp)) {
    val colors = MaterialTheme.colorScheme
    for (one in Page.entries) {
        val source = remember { MutableInteractionSource() }
        val isChosen = one == page
        val color = if (isChosen) colors.onPrimary else colors.onSurface
        Column(
            Modifier
                .weight(1f)
                .focusFrame(source, MaterialTheme.shapes.small, growth = 1f)
                .background(if (isChosen) colors.primary else colors.surfaceContainerHigh, MaterialTheme.shapes.small)
                .selectable(isChosen, source, null, role = Role.Tab) { onSelect(one) }
                .padding(horizontal = 4.dp, vertical = 8.dp),
            Arrangement.spacedBy(4.dp),
            Alignment.CenterHorizontally,
        ) {
            Icon(painterResource(one.icon), null, Modifier.size(24.dp), tint = color)
            Text(
                one.label, color = color, style = MaterialTheme.typography.labelMedium, maxLines = 1,
                autoSize = TextAutoSize.StepBased(9.sp, 13.sp, 0.5.sp),
            )
        }
    }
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
                    // A controller would stop there, without seeing where it is.
                    .focusProperties { canFocus = false }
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
    val layout = actions.layout
    val input = LocalInputModeManager.current
    LaunchedEffect(Unit) {
        // After a touch, nothing can be reached with a controller until Android is told of it.
        if (state.peripherals.isNotEmpty()) input.requestInputMode(InputMode.Keyboard)
        first.requestFocus()
        // Nobody opens the bar twice in a row to leave.
        if (layout.page == Page.Leave) layout.page = Page.Commands
    }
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
                        Text(tr("Téléphone chaud : une limite d'images plus basse est conseillée."), color = MaterialTheme.colorScheme.primary)
                    }
                }
            }
            ActionButton(tr("Reprendre"), actions.resume, Modifier.fillMaxWidth().focusRequester(first), isMain = true)
            Menus(layout.page) { layout.page = it }
            when (layout.page) {
                Page.Commands -> CommandsPage(state, actions)
                Page.Performance -> PerformancePage(state, actions)
                Page.Settings -> SettingsPage(state, actions)
                Page.Leave -> Closing(actions)
            }
            Help(tr("Manette : Select + Start ouvre cette barre."))
        }
    }
}

@Composable
private fun PerformancePage(state: SidebarState, actions: SessionActions) {
    Section(actions.layout, Part.Smoothness) {
        Row(Modifier.fillMaxWidth(), Arrangement.SpaceBetween) {
            Figure("%.0f".format(Texts.locale, state.smoothness.fps), tr("images/s"))
            Figure("%.0f".format(Texts.locale, state.smoothness.onePercentLow), tr("1 % les plus lentes"))
            Figure("%.1f ms".format(Texts.locale, state.smoothness.worstMs), tr("pire image"))
        }
        Text(tr("Images par seconde"), style = MaterialTheme.typography.titleMedium)
        Choice(state.limits, state.limit, actions.limitFrameRate)
        Help(tr("Mémorisé pour ce jeu."))
        if (state.heldRate != null) {
            Text(tr("Écran limité à {0} Hz par le téléphone. À régler dans son espace de jeu.", state.heldRate), color = MaterialTheme.colorScheme.primary)
        }
        SwitchRow(
            tr("Vitesse stable"), state.hud.steadiesSpeed,
            { actions.changeHud(state.hud.copy(steadiesSpeed = it)) },
            tr("Ajuste progressivement la limite d'images selon la chauffe. Sous 45 images par seconde, Opti'FrameGen compense."),
        )
        state.step?.let { Text(stepLine(it), color = MaterialTheme.colorScheme.primary) }
        BatteryAdvice(state.readings, actions.openBatterySettings)
        SwitchRow(
            tr("Protection contre la surchauffe"), state.hud.avoidsHeat,
            { actions.changeHud(state.hud.copy(avoidsHeat = it)) },
            tr("À 95 % de chauffe, limite le jeu à 30 images par seconde. La limite remonte par paliers après refroidissement."),
        )
        if (state.coolingLimit != null) {
            Text(tr("Limite baissée à {0} le temps de refroidir.", state.coolingLimit), color = MaterialTheme.colorScheme.primary)
        }
    }
    Section(actions.layout, Part.Images) { ImagesPanel(state.finishing, actions.finishImages) }
    if (state.findings.isNotEmpty()) {
        Section(actions.layout, Part.Debug) {
            for (finding in state.findings) {
                Text(trCore(finding.title), style = MaterialTheme.typography.titleMedium)
                Help(tr(finding.advice))
            }
        }
    }
    actions.tasks?.let { Section(actions.layout, Part.Tasks) { TasksPanel(it, actions.resume) } }
}

private fun stepLine(step: Step): String =
    if (step.images == 1) tr("Limite de {0} pour garder une vitesse stable.", step.limit)
    else tr("{0} images par seconde, dont {1} calculées par le jeu.", step.limit, step.drawn)

/** No application may stop the charge: the phone itself can, on some models. */
@Composable
private fun BatteryAdvice(readings: Readings, openSettings: () -> Unit) {
    val heat = readings.battery?.takeIf { readings.isPlugged && it >= HOT_BATTERY } ?: return
    Text(tr("Batterie à {0} °C pendant la charge", "%.0f".format(Texts.locale, heat)), style = MaterialTheme.typography.titleMedium)
    Help(tr("Active la charge directe si le téléphone la propose, ou débranche le chargeur."))
    ActionButton(tr("Réglages de la batterie"), openSettings)
}

@Composable
private fun ImagesPanel(finishing: Finishing, change: (Finishing) -> Unit) {
    Text("Opti'FrameGen", style = MaterialTheme.typography.titleMedium)
    Choice(generatedImages, finishing.images, { change(finishing.copy(images = it)) })
    SwitchRow(
        tr("Agrandissement net"), finishing.isEnlarged,
        { change(finishing.copy(isEnlarged = it)) },
        tr("Affine les contours de l'image agrandie."),
    )
    if (finishing.isEnlarged) {
        Text(tr("Netteté"), style = MaterialTheme.typography.titleMedium)
        Choice(sharpnesses, finishing.sharpness, { change(finishing.copy(sharpness = it)) })
    }
    Help(tr("Conservé pour ce jeu. L'image peut se figer un instant."))
}

@Composable
private fun SettingsPage(state: SidebarState, actions: SessionActions) {
    Section(actions.layout, Part.Hud) { HudPanel(state, actions.changeHud) }
    Section(actions.layout, Part.Shaders) {
        Text(
            if (state.deliversShaders) {
                tr("Activé. Les nouveaux shaders seront prêts au prochain lancement.")
            } else {
                tr("Désactivé pour ce jeu.")
            },
        )
        Help(tr("Se règle avant de jouer, dans « Moteur PC »."))
    }
}

@Composable
private fun HudPanel(state: SidebarState, change: (Hud) -> Unit) {
    val hud = state.hud
    var isChoosing by remember { mutableStateOf(false) }
    SwitchRow(tr("Afficher sur le jeu"), hud.isShown, { change(hud.copy(isShown = it)) })
    if (!hud.isShown) return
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
    val corner = hud.corner.takeIf { hud.place == null }
    Choice(Corner.entries.map { it to it.label }, corner, { change(hud.copy(corner = it, place = null)) })
    Help(tr("Pendant la partie, faites glisser le HUD pour le placer."))
}

/** What the measure says now, or why it says nothing. */
private fun helpFor(measure: Measure, lines: List<Pair<String, String?>>): String {
    val known = lines.filter { it.second != null }
    return when {
        known.isEmpty() -> tr("Mesure non fournie par ce téléphone.")
        measure == Measure.ChipHeat && known.size == 1 && known[0].first == tr("Chauffe") ->
            tr("Températures non fournies par ce téléphone. Chauffe : {0} (bridage à 100 %).", known[0].second)
        known.size == 1 -> tr("Actuellement : {0}", known[0].second)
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
private fun Closing(actions: SessionActions) {
    Panel(Modifier.fillMaxWidth(), tr("Fermer le jeu ?")) {
        Text(tr("Toute progression non sauvegardée sera perdue."))
        Row(horizontalArrangement = Arrangement.spacedBy(12.dp)) {
            ActionButton(tr("Rester"), actions.resume)
            ActionButton(tr("Fermer"), actions.close, isMain = true)
        }
    }
}
