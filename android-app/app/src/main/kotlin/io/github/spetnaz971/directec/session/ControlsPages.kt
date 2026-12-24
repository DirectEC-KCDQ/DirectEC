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
import io.github.spetnaz971.directec.core.tr
import io.github.spetnaz971.directec.data.RumbleTarget
import io.github.spetnaz971.directec.ui.ActionButton
import io.github.spetnaz971.directec.ui.Choice
import io.github.spetnaz971.directec.ui.Help
import io.github.spetnaz971.directec.ui.SliderRow
import io.github.spetnaz971.directec.ui.SwitchRow
import kotlin.math.roundToInt

private val keys get() = listOf(
    tr("Échap") to listOf(KeyEvent.KEYCODE_ESCAPE),
    tr("Entrée") to listOf(KeyEvent.KEYCODE_ENTER),
    "Tab" to listOf(KeyEvent.KEYCODE_TAB),
    tr("Alt + Entrée") to listOf(KeyEvent.KEYCODE_ALT_LEFT, KeyEvent.KEYCODE_ENTER),
)

@Composable
internal fun CommandsPage(state: SidebarState, actions: SessionActions) {
    TouchSections(state, actions.controls, actions.layout)
    DeviceSections(state, actions)
}

@Composable
private fun TouchSections(state: SidebarState, actions: ControlActions, layout: SidebarLayout) {
    val controls = state.controls
    Section(layout, Part.Pad) {
        val hasController = state.peripherals.any { it.player != null }
        SwitchRow(
            tr("Afficher les boutons"), state.showsTouchPad, { actions.change(controls.copy(showsPad = it)) },
            if (hasController) tr("Masqués tant qu'une manette est branchée.") else null,
        )
        if (state.showsTouchPad) {
            SliderRow(tr("Opacité des boutons"), controls.padOpacity, 20..100, 10, { actions.change(controls.copy(padOpacity = it)) })
            ActionButton(tr("Changer la disposition"), { actions.arrange(null) })
            TouchCommands(controls, state.keyboard, actions)
        }
        SliderRow(tr("Sensibilité de la souris virtuelle"), controls.mouseSpeed, 20..300, 20, { actions.change(controls.copy(mouseSpeed = it)) })
        Help(tr("Vitesse de la caméra au toucher. Sans effet dans les menus."))
    }
    Section(layout, Part.Gyroscope) {
        if (!state.hasGyroscope) {
            Text(tr("Ce téléphone n'a pas de gyroscope."))
            return@Section
        }
        SwitchRow(
            tr("Viser en bougeant le téléphone"), controls.aimsByGyro, { actions.change(controls.copy(aimsByGyro = it)) },
            tr("Simule le stick droit avec une manette ou les boutons virtuels, sinon la souris."),
        )
        if (controls.aimsByGyro) {
            SliderRow(tr("Sensibilité horizontale"), controls.gyroSpeedX, 20..300, 20, { actions.change(controls.copy(gyroSpeedX = it)) })
            SliderRow(tr("Sensibilité verticale"), controls.gyroSpeedY, 20..300, 20, { actions.change(controls.copy(gyroSpeedY = it)) })
        }
    }
}

@Composable
private fun DeviceSections(state: SidebarState, actions: SessionActions) {
    val controls = state.controls
    val layout = actions.layout
    val change = actions.controls.change
    val pads = state.peripherals.filter { it.player != null }
    Section(layout, Part.Devices) {
        if (state.peripherals.isEmpty()) Text(tr("Aucun. Branche ou associe une manette, une souris ou un clavier."))
        for (device in state.peripherals) Column {
            Text(device.name, style = MaterialTheme.typography.titleMedium)
            Help(describe(device))
        }
    }
    if (pads.isNotEmpty()) {
        Section(layout, Part.Controller) {
            Exchange(state, actions.controls)
            SliderRow(tr("Sensibilité des sticks"), controls.stickSpeed, 50..200, 10, { change(controls.copy(stickSpeed = it)) })
            SliderRow(tr("Zone morte des sticks"), controls.deadZone, 0..40, 5, { change(controls.copy(deadZone = it)) })
            Help(tr("À augmenter si la caméra bouge sans action."))
        }
    }
    Section(layout, Part.Rumble) {
        Choice(RumbleTarget.entries.map { it to it.label }, controls.rumble, { change(controls.copy(rumble = it)) })
        if (controls.rumble == RumbleTarget.Auto) {
            Help(tr("Manette connectée en priorité, sinon le téléphone."))
        }
        if (controls.rumble != RumbleTarget.Off) {
            SliderRow(tr("Force des vibrations"), controls.rumbleStrength, 10..100, 10, { change(controls.copy(rumbleStrength = it)) })
            RumbleTest(state, pads, actions.controls)
        }
    }
    Section(layout, Part.Keyboard) {
        FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
            ActionButton(tr("Clavier à l'écran"), actions.openKeyboard)
            ActionButton(tr("Coller le texte du téléphone"), actions.paste)
            for ((name, keys) in keys) ActionButton(name, { actions.press(keys) })
        }
    }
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
    ActionButton(text, actions.testRumble, isEnabled = onController || onPhone)
    if (state.canAllowRumble && target.usesController) {
        Help(tr("DirectEC peut faire vibrer cette manette, avec ton accord. Coche « Toujours ouvrir » pour ne donner cet accord qu'une fois."))
        ActionButton(tr("Activer les vibrations"), actions.allowRumble)
        return
    }
    if (onController || target != RumbleTarget.Controller && target != RumbleTarget.Both) return
    Help(if (pads.isEmpty()) tr("Aucune manette connectée.") else tr("Cette manette ne propose pas de vibrations à Android."))
}

private fun describe(device: Peripheral): String = listOfNotNull(
    if (device.player != null) tr("{0}, joueur {1}", device.kind.label, device.player) else device.kind.label,
    device.battery?.let { tr("batterie {0} %", it) },
    if (device.player != null && !device.vibrates) tr("sans vibration") else null,
).joinToString("  ·  ")

@Composable
private fun Exchange(state: SidebarState, actions: ControlActions) {
    val controls = state.controls
    var isOpen by remember { mutableStateOf(false) }
    Text(tr("Boutons"), style = MaterialTheme.typography.titleMedium)
    Choice(
        listOf(emptyMap<Int, Int>() to tr("Normaux"), Pad.lettersSwapped to tr("A/B et X/Y inversés")),
        controls.buttons,
        { actions.change(controls.copy(buttons = it)) },
    )
    val awaited = Pad.names.find { it.first == state.awaited }?.second
    if (awaited != null) {
        Text(tr("Appuie sur le bouton à associer à « {0} ».", awaited), color = MaterialTheme.colorScheme.primary)
        ActionButton(tr("Annuler"), { actions.await(null) })
        return
    }
    ActionButton(if (isOpen) tr("Masquer les boutons") else tr("Changer un bouton"), { isOpen = !isOpen })
    if (!isOpen) return
    Help(tr("Le nom du jeu, puis le bouton de ta manette."))
    FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
        for ((button, name) in Pad.names) {
            val pressed = Pad.names.first { (bit) -> (controls.buttons[bit] ?: bit) == button }.second
            ActionButton("$name ← $pressed", { actions.await(button) })
        }
    }
}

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
