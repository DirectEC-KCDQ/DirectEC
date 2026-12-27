// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.
package io.github.spetnaz971.directec.session

import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.unit.dp
import io.github.spetnaz971.directec.core.tr
import io.github.spetnaz971.directec.data.Command
import io.github.spetnaz971.directec.data.Controls
import io.github.spetnaz971.directec.data.KeyboardLayout
import io.github.spetnaz971.directec.data.StickUse
import io.github.spetnaz971.directec.ui.ActionButton
import io.github.spetnaz971.directec.ui.Help

internal val LETTER_KEYS = listOf(17, 31, 30, 32)
internal val ARROW_KEYS = listOf(103, 108, 105, 106)

fun keyNames(layout: KeyboardLayout): List<Pair<Int, String>> {
    val rows = when (layout) {
        KeyboardLayout.French, KeyboardLayout.Belgian -> listOf("AZERTYUIOP", "QSDFGHJKLM", "WXCVBN")
        KeyboardLayout.Swiss -> listOf("QWERTZUIOP", "ASDFGHJKL", "YXCVBNM")
        KeyboardLayout.Canadian, KeyboardLayout.American -> listOf("QWERTYUIOP", "ASDFGHJKL", "ZXCVBNM")
    }
    val letters = rows.zip(listOf(16, 30, 44)).flatMap { (row, first) -> row.mapIndexed { i, letter -> first + i to "$letter" } }
    return listOf(
        57 to tr("Espace"), 28 to tr("Entrée"), 1 to tr("Échap"), 15 to "Tab", 42 to tr("Maj"), 29 to "Ctrl", 56 to "Alt", 14 to tr("Retour arrière"),
    ) + ARROW_KEYS.zip(listOf("↑", "↓", "←", "→")) + letters.sortedBy { it.second } +
        (1..10).map { it + 1 to "${it % 10}" } + (1..10).map { it + 58 to "F$it" } + listOf(87 to "F11", 88 to "F12")
}

private val clicks get() = listOf(
    BUTTON_LEFT to tr("Clic gauche"), BUTTON_RIGHT to tr("Clic droit"), BUTTON_MIDDLE to tr("Clic du milieu"),
    BUTTON_SIDE to tr("Bouton 4"), BUTTON_EXTRA to tr("Bouton 5"),
)

fun choicesOf(kind: Command.Kind, layout: KeyboardLayout): List<Pair<Int, String>> = when (kind) {
    Command.Kind.Pad -> Pad.names
    Command.Kind.Key -> keyNames(layout)
    Command.Kind.Mouse -> clicks
}

fun nameOf(command: Command, layout: KeyboardLayout): String =
    choicesOf(command.kind, layout).find { it.first == command.code }?.second ?: "?"

internal val touchButtons = listOf(
    "A" to Pad.A, "B" to Pad.B, "X" to Pad.X, "Y" to Pad.Y, "LB" to Pad.LEFT_SHOULDER, "RB" to Pad.RIGHT_SHOULDER,
    "LT" to Pad.LEFT_TRIGGER_BIT, "RT" to Pad.RIGHT_TRIGGER_BIT, "up" to Pad.UP, "down" to Pad.DOWN, "left" to Pad.LEFT,
    "right" to Pad.RIGHT, "back" to Pad.BACK, "start" to Pad.START, "left-stick" to Pad.LEFT_STICK, "right-stick" to Pad.RIGHT_STICK,
)

@Composable
internal fun TouchPage(controls: Controls, keyboard: KeyboardLayout, actions: ControlActions, layout: SidebarLayout) {
    val change = actions.change
    Help(tr("Touche un bouton pour lui associer une commande, une touche ou un clic."), Modifier.padding(horizontal = 4.dp))
    Grid(touchButtons) { (name, bit) ->
        val command = controls.touch[name]
        val title = titleOf(bit)
        val spot = Spot(Part.Assign, name, tr("« {0} » envoie :", title))
        Cell(if (command == null) title else "$title → ${nameOf(command, keyboard)}", command != null, Modifier.leadsTo(layout, spot)) { layout.open(spot) }
    }
    val letters = LETTER_KEYS.sorted().joinToString("") { nameOf(Command(Command.Kind.Key, it), keyboard) }
    val uses = listOf(StickUse.Stick to tr("Stick"), StickUse.Letters to letters, StickUse.Arrows to tr("Flèches"))
    for ((name, title) in listOf("left-stick" to tr("Stick gauche"), "right-stick" to tr("Stick droit"))) {
        StepRow(title, uses, controls.sticks[name] ?: StickUse.Stick) {
            change(controls.copy(sticks = if (it == StickUse.Stick) controls.sticks - name else controls.sticks + (name to it)))
        }
    }
    if (controls.touch.isNotEmpty() || controls.sticks.isNotEmpty()) {
        ActionButton(
            tr("Remettre les commandes d'origine"), { change(controls.copy(touch = emptyMap(), sticks = emptyMap())) },
            Modifier.fillMaxWidth().heightIn(min = TARGET),
        )
    }
}

private fun titleOf(bit: Int): String = nameOf(Command(Command.Kind.Pad, bit), KeyboardLayout.French)

@Composable
internal fun AssignPage(name: String, controls: Controls, keyboard: KeyboardLayout, actions: ControlActions, layout: SidebarLayout) {
    val usual = Command(Command.Kind.Pad, touchButtons.first { it.first == name }.second)
    val current = controls.touch[name] ?: usual
    var kind by remember { mutableStateOf(current.kind) }
    ActionButton(tr("Le placer sur l'écran"), { actions.arrange(name) }, Modifier.fillMaxWidth().heightIn(min = TARGET))
    Segments(Command.Kind.entries.map { it to it.label }, kind, { kind = it })
    Grid(choicesOf(kind, keyboard)) { (code, label) ->
        val command = Command(kind, code)
        Cell(label, command == current) {
            actions.change(controls.copy(touch = if (command == usual) controls.touch - name else controls.touch + (name to command)))
            layout.back()
        }
    }
}
