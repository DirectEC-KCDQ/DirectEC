// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.
package io.github.spetnaz971.directec.session

import androidx.activity.compose.BackHandler
import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.gestures.detectDragGestures
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.padding
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.IntOffset
import androidx.compose.ui.unit.dp
import io.github.spetnaz971.directec.R
import io.github.spetnaz971.directec.core.tr
import io.github.spetnaz971.directec.data.RumbleTarget
import io.github.spetnaz971.directec.ui.ActionButton
import io.github.spetnaz971.directec.ui.Help
import kotlin.math.roundToInt

@Composable
internal fun CommandsPage(state: SidebarState, layout: SidebarLayout, room: Dp) {
    val controls = state.controls
    val height = tileHeight(room, 0.dp, rows = 3)
    Pair {
        val isShown = state.showsTouchPad && state.peripherals.none { it.player != null }
        val pad = if (isShown) tr("Affichés, {0} %", controls.padOpacity) else tr("Masqués")
        LinkTile(layout, Part.Pad, R.drawable.ic_pad, Part.Pad.label, pad, height)
        val aim = if (!state.hasGyroscope) tr("Absent") else if (controls.aimsByGyro) tr("Activé") else tr("Désactivé")
        LinkTile(layout, Part.Gyroscope, R.drawable.ic_gyroscope, tr("Gyroscope"), aim, height)
    }
    Pair {
        val count = state.peripherals.size
        val devices = if (count == 0) tr("Aucun") else tr(count, "{0} connecté|{0} connectés")
        LinkTile(layout, Part.Devices, R.drawable.ic_devices, Part.Devices.label, devices, height)
        LinkTile(layout, Part.Controller, R.drawable.ic_games, Part.Controller.label, controllerLine(state), height)
    }
    Pair {
        val rumble = controls.rumble.label + if (controls.rumble == RumbleTarget.Off) "" else ", ${tr("{0} %", controls.rumbleStrength)}"
        LinkTile(layout, Part.Rumble, R.drawable.ic_vibration, Part.Rumble.label, rumble, height)
        LinkTile(layout, Part.Keyboard, R.drawable.ic_keyboard, Part.Keyboard.label, tr("Ouvrir, coller"), height)
    }
}

private fun controllerLine(state: SidebarState): String {
    val pad = state.peripherals.find { it.player != null } ?: return tr("Non connectée")
    return listOfNotNull(tr("Joueur {0}", pad.player), pad.battery?.let { tr("{0} %", it) }).joinToString(", ")
}

private val WHOLE = Modifier.fillMaxWidth().heightIn(min = TARGET)

@Composable
private fun Advice(text: String) = Help(text, Modifier.padding(horizontal = 4.dp))

@Composable
internal fun PadPage(state: SidebarState, actions: ControlActions, layout: SidebarLayout) {
    val controls = state.controls
    val hasController = state.peripherals.any { it.player != null }
    SwitchCard(
        tr("Afficher les boutons"), state.showsTouchPad, { actions.change(controls.copy(showsPad = it)) },
        if (hasController) tr("Masqués tant qu'une manette est branchée.") else null,
    )
    if (state.showsTouchPad) {
        SliderCard(tr("Opacité"), controls.padOpacity, 20..100, 10, { actions.change(controls.copy(padOpacity = it)) }, tr("Opacité des boutons"))
    }
    SliderCard(
        tr("Souris virtuelle"), controls.mouseSpeed, 20..300, 20, { actions.change(controls.copy(mouseSpeed = it)) },
        tr("Sensibilité de la souris virtuelle"),
    )
    if (state.showsTouchPad) {
        Pair {
            val half = Modifier.weight(1f).heightIn(min = TARGET)
            ActionButton(tr("Disposition"), { actions.arrange(null) }, half)
            val spot = Spot(Part.Touch)
            ActionButton(tr("Commandes"), { layout.open(spot) }, half.leadsTo(layout, spot))
        }
    }
    Advice(tr("Vitesse de la caméra au toucher. Sans effet dans les menus."))
}

@Composable
internal fun GyroscopePage(state: SidebarState, actions: ControlActions) {
    val controls = state.controls
    if (!state.hasGyroscope) return Text(tr("Ce téléphone n'a pas de gyroscope."))
    SwitchCard(tr("Viser en bougeant le téléphone"), controls.aimsByGyro, { actions.change(controls.copy(aimsByGyro = it)) })
    if (controls.aimsByGyro) {
        SliderCard(tr("Sensibilité horizontale"), controls.gyroSpeedX, 20..300, 20, { actions.change(controls.copy(gyroSpeedX = it)) })
        SliderCard(tr("Sensibilité verticale"), controls.gyroSpeedY, 20..300, 20, { actions.change(controls.copy(gyroSpeedY = it)) })
    }
    Advice(tr("Simule le stick droit avec une manette ou les boutons virtuels, sinon la souris."))
}

@Composable
internal fun DevicesPage(state: SidebarState, layout: SidebarLayout) {
    if (state.peripherals.isEmpty()) Text(tr("Aucun. Branche ou associe une manette, une souris ou un clavier."))
    for (device in state.peripherals) {
        if (device.player == null) FactCard(device.name, describe(device))
        else GoRow(layout, Spot(Part.Controller, "${device.player}"), describe(device), device.name)
    }
    Advice(tr("Manette : le bouton Xbox ouvre et ferme cette barre."))
}

@Composable
internal fun ControllerPage(state: SidebarState, actions: ControlActions, layout: SidebarLayout) {
    val controls = state.controls
    if (state.peripherals.none { it.player != null }) return Text(tr("Aucune manette connectée."))
    Segments(
        listOf(emptyMap<Int, Int>() to tr("Normaux"), Pad.lettersSwapped to tr("A/B et X/Y inversés")),
        controls.buttons,
        { actions.change(controls.copy(buttons = it)) },
    )
    SliderCard(tr("Sensibilité des sticks"), controls.stickSpeed, 50..200, 10, { actions.change(controls.copy(stickSpeed = it)) })
    SliderCard(tr("Zone morte des sticks"), controls.deadZone, 0..40, 5, { actions.change(controls.copy(deadZone = it)) })
    val spot = Spot(Part.Remap)
    ActionButton(tr("Changer un bouton"), { layout.open(spot) }, WHOLE.leadsTo(layout, spot))
    Advice(tr("À augmenter si la caméra bouge sans action."))
}

@Composable
internal fun RemapPage(state: SidebarState, actions: ControlActions) {
    val awaited = Pad.names.find { it.first == state.awaited }?.second
    if (awaited != null) {
        Notice(tr("Appuie sur le bouton à associer à « {0} ».", awaited))
        ActionButton(tr("Annuler"), { actions.await(null) }, WHOLE)
        DisposableEffect(Unit) { onDispose { actions.await(null) } }
        return
    }
    Advice(tr("Le nom du jeu, puis le bouton de ta manette."))
    Grid(Pad.names) { (button, name) ->
        val pressed = Pad.names.first { (bit) -> (state.controls.buttons[bit] ?: bit) == button }.second
        Cell("$name ← $pressed", name != pressed) { actions.await(button) }
    }
}

@Composable
internal fun RumblePage(state: SidebarState, actions: ControlActions) {
    val controls = state.controls
    val pads = state.peripherals.filter { it.player != null }
    StepRow(tr("Sur"), RumbleTarget.entries.map { it to it.label }, controls.rumble) { actions.change(controls.copy(rumble = it)) }
    if (controls.rumble != RumbleTarget.Off) {
        SliderCard(
            tr("Force"), controls.rumbleStrength, 10..100, 10, { actions.change(controls.copy(rumbleStrength = it)) }, tr("Force des vibrations"),
        )
        RumbleTest(state, pads, actions)
    }
    if (controls.rumble == RumbleTarget.Auto) Advice(tr("Manette connectée en priorité, sinon le téléphone."))
}

@Composable
internal fun KeyboardPage(actions: SessionActions) {
    ActionButton(tr("Clavier à l'écran"), actions.openKeyboard, WHOLE)
    ActionButton(tr("Coller le texte du téléphone"), actions.paste, WHOLE)
    Advice(tr("Le clavier s'ouvre seul quand tu touches une zone de texte."))
}

@Composable
private fun RumbleTest(state: SidebarState, pads: List<Peripheral>, actions: ControlActions) {
    val target = state.controls.rumble
    val onController = target.usesController && pads.any { it.vibrates }
    val onPhone = if (pads.isEmpty()) target.usesPhone(false) else pads.any { target.usesPhone(it.vibrates) }
    val text = when {
        onController && onPhone -> tr("Tester la manette et le téléphone")
        onPhone -> tr("Tester le téléphone")
        else -> tr("Tester la manette")
    }
    ActionButton(text, actions.testRumble, WHOLE, isEnabled = onController || onPhone)
    if (state.canAllowRumble && target.takesController) {
        Advice(tr("DirectEC peut faire vibrer cette manette, avec ton accord. Coche « Toujours ouvrir » pour ne donner cet accord qu'une fois."))
        ActionButton(tr("Activer les vibrations"), actions.allowRumble, WHOLE)
        return
    }
    if (onController || target != RumbleTarget.Controller && target != RumbleTarget.Both) return
    Advice(if (pads.isEmpty()) tr("Aucune manette connectée.") else tr("Cette manette ne propose pas de vibrations à Android."))
}

private fun describe(device: Peripheral): String = listOfNotNull(
    if (device.player != null) tr("{0}, joueur {1}", device.kind.label, device.player) else device.kind.label,
    device.battery?.let { tr("batterie {0} %", it) },
    if (device.player != null && !device.vibrates) tr("sans vibration") else null,
).joinToString("  ·  ")

@Composable
internal fun ArrangeBar(arranging: Arranging, modifier: Modifier = Modifier) {
    BackHandler(onBack = arranging.end)
    var x by remember { mutableFloatStateOf(0f) }
    var y by remember { mutableFloatStateOf(0f) }
    val colors = MaterialTheme.colorScheme
    Surface(
        modifier.offset { IntOffset(x.roundToInt(), y.roundToInt()) }.pointerInput(Unit) {
            detectDragGestures { _, amount ->
                x += amount.x
                y += amount.y
            }
        },
        MaterialTheme.shapes.large,
        colors.surface,
        colors.onSurface,
        border = BorderStroke(1.dp, colors.outline),
    ) {
        Column(Modifier.padding(12.dp, 8.dp), Arrangement.spacedBy(6.dp), Alignment.CenterHorizontally) {
            Text(
                if (arranging.hasChosen) tr("Fais-le glisser, ou change sa taille.") else tr("Touche un bouton, puis fais-le glisser."),
                style = MaterialTheme.typography.bodyMedium,
            )
            Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                ActionButton(tr("Réduire"), { arranging.resize(1 / STEP) }, isEnabled = arranging.hasChosen)
                ActionButton(tr("Agrandir"), { arranging.resize(STEP) }, isEnabled = arranging.hasChosen)
                arranging.isSplit?.let { ActionButton(if (it) tr("Regrouper") else tr("Séparer"), arranging.split) }
                ActionButton(tr("Tout remettre"), arranging.reset)
                ActionButton(tr("Terminer"), arranging.end, isMain = true)
            }
        }
    }
}

private const val STEP = 1.1f
