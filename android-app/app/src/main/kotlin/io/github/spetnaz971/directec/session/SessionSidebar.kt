// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.
package io.github.spetnaz971.directec.session

import androidx.activity.compose.BackHandler
import androidx.compose.animation.AnimatedVisibility
import androidx.compose.animation.core.Animatable
import androidx.compose.animation.core.MutableTransitionState
import androidx.compose.animation.core.tween
import androidx.compose.animation.fadeIn
import androidx.compose.animation.slideInHorizontally
import androidx.compose.foundation.ScrollState
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.focusGroup
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.selection.selectable
import androidx.compose.foundation.selection.selectableGroup
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.key
import androidx.compose.runtime.mutableStateListOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.runtime.withFrameNanos
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusProperties
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.input.InputMode
import androidx.compose.ui.input.key.Key
import androidx.compose.ui.input.key.KeyEventType
import androidx.compose.ui.input.key.key
import androidx.compose.ui.input.key.onPreviewKeyEvent
import androidx.compose.ui.input.key.type
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.platform.LocalInputModeManager
import androidx.compose.ui.platform.LocalWindowInfo
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.text.rememberTextMeasurer
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.Density
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import io.github.spetnaz971.directec.R
import io.github.spetnaz971.directec.core.Smoothness
import io.github.spetnaz971.directec.core.Texts
import io.github.spetnaz971.directec.core.tr
import io.github.spetnaz971.directec.data.Controls
import io.github.spetnaz971.directec.data.Corner
import io.github.spetnaz971.directec.data.Finishing
import io.github.spetnaz971.directec.data.FramePreset
import io.github.spetnaz971.directec.data.Hud
import io.github.spetnaz971.directec.data.HudDesign
import io.github.spetnaz971.directec.data.KeyboardLayout
import io.github.spetnaz971.directec.data.MOST_WITHOUT_NPU
import io.github.spetnaz971.directec.data.Measure
import io.github.spetnaz971.directec.data.Readings
import io.github.spetnaz971.directec.data.TaskOrder
import io.github.spetnaz971.directec.data.Upscaler
import io.github.spetnaz971.directec.data.UpscalerState
import io.github.spetnaz971.directec.data.framePresets
import io.github.spetnaz971.directec.data.generatedImages
import io.github.spetnaz971.directec.data.hudLines
import io.github.spetnaz971.directec.data.hudPresets
import io.github.spetnaz971.directec.data.hudSizes
import io.github.spetnaz971.directec.data.isTurned
import io.github.spetnaz971.directec.ui.ActionButton
import io.github.spetnaz971.directec.ui.Emoji
import io.github.spetnaz971.directec.ui.EmojiRow
import io.github.spetnaz971.directec.ui.Help
import io.github.spetnaz971.directec.ui.LocalSounds
import io.github.spetnaz971.directec.ui.Sound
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

internal enum class Part(private val french: String? = null) {
    Pad("Boutons virtuels"),
    Touch("Commandes tactiles"),
    Assign,
    Gyroscope("Visée gyroscopique"),
    Devices("Périphériques"),
    Controller("Manette"),
    Remap("Changer un bouton"),
    Rumble("Vibrations"),
    Keyboard("Clavier"),
    Images("Opti'FrameGen"),
    Tasks("Processus"),
    Program,
    Threads("Threads"),
    Stack,
    Measures("Mesures"),
    Design("Design"),
    Size("Taille et transparence"),
    Position("Position"),
    ;

    val label: String get() = french?.let(::tr).orEmpty()

    val isPassing: Boolean get() = this in setOf(Assign, Remap, Program, Threads, Stack)
}

internal data class Spot(val part: Part, val key: String = "", val name: String = "") {
    val title: String get() = name.ifEmpty { part.label }
}

class SidebarLayout {
    internal var page by mutableStateOf(Page.Commands)
        private set

    internal val path = mutableStateListOf<Spot>()

    internal var left: Spot? = null

    internal var isEntering = false
    internal var isTurning = false

    internal var heading by mutableStateOf<String?>(null)
    internal var order by mutableStateOf(TaskOrder.Processor)
    internal var showsSystem by mutableStateOf(false)
    private val scrolls = mutableMapOf<Any, ScrollState>()

    internal fun scrollOf(place: Any): ScrollState = scrolls.getOrPut(place) { ScrollState(0) }

    internal fun open(spot: Spot) {
        scrolls -= spot
        left = null
        heading = null
        isEntering = true
        path += spot
    }

    internal fun back() {
        heading = null
        isEntering = false
        left = path.removeLastOrNull()
    }

    internal fun turnTo(page: Page) {
        heading = null
        left = null
        isEntering = false
        path.clear()
        this.page = page
    }

    internal fun turn(by: Int) {
        turnTo(Page.entries.getOrNull(page.ordinal + by) ?: return)
        isTurning = true
    }

    internal fun reopen() {
        if (page == Page.Leave) turnTo(Page.Commands)
        left = null
        isEntering = false
        while (path.lastOrNull()?.part?.isPassing == true) path.removeLastOrNull()
    }
}

@Composable
private fun Menus(page: Page, chosen: FocusRequester, onSelect: (Page) -> Unit) = BoxWithConstraints(Modifier.fillMaxWidth().selectableGroup()) {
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
                (if (isChosen) Modifier.focusRequester(chosen) else Modifier)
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
    val layout = actions.layout
    val sounds = LocalSounds.current
    BackHandler {
        if (layout.path.isEmpty()) return@BackHandler actions.resume()
        sounds?.answer(Sound.Back)
        layout.back()
    }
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

private val LEAST_HEIGHT = 430.dp

private val EDGE = 6.dp

@Composable
private fun Bar(state: SidebarState, actions: SessionActions, width: Dp) {
    val first = remember { FocusRequester() }
    val tab = remember { FocusRequester() }
    val layout = actions.layout
    val input = LocalInputModeManager.current
    LaunchedEffect(Unit) {
        layout.reopen()
        if (state.peripherals.isNotEmpty()) input.requestInputMode(InputMode.Keyboard)
        first.requestFocus()
    }
    LaunchedEffect(layout.page) {
        if (layout.isTurning) tab.requestFocus()
        layout.isTurning = false
    }
    val turned = Modifier.onPreviewKeyEvent {
        val by = when (it.key) {
            Key.ButtonL1 -> -1
            Key.ButtonR1 -> 1
            else -> return@onPreviewKeyEvent false
        }
        if (it.type == KeyEventType.KeyDown && it.nativeKeyEvent.repeatCount == 0) layout.turn(by)
        true
    }
    Surface(
        Modifier.fillMaxHeight().width(width).then(turned).testTag("sidebar"),
        color = MaterialTheme.colorScheme.background.copy(alpha = 0.95f),
        contentColor = MaterialTheme.colorScheme.onBackground,
        shape = RoundedCornerShape(topStart = 26.dp, bottomStart = 26.dp),
    ) {
        BoxWithConstraints {
            val height = maxHeight.coerceAtLeast(LEAST_HEIGHT)
            Box(Modifier.verticalScroll(rememberScrollState())) {
                Column(Modifier.fillMaxWidth().height(height).padding(8.dp, 14.dp), Arrangement.spacedBy(10.dp)) {
                    Column(Modifier.padding(horizontal = EDGE), Arrangement.spacedBy(10.dp)) {
                        Header(state)
                        Resume(actions.resume, first, hasController(state))
                        Menus(layout.page, tab, layout::turnTo)
                    }
                    Body(state, actions, Modifier.weight(1f))
                }
            }
        }
    }
}

private fun hasController(state: SidebarState) = state.peripherals.any { it.player != null }

@Composable
private fun Header(state: SidebarState) = Row(Modifier.padding(horizontal = 4.dp), Arrangement.spacedBy(10.dp), Alignment.CenterVertically) {
    val colors = MaterialTheme.colorScheme
    Text(state.name, Modifier.weight(1f), maxLines = 1, overflow = TextOverflow.Ellipsis, style = MaterialTheme.typography.titleLarge)
    Text(
        if (state.isHot) "${tr("Chaud")}  ·  ${state.phone}" else state.phone,
        color = if (state.isHot) colors.primary else colors.onSurfaceVariant, maxLines = 1, style = MaterialTheme.typography.bodySmall,
    )
}

@Composable
private fun Resume(resume: () -> Unit, first: FocusRequester, hasController: Boolean) = Box {
    ActionButton(
        tr("Reprendre"), resume, Modifier.fillMaxWidth().heightIn(min = TARGET).answering().focusRequester(first), isMain = true,
    )
    if (hasController) KeyMark("Xbox", Modifier.align(Alignment.CenterEnd).padding(end = 10.dp).clearAndSetSemantics {}, isOnMain = true)
}

@Composable
private fun Body(state: SidebarState, actions: SessionActions, modifier: Modifier) {
    val layout = actions.layout
    val spot = layout.path.lastOrNull()
    Column(modifier, Arrangement.spacedBy(6.dp)) {
        val way = remember { FocusRequester() }
        if (spot != null) WayBack(layout.heading ?: spot.title, hasController(state), way, layout::back)
        BoxWithConstraints(Modifier.weight(1f)) {
            val room = maxHeight
            key(spot ?: layout.page) {
                val inside = remember { FocusRequester() }
                Followed(layout, inside, way)
                Column(
                    Modifier.fillMaxSize().appearing().focusRequester(inside).focusGroup()
                        .verticalScroll(layout.scrollOf(spot ?: layout.page)).padding(horizontal = EDGE),
                    Arrangement.spacedBy(GAP),
                ) {
                    if (spot != null) {
                        PageOf(spot, state, actions)
                    } else {
                        when (layout.page) {
                            Page.Commands -> CommandsPage(state, layout, room)
                            Page.Performance -> PerformancePage(state, actions, room)
                            Page.Settings -> SettingsPage(state, actions, room)
                            Page.Leave -> Closing(actions)
                        }
                    }
                }
            }
        }
    }
}

@Composable
private fun Followed(layout: SidebarLayout, inside: FocusRequester, way: FocusRequester) {
    val input = LocalInputModeManager.current
    LaunchedEffect(Unit) {
        if (input.inputMode != InputMode.Keyboard) return@LaunchedEffect
        if (layout.isEntering) {
            layout.isEntering = false
            repeat(PATIENCE) {
                withFrameNanos {}
                if (inside.requestFocus()) return@LaunchedEffect
            }
            way.requestFocus()
        } else if (layout.left != null) {
            repeat(PATIENCE) {
                withFrameNanos {}
                if (layout.left == null) return@LaunchedEffect
            }
            layout.left = null
            inside.requestFocus()
        }
    }
}

private const val PATIENCE = 30

@Composable
private fun Modifier.appearing(): Modifier {
    val away = remember { Animatable(1f) }
    LaunchedEffect(Unit) { away.animateTo(0f, tween(APPEAR_MS)) }
    return graphicsLayer {
        alpha = 1 - away.value
        translationX = away.value * 14.dp.toPx()
    }
}

private const val APPEAR_MS = 140

@Composable
private fun WayBack(title: String, hasController: Boolean, way: FocusRequester, back: () -> Unit) {
    val source = remember { MutableInteractionSource() }
    val description = tr("Retour")
    Row(
        Modifier.fillMaxWidth().padding(horizontal = EDGE).heightIn(min = 50.dp).focusRequester(way)
            .focusFrame(source, MaterialTheme.shapes.medium, growth = 1f).clickable(source, null, onClickLabel = description, role = Role.Button, onClick = back)
            .padding(horizontal = 4.dp),
        Arrangement.spacedBy(10.dp),
        Alignment.CenterVertically,
    ) {
        Icon(painterResource(R.drawable.ic_back), description, Modifier.size(22.dp), tint = MaterialTheme.colorScheme.onSecondaryContainer)
        Text(title, Modifier.weight(1f), maxLines = 1, overflow = TextOverflow.Ellipsis, style = MaterialTheme.typography.titleLarge)
        if (hasController) KeyMark("B", Modifier.clearAndSetSemantics {})
    }
}

@Composable
private fun PageOf(spot: Spot, state: SidebarState, actions: SessionActions) {
    val layout = actions.layout
    when (spot.part) {
        Part.Pad -> PadPage(state, actions.controls, layout)
        Part.Touch -> TouchPage(state.controls, state.keyboard, actions.controls, layout)
        Part.Assign -> AssignPage(spot.key, state.controls, state.keyboard, actions.controls, layout)
        Part.Gyroscope -> GyroscopePage(state, actions.controls)
        Part.Devices -> DevicesPage(state, layout)
        Part.Controller -> ControllerPage(state, actions.controls, layout)
        Part.Remap -> RemapPage(state, actions.controls)
        Part.Rumble -> RumblePage(state, actions.controls)
        Part.Keyboard -> KeyboardPage(actions)
        Part.Images -> ImagesPage(state, actions.finishImages)
        Part.Tasks -> actions.tasks?.let { TasksPage(it, layout) }
        Part.Program -> actions.tasks?.let { ProgramPage(it, spot.key.toInt(), layout) }
        Part.Threads -> actions.tasks?.let { ThreadsPage(it, spot.key.toInt(), layout) }
        Part.Stack -> actions.tasks?.let { StackPage(it, spot.key.substringBefore('/').toInt(), spot.key.substringAfter('/').toInt()) }
        Part.Measures -> MeasuresPage(state, actions.changeHud)
        Part.Design -> DesignPage(state, actions.changeHud)
        Part.Size -> SizePage(state.hud, actions.changeHud)
        Part.Position -> PositionPage(state.hud, actions.changeHud)
    }
}

private val VALUES = TARGET + 24.dp

@Composable
private fun PerformancePage(state: SidebarState, actions: SessionActions, room: Dp) {
    val (hud, change) = state.hud to actions.changeHud
    val height = tileHeight(room, VALUES + GAP, rows = 2)
    if (state.isHot) {
        EmojiRow(Emoji.Hot) { Notice(tr("Téléphone chaud : une limite d'images plus basse est conseillée.")) }
    }
    BatteryAdvice(state.readings, actions.openBatterySettings)
    Column(verticalArrangement = Arrangement.spacedBy(4.dp)) {
        Heading(tr("Images par seconde, mémorisé pour ce jeu"))
        Segments(state.limits, state.limit, actions.limitFrameRate)
    }
    state.step?.let { Notice(stepLine(it)) }
    if (state.coolingLimit != null) Notice(tr("Limite baissée à {0} le temps de refroidir.", state.coolingLimit))
    Pair {
        SwitchTile(R.drawable.ic_steady, tr("Vitesse stable"), tr("Selon la chauffe"), hud.steadiesSpeed, height) { change(hud.copy(steadiesSpeed = it)) }
        SwitchTile(R.drawable.ic_heat, tr("Anti-surchauffe"), tr("{0} IPS à {1} %", 30, 95), hud.avoidsHeat, height) { change(hud.copy(avoidsHeat = it)) }
    }
    Pair {
        LinkTile(actions.layout, Part.Images, R.drawable.ic_frames, Part.Images.label, imagesLine(state), height)
        if (actions.tasks != null) {
            LinkTile(actions.layout, Part.Tasks, R.drawable.ic_tasks, Part.Tasks.label, tr("Voir et gérer"), height)
        } else {
            Spacer(Modifier.weight(1f))
        }
    }
    Explained(tr("Vitesse stable"), tr("Ajuste progressivement la limite d'images selon la chauffe. Sous 45 images par seconde, Opti'FrameGen compense."))
    Explained(tr("Protection contre la surchauffe"), tr("À 95 % de chauffe, limite le jeu à 30 images par seconde. La limite remonte par paliers après refroidissement."))
}

@Composable
private fun Explained(title: String, text: String) = Column(Modifier.padding(horizontal = 4.dp)) {
    Text(title, style = MaterialTheme.typography.titleSmall)
    Help(text)
}

private fun imagesLine(state: SidebarState): String {
    val images = state.step?.images ?: state.finishing.possible(state.hasNpu).images
    val name = generatedImages.first { it.first == images }.second
    return if (images == 1) name else "$name, ${framePresets.first { it.first == state.finishing.preset }.second}"
}

private fun stepLine(step: Step): String =
    if (step.images == 1) tr("Limite de {0} pour garder une vitesse stable.", step.limit)
    else tr("{0} images par seconde, dont {1} calculées par le jeu.", step.limit, step.drawn)

@Composable
private fun BatteryAdvice(readings: Readings, openSettings: () -> Unit) {
    val heat = readings.battery?.takeIf { readings.isPlugged && it >= HOT_BATTERY } ?: return
    Column(Modifier.padding(horizontal = 4.dp)) {
        Text(tr("Batterie à {0} °C pendant la charge", "%.0f".format(Texts.locale, heat)), style = MaterialTheme.typography.titleMedium)
        Help(tr("Active la charge directe si le téléphone la propose, ou débranche le chargeur."))
    }
    ActionButton(tr("Réglages de la batterie"), openSettings, Modifier.fillMaxWidth().heightIn(min = TARGET))
}

@Composable
private fun ImagesPage(state: SidebarState, change: (Finishing) -> Unit) {
    val (finishing, hasNpu) = state.finishing to state.hasNpu
    val images = finishing.possible(hasNpu).images
    Segments(generatedImages, images, { change(finishing.copy(images = it)) }, isEnabled = { hasNpu || it <= MOST_WITHOUT_NPU })
    if (!hasNpu) Notice(tr("Ce téléphone n'a pas de NPU compatible."))
    Heading(tr("Préréglage"))
    Segments(framePresets, finishing.preset, { change(finishing.with(it, state.gpu)) })
    if (hasNpu) LoadedRow(tr("Flux optique"), tr("{0} %", finishing.preset.flow))
    LoadedRow(tr("Modèle d'Upscaler"), modelOf(finishing.upscaler, state.upscaler))
    Help(whyModel(finishing.upscaler, state.upscaler) ?: textOf(finishing.preset), Modifier.padding(horizontal = 4.dp))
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
private fun SettingsPage(state: SidebarState, actions: SessionActions, room: Dp) {
    val (hud, layout) = state.hud to actions.layout
    SwitchCard(tr("Afficher sur le jeu"), hud.isShown, { actions.changeHud(hud.copy(isShown = it)) })
    if (!hud.isShown) return
    Segments(hudPresets, hud.measures, { actions.changeHud(hud.copy(measures = it)) })
    val height = tileHeight(room, (TARGET + GAP) * 2, rows = 2)
    val way = if (isTurned(state)) tr("Horizontal") else tr("Vertical")
    Pair {
        LinkTile(layout, Part.Measures, R.drawable.ic_measures, Part.Measures.label, tr("{0} sur {1}", hud.measures.size, Measure.entries.size), height)
        LinkTile(layout, Part.Design, R.drawable.ic_design, Part.Design.label, "${hud.design.label}, ${way.lowercase(Texts.locale)}", height)
    }
    Pair {
        LinkTile(layout, Part.Size, R.drawable.ic_size, tr("Taille"), tr("{0} %, transp. {1} %", hud.size, hud.transparency), height)
        LinkTile(layout, Part.Position, R.drawable.ic_place, Part.Position.label, if (hud.place == null) hud.corner.label else tr("Libre"), height)
    }
}

private fun isTurned(state: SidebarState) = state.hud.isTurned(hudLines(state.hud.measures, state.smoothness, state.readings).size)

@Composable
private fun MeasuresPage(state: SidebarState, change: (Hud) -> Unit) {
    val hud = state.hud
    for (measure in Measure.entries) {
        val lines = hudLines(setOf(measure), state.smoothness, state.readings)
        SwitchCard(measure.label, measure in hud.measures, { isOn ->
            change(hud.copy(measures = if (isOn) hud.measures + measure else hud.measures - measure))
        }, helpFor(measure, lines))
    }
}

@Composable
private fun DesignPage(state: SidebarState, change: (Hud) -> Unit) {
    val hud = state.hud
    Segments(HudDesign.entries.map { it to it.label }, hud.design, { change(hud.copy(design = it)) })
    Heading(tr("Orientation"))
    Segments(listOf(false to tr("Vertical"), true to tr("Horizontal")), isTurned(state), { change(hud.copy(isHorizontal = it)) })
}

@Composable
private fun SizePage(hud: Hud, change: (Hud) -> Unit) {
    SliderCard(tr("Taille"), hud.size, hudSizes, 10, { change(hud.copy(size = it)) }, tr("Taille du HUD"))
    SliderCard(tr("Transparence"), hud.transparency, 0..100, 10, { change(hud.copy(transparency = it)) }, tr("Transparence du HUD"))
    ByHand()
}

@Composable
private fun PositionPage(hud: Hud, change: (Hud) -> Unit) {
    val corner = hud.corner.takeIf { hud.place == null }
    Grid(Corner.entries, columns = 2) { Cell(it.label, it == corner) { change(hud.copy(corner = it, place = null)) } }
    ByHand()
}

@Composable
private fun ByHand() = Help(
    tr("Pendant la partie : touche le HUD pour le tourner, glisse pour le placer, pince pour le redimensionner."), Modifier.padding(horizontal = 4.dp),
)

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
    Column(Modifier.padding(horizontal = 4.dp, vertical = 6.dp), Arrangement.spacedBy(4.dp)) {
        Text(tr("Fermer le jeu ?"), style = MaterialTheme.typography.titleLarge)
        Help(tr("Toute progression non sauvegardée sera perdue."))
    }
    Pair {
        ActionButton(tr("Rester"), actions.resume, Modifier.weight(1f).heightIn(min = TARGET))
        ActionButton(tr("Fermer"), actions.close, Modifier.weight(1f).heightIn(min = TARGET), isHarmful = true)
    }
}
