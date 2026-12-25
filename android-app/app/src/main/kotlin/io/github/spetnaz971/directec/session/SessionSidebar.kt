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
import androidx.compose.foundation.layout.BoxWithConstraints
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
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.mutableStateSetOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusProperties
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.input.InputMode
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.platform.LocalInputModeManager
import androidx.compose.ui.platform.LocalWindowInfo
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.rememberTextMeasurer
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.Density
import androidx.compose.ui.unit.Dp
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
import io.github.spetnaz971.directec.data.FramePreset
import io.github.spetnaz971.directec.data.Hud
import io.github.spetnaz971.directec.data.HudDesign
import io.github.spetnaz971.directec.data.KeyboardLayout
import io.github.spetnaz971.directec.data.Measure
import io.github.spetnaz971.directec.data.Readings
import io.github.spetnaz971.directec.data.Upscaler
import io.github.spetnaz971.directec.data.UpscalerState
import io.github.spetnaz971.directec.data.framePresets
import io.github.spetnaz971.directec.data.generatedImages
import io.github.spetnaz971.directec.data.hudLines
import io.github.spetnaz971.directec.data.hudPresets
import io.github.spetnaz971.directec.data.hudSizes
import io.github.spetnaz971.directec.data.isTurned
import io.github.spetnaz971.directec.ui.ActionButton
import io.github.spetnaz971.directec.ui.Choice
import io.github.spetnaz971.directec.ui.Emoji
import io.github.spetnaz971.directec.ui.EmojiRow
import io.github.spetnaz971.directec.ui.Fold
import io.github.spetnaz971.directec.ui.Help
import io.github.spetnaz971.directec.ui.Panel
import io.github.spetnaz971.directec.ui.SliderRow
import io.github.spetnaz971.directec.ui.SwitchRow
import io.github.spetnaz971.directec.ui.answering
import io.github.spetnaz971.directec.ui.focusFrame

data class SidebarState(
    val name: String,
    val smoothness: Smoothness,
    val phone: String,
    val isHot: Boolean,
    val hud: Hud,
    val readings: Readings,
    val showsTouchPad: Boolean,
    val limits: List<Pair<Int, String>>,
    val limit: Int,
    val coolingLimit: Int?,
    val deliversShaders: Boolean,
    val findings: List<Finding>,
    val controls: Controls = Controls(),
    val peripherals: List<Peripheral> = emptyList(),
    val canAllowRumble: Boolean = false,
    val hasGyroscope: Boolean = false,
    val keyboard: KeyboardLayout = KeyboardLayout.French,
    val awaited: Int? = null,
    val finishing: Finishing = Finishing(),
    val hasNpu: Boolean = true,
    val gpu: String = "",
    val upscaler: UpscalerState? = null,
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

internal enum class Part(private val french: String) {
    Pad("Boutons virtuels"),
    Gyroscope("Visée gyroscopique"),
    Devices("Périphériques"),
    Controller("Manette"),
    Rumble("Vibrations"),
    Keyboard("Clavier"),
    Smoothness("Fluidité"),
    Images("Opti'FrameGen"),
    Debug("Direct Debug"),
    Tasks("Gestionnaire de processus"),
    Hud("HUD"),
    Shaders("Direct Shaders Delivery"),
    ;

    val label: String get() = tr(french)
}

class SidebarLayout {
    internal var page by mutableStateOf(Page.Commands)
    internal val open = mutableStateSetOf(Part.Pad, Part.Smoothness, Part.Debug, Part.Hud)
}

@Composable
internal fun Section(layout: SidebarLayout, part: Part, content: @Composable ColumnScope.() -> Unit) {
    Panel(Modifier.fillMaxWidth(), room = PANEL_ROOM) {
        Fold(
            part.label, part in layout.open, { if (it) layout.open += part else layout.open -= part },
            MaterialTheme.typography.titleLarge, content = content,
        )
    }
}

@Composable
private fun Menus(page: Page, onSelect: (Page) -> Unit) = BoxWithConstraints(Modifier.fillMaxWidth().selectableGroup()) {
    val colors = MaterialTheme.colorScheme
    val style = MaterialTheme.typography.labelMedium.copy(fontSize = 13.sp, letterSpacing = 0.sp)
    val measurer = rememberTextMeasurer()
    val labels = Page.entries.map { it.label }
    val gap = 2.dp
    val side = 6.dp
    val (size, widths) = with(LocalDensity.current) {
        val wanted = labels.map { measurer.measure(it, style, softWrap = false).size.width.toDp() }
        val room = maxWidth - gap * (labels.size - 1) - side * 2 * labels.size
        val shrink = (room / wanted.fold(0.dp, Dp::plus)).coerceAtMost(1f)
        val rest = (room - wanted.fold(0.dp, Dp::plus) * shrink) / labels.size
        style.fontSize * shrink * 0.98f to wanted.map { it * shrink + rest + side * 2 }
    }
    Row(horizontalArrangement = Arrangement.spacedBy(gap)) {
        for ((one, width) in Page.entries.zip(widths)) {
            val source = remember { MutableInteractionSource() }
            val isChosen = one == page
            val color = if (isChosen) colors.onSecondaryContainer else colors.onSurfaceVariant
            Column(
                Modifier
                    .width(width)
                    .focusFrame(source, MaterialTheme.shapes.small, growth = 1f)
                    .background(if (isChosen) colors.secondaryContainer else Color.Transparent, MaterialTheme.shapes.small)
                    .selectable(isChosen, source, null, role = Role.Tab) { onSelect(one) }
                    .padding(vertical = 8.dp),
                Arrangement.spacedBy(4.dp),
                Alignment.CenterHorizontally,
            ) {
                Icon(painterResource(one.icon), null, Modifier.size(22.dp), tint = color)
                Text(one.label, color = color, style = style.copy(fontSize = size), maxLines = 1, softWrap = false)
            }
        }
    }
}

internal fun barScale(width: Float): Float = (width / COMFORTABLE_WIDTH).coerceIn(SMALLEST_SCALE, 1f)

@Composable
fun SessionSidebar(state: SidebarState, actions: SessionActions) {
    BackHandler(onBack = actions.resume)
    val visibility = remember { MutableTransitionState(false).apply { targetState = true } }
    Box(Modifier.fillMaxSize()) {
        AnimatedVisibility(visibility, enter = fadeIn()) {
            Box(
                Modifier
                    .fillMaxSize()
                    .background(Brush.horizontalGradient(listOf(Color.Transparent, Color.Black.copy(alpha = 0.7f))))
                    .focusProperties { canFocus = false }
                    .clickable(interactionSource = null, indication = null, onClick = actions.resume),
            )
        }
        AnimatedVisibility(visibility, Modifier.align(Alignment.CenterEnd), enter = slideInHorizontally { it }) {
            val density = LocalDensity.current
            val window = LocalWindowInfo.current.containerSize
            val isWide = window.width >= window.height
            val width = with(density) { (window.width * if (isWide) BAR_SHARE else UPRIGHT_SHARE).toDp() }
            val scale = barScale(width.value)
            val letters = density.fontScale * (1 + 1 / scale) / 2
            CompositionLocalProvider(LocalDensity provides Density(density.density * scale, letters)) {
                Bar(state, actions, width / scale)
            }
        }
    }
}

internal const val BAR_SHARE = 0.321f
private const val UPRIGHT_SHARE = 0.75f
private const val COMFORTABLE_WIDTH = 350f
private const val SMALLEST_SCALE = 0.7f
private val PANEL_ROOM = 14.dp

@Composable
private fun Bar(state: SidebarState, actions: SessionActions, width: Dp) {
    val first = remember { FocusRequester() }
    val layout = actions.layout
    val input = LocalInputModeManager.current
    LaunchedEffect(Unit) {
        if (state.peripherals.isNotEmpty()) input.requestInputMode(InputMode.Keyboard)
        first.requestFocus()
        if (layout.page == Page.Leave) layout.page = Page.Commands
    }
    Surface(
        Modifier.fillMaxHeight().width(width).testTag("sidebar"),
        color = MaterialTheme.colorScheme.background.copy(alpha = 0.95f),
        contentColor = MaterialTheme.colorScheme.onBackground,
        shape = RoundedCornerShape(topStart = 26.dp, bottomStart = 26.dp),
    ) {
        Column(Modifier.verticalScroll(rememberScrollState()).padding(12.dp), Arrangement.spacedBy(12.dp)) {
            Column(verticalArrangement = Arrangement.spacedBy(4.dp)) {
                Text(state.name, style = MaterialTheme.typography.titleLarge, maxLines = 1, overflow = TextOverflow.Ellipsis)
                Help(state.phone)
                if (state.isHot) {
                    EmojiRow(Emoji.Hot) {
                        Text(tr("Téléphone chaud : une limite d'images plus basse est conseillée."), color = MaterialTheme.colorScheme.primary)
                    }
                }
            }
            ActionButton(tr("Reprendre"), actions.resume, Modifier.fillMaxWidth().answering().focusRequester(first), isMain = true)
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
        Heading(tr("Images par seconde"))
        Choice(state.limits, state.limit, actions.limitFrameRate)
        Help(tr("Mémorisé pour ce jeu."))
        SwitchRow(
            tr("Vitesse stable"), state.hud.steadiesSpeed,
            { actions.changeHud(state.hud.copy(steadiesSpeed = it)) },
            if (state.hasNpu) {
                tr("Ajuste progressivement la limite d'images selon la chauffe. Sous 45 images par seconde, Opti'FrameGen compense.")
            } else {
                tr("Ajuste progressivement la limite d'images selon la chauffe.")
            },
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
    Section(actions.layout, Part.Images) { ImagesPanel(state, actions.finishImages) }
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

@Composable
private fun BatteryAdvice(readings: Readings, openSettings: () -> Unit) {
    val heat = readings.battery?.takeIf { readings.isPlugged && it >= HOT_BATTERY } ?: return
    Text(tr("Batterie à {0} °C pendant la charge", "%.0f".format(Texts.locale, heat)), style = MaterialTheme.typography.titleMedium)
    Help(tr("Active la charge directe si le téléphone la propose, ou débranche le chargeur."))
    ActionButton(tr("Réglages de la batterie"), openSettings)
}

@Composable
private fun LoadedRow(label: String, value: String) = Row(Modifier.fillMaxWidth(), Arrangement.spacedBy(12.dp)) {
    val style = MaterialTheme.typography.bodyMedium
    Text(label, color = MaterialTheme.colorScheme.onSurfaceVariant, style = style)
    Text(value, Modifier.weight(1f), fontWeight = FontWeight.Medium, textAlign = TextAlign.End, style = style)
}

@Composable
private fun ImagesPanel(state: SidebarState, change: (Finishing) -> Unit) {
    val (finishing, hasNpu) = state.finishing to state.hasNpu
    val images = finishing.images.takeIf { hasNpu } ?: 1
    Choice(generatedImages, images, { change(finishing.copy(images = it)) }, isEnabled = { hasNpu || it == 1 })
    if (!hasNpu) Text(tr("Ce téléphone n'a pas de NPU compatible."), color = MaterialTheme.colorScheme.primary)
    Text(tr("Préréglage"), style = MaterialTheme.typography.titleSmall, color = MaterialTheme.colorScheme.onSurfaceVariant)
    Choice(framePresets, finishing.preset, { change(finishing.with(it, state.gpu)) })
    HorizontalDivider()
    if (hasNpu) LoadedRow(tr("Flux optique"), tr("{0} %", finishing.preset.flow))
    LoadedRow(tr("Modèle d'Upscaler"), modelOf(finishing.upscaler, state.upscaler))
    Help(whyModel(finishing.upscaler, state.upscaler) ?: textOf(finishing.preset))
}

private fun modelOf(wanted: Upscaler?, state: UpscalerState?): String {
    val running = Upscaler.named(state?.model) ?: return wanted?.label ?: tr("Désactivé")
    val isPreparing = wanted != null && state?.choice != wanted.setting
    if (!isPreparing) return running.label
    return "${running.label} →".replace(' ', NO_BREAK) + " " + wanted.label.replace(' ', NO_BREAK)
}

private fun whyModel(wanted: Upscaler?, state: UpscalerState?): String? = when {
    wanted == null || state == null || state.model == wanted.setting && state.choice == wanted.setting -> null
    state.choice != wanted.setting -> tr("Le modèle se prépare, le jeu continue.")
    state.direct3d < DIRECTX_12 -> tr("FSR demande un jeu DirectX 12 : SGSR 2 reste actif.")
    state.model == Upscaler.Fsr31.setting -> tr("Ce GPU n'accepte pas FSR 4.1.2 Lite : FSR 3.1 reste actif.")
    else -> tr("FSR ne répond pas : SGSR 2 reste actif. Il s'installe dans « Composants ».")
}

private const val DIRECTX_12 = 12
private const val NO_BREAK = '\u00A0'

private fun textOf(preset: FramePreset): String = when (preset) {
    FramePreset.Eco -> tr("Le plus économe : modèle choisi selon le SoC.")
    FramePreset.Balanced -> tr("Recommandé.")
    FramePreset.Sharp -> tr("Suivi plus fin, moins d'images fantômes.")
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
    Heading(tr("Design"))
    Choice(HudDesign.entries.map { it to it.label }, hud.design, { change(hud.copy(design = it)) })
    Heading(tr("Orientation"))
    val count = hudLines(hud.measures, state.smoothness, state.readings).size
    Choice(listOf(false to tr("Vertical"), true to tr("Horizontal")), hud.isTurned(count), { change(hud.copy(isHorizontal = it)) })
    SliderRow(tr("Taille"), hud.size, hudSizes, 10, { change(hud.copy(size = it)) }, tr("Taille du HUD"))
    SliderRow(tr("Transparence"), hud.transparency, 0..100, 10, { change(hud.copy(transparency = it)) }, tr("Transparence du HUD"))
    Heading(tr("Position"))
    val corner = hud.corner.takeIf { hud.place == null }
    Choice(Corner.entries.map { it to it.label }, corner, { change(hud.copy(corner = it, place = null)) })
    Help(tr("Pendant la partie : touche le HUD pour le tourner, glisse pour le placer, pince pour le redimensionner."))
}

@Composable
private fun Heading(text: String) = Text(text, color = MaterialTheme.colorScheme.onSurfaceVariant, style = MaterialTheme.typography.titleSmall)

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
private fun Closing(actions: SessionActions) {
    Panel(Modifier.fillMaxWidth(), tr("Fermer le jeu ?"), PANEL_ROOM) {
        Text(tr("Toute progression non sauvegardée sera perdue."))
        Row(horizontalArrangement = Arrangement.spacedBy(12.dp)) {
            ActionButton(tr("Rester"), actions.resume)
            ActionButton(tr("Fermer"), actions.close, isMain = true)
        }
    }
}
