// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.
package io.github.spetnaz971.directec.session

import android.view.KeyEvent
import androidx.activity.compose.BackHandler
import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.gestures.detectDragGestures
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.padding
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.unit.IntOffset
import androidx.compose.ui.unit.dp
import io.github.spetnaz971.directec.data.RumbleTarget
import io.github.spetnaz971.directec.ui.ActionButton
import io.github.spetnaz971.directec.ui.Choice
import io.github.spetnaz971.directec.ui.Help
import io.github.spetnaz971.directec.ui.Panel
import io.github.spetnaz971.directec.ui.SliderRow
import io.github.spetnaz971.directec.ui.SwitchRow
import kotlin.math.roundToInt

/** Keys a game may ask for when there is no keyboard. */
private val KEYS = listOf(
    "Échap" to listOf(KeyEvent.KEYCODE_ESCAPE),
    "Entrée" to listOf(KeyEvent.KEYCODE_ENTER),
    "Tab" to listOf(KeyEvent.KEYCODE_TAB),
    "Alt + Entrée" to listOf(KeyEvent.KEYCODE_ALT_LEFT, KeyEvent.KEYCODE_ENTER),
)

/** Playing without a controller. */
@Composable
internal fun TouchPage(state: SidebarState, actions: ControlActions) {
    val controls = state.controls
    Panel(Modifier.fillMaxWidth(), "Boutons virtuels") {
        val hasController = state.peripherals.any { it.player != null }
        SwitchRow(
            "Afficher les boutons", state.showsTouchPad, { actions.change(controls.copy(showsPad = it)) },
            if (hasController) "Masqués tant qu'une manette est branchée." else null,
        )
        if (state.showsTouchPad) {
            SliderRow("Opacité des boutons", controls.padOpacity, 20..100, 10, { actions.change(controls.copy(padOpacity = it)) })
            ActionButton("Changer la disposition", { actions.arrange(null) })
            TouchCommands(controls, state.keyboard, actions)
        }
        SliderRow("Sensibilité de la souris virtuelle", controls.mouseSpeed, 20..300, 20, { actions.change(controls.copy(mouseSpeed = it)) })
        Help("Vitesse de la vue quand tu glisses le doigt. Dans un menu, la souris reste sous ton doigt.")
    }
    Panel(Modifier.fillMaxWidth(), "Visée gyroscopique") {
        if (!state.hasGyroscope) {
            Text("Ce téléphone n'a pas de gyroscope.")
            return@Panel
        }
        SwitchRow(
            "Viser en bougeant le téléphone", controls.aimsByGyro, { actions.change(controls.copy(aimsByGyro = it)) },
            "Agit comme le stick droit avec une manette ou les boutons virtuels, comme la souris sinon.",
        )
        if (controls.aimsByGyro) {
            SliderRow("Sensibilité horizontale", controls.gyroSpeedX, 20..300, 20, { actions.change(controls.copy(gyroSpeedX = it)) })
            SliderRow("Sensibilité verticale", controls.gyroSpeedY, 20..300, 20, { actions.change(controls.copy(gyroSpeedY = it)) })
        }
    }
}

/** Controllers, keyboard and vibrations. */
@Composable
internal fun ControlsPage(state: SidebarState, actions: SessionActions) {
    val controls = state.controls
    val change = actions.controls.change
    val pads = state.peripherals.filter { it.player != null }
    Panel(Modifier.fillMaxWidth(), "Périphériques") {
        if (state.peripherals.isEmpty()) Text("Aucun. Branche ou associe une manette, une souris ou un clavier.")
        for (device in state.peripherals) Column {
            Text(device.name, style = MaterialTheme.typography.titleMedium)
            Help(describe(device))
        }
    }
    if (pads.isNotEmpty()) {
        Panel(Modifier.fillMaxWidth(), "Manette") {
            Exchange(state, actions.controls)
            SliderRow("Sensibilité des sticks", controls.stickSpeed, 50..200, 10, { change(controls.copy(stickSpeed = it)) })
            SliderRow("Zone morte des sticks", controls.deadZone, 0..40, 5, { change(controls.copy(deadZone = it)) })
            Help("À augmenter si la vue bouge toute seule.")
        }
    }
    Panel(Modifier.fillMaxWidth(), "Vibrations") {
        Choice(RumbleTarget.entries.map { it to it.label }, controls.rumble, { change(controls.copy(rumble = it)) })
        if (controls.rumble == RumbleTarget.Auto) {
            Help("Vers la manette dès qu'elle est branchée, avec ou sans fil. Sinon, vers le téléphone.")
        }
        if (controls.rumble != RumbleTarget.Off) {
            SliderRow("Force des vibrations", controls.rumbleStrength, 10..100, 10, { change(controls.copy(rumbleStrength = it)) })
            FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
                for (pad in pads.filter { it.vibrates }) {
                    ActionButton("Tester la manette ${pad.player}", { actions.controls.testRumble(pad.id) })
                }
                ActionButton("Tester le téléphone", { actions.controls.testRumble(null) })
            }
        }
    }
    Panel(Modifier.fillMaxWidth(), "Clavier") {
        FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
            ActionButton("Clavier à l'écran", actions.openKeyboard)
            for ((name, keys) in KEYS) ActionButton(name, { actions.press(keys) })
        }
    }
}

private fun describe(device: Peripheral): String = listOfNotNull(
    if (device.player != null) "${device.kind.label}, joueur ${device.player}" else device.kind.label,
    device.battery?.let { "batterie $it %" },
    if (device.player != null && !device.vibrates) "sans vibration" else null,
).joinToString("  ·  ")

/** Which button of the controller does what in the game. */
@Composable
private fun Exchange(state: SidebarState, actions: ControlActions) {
    val controls = state.controls
    var isOpen by remember { mutableStateOf(false) }
    Text("Boutons", style = MaterialTheme.typography.titleMedium)
    Choice(
        listOf(emptyMap<Int, Int>() to "Normaux", Pad.lettersSwapped to "A/B et X/Y inversés"),
        controls.buttons,
        { actions.change(controls.copy(buttons = it)) },
    )
    val awaited = Pad.names.find { it.first == state.awaited }?.second
    if (awaited != null) {
        Text("Appuie sur le bouton de ta manette qui fera « $awaited ».", color = MaterialTheme.colorScheme.primary)
        ActionButton("Annuler", { actions.await(null) })
        return
    }
    ActionButton(if (isOpen) "Masquer les boutons" else "Changer un bouton", { isOpen = !isOpen })
    if (!isOpen) return
    Help("Le nom du jeu, puis le bouton de ta manette.")
    FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
        for ((button, name) in Pad.names) {
            val pressed = Pad.names.first { (bit) -> (controls.buttons[bit] ?: bit) == button }.second
            ActionButton("$name ← $pressed", { actions.await(button) })
        }
    }
}

/** Starts where there is no button, and moves away from those the player puts there. */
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
                if (arranging.hasChosen) "Fais-le glisser, ou change sa taille." else "Touche un bouton, puis fais-le glisser où tu veux.",
                style = MaterialTheme.typography.bodyMedium,
            )
            Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                ActionButton("Réduire", { arranging.resize(1 / STEP) }, isEnabled = arranging.hasChosen)
                ActionButton("Agrandir", { arranging.resize(STEP) }, isEnabled = arranging.hasChosen)
                arranging.isSplit?.let { ActionButton(if (it) "Regrouper" else "Séparer", arranging.split) }
                ActionButton("Tout remettre", arranging.reset)
                ActionButton("Terminer", arranging.end, isMain = true)
            }
        }
    }
}

private const val STEP = 1.1f
