// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.
package io.github.spetnaz971.directec.session

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.unit.dp
import io.github.spetnaz971.directec.core.tr
import io.github.spetnaz971.directec.data.Command
import io.github.spetnaz971.directec.data.Controls
import io.github.spetnaz971.directec.data.KeyboardLayout
import io.github.spetnaz971.directec.data.StickUse
import io.github.spetnaz971.directec.ui.ActionButton
import io.github.spetnaz971.directec.ui.Choice
import io.github.spetnaz971.directec.ui.Help

/** Codes of `linux/input-event-codes.h`: up, down, left and right. */
internal val LETTER_KEYS = listOf(17, 31, 30, 32)
internal val ARROW_KEYS = listOf(103, 108, 105, 106)

/** What is written on the keys, by position: a game shows the same names. */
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

/** The buttons of the screen by [Control.name], with what they send before any change. */
internal val touchButtons = listOf(
    "A" to Pad.A, "B" to Pad.B, "X" to Pad.X, "Y" to Pad.Y, "LB" to Pad.LEFT_SHOULDER, "RB" to Pad.RIGHT_SHOULDER,
    "LT" to Pad.LEFT_TRIGGER_BIT, "RT" to Pad.RIGHT_TRIGGER_BIT, "up" to Pad.UP, "down" to Pad.DOWN, "left" to Pad.LEFT,
    "right" to Pad.RIGHT, "back" to Pad.BACK, "start" to Pad.START, "left-stick" to Pad.LEFT_STICK, "right-stick" to Pad.RIGHT_STICK,
)

/** What each button and each stick of the screen sends to the game. */
@Composable
internal fun TouchCommands(controls: Controls, layout: KeyboardLayout, actions: ControlActions) {
    val change = actions.change
    var isOpen by remember { mutableStateOf(false) }
    var chosen by remember { mutableStateOf<String?>(null) }
    ActionButton(if (isOpen) tr("Masquer les commandes") else tr("Changer les commandes"), {
        isOpen = !isOpen
        chosen = null
    })
    if (!isOpen) return
    val button = touchButtons.find { it.first == chosen }
    if (button != null) {
        Assign(button, controls, layout, actions) { chosen = null }
        return
    }
    Help(tr("Touche un bouton pour choisir ce qu'il envoie à ce jeu : une autre commande de la manette, une touche ou un clic."))
    Buttons(touchButtons) { (name, bit) ->
        val command = controls.touch[name]
        val title = titleOf(bit)
        ActionButton(if (command == null) title else "$title → ${nameOf(command, layout)}", { chosen = name }, isMain = command != null)
    }
    for ((name, title) in listOf("left-stick" to tr("Le stick gauche envoie"), "right-stick" to tr("Le stick droit envoie"))) {
        Text(title, style = MaterialTheme.typography.titleMedium)
        // As players say it: ZQSD or WASD.
        val letters = LETTER_KEYS.sorted().joinToString("") { nameOf(Command(Command.Kind.Key, it), layout) }
        Choice(
            listOf(StickUse.Stick to tr("Stick"), StickUse.Letters to tr("Touches {0}", letters), StickUse.Arrows to tr("Flèches")),
            controls.sticks[name] ?: StickUse.Stick,
            { change(controls.copy(sticks = if (it == StickUse.Stick) controls.sticks - name else controls.sticks + (name to it))) },
        )
    }
    if (controls.touch.isNotEmpty() || controls.sticks.isNotEmpty()) {
        ActionButton(tr("Remettre les commandes d'origine"), { change(controls.copy(touch = emptyMap(), sticks = emptyMap())) })
    }
}

private fun titleOf(bit: Int): String = nameOf(Command(Command.Kind.Pad, bit), KeyboardLayout.French)

@Composable
private fun Assign(button: Pair<String, Int>, controls: Controls, layout: KeyboardLayout, actions: ControlActions, close: () -> Unit) {
    val (name, bit) = button
    val usual = Command(Command.Kind.Pad, bit)
    val current = controls.touch[name] ?: usual
    var kind by remember { mutableStateOf(current.kind) }
    ActionButton(tr("Le placer sur l'écran"), { actions.arrange(name) })
    Text(tr("« {0} » envoie :", titleOf(bit)), color = MaterialTheme.colorScheme.primary, style = MaterialTheme.typography.titleMedium)
    Choice(Command.Kind.entries.map { it to it.label }, kind, { kind = it })
    Buttons(choicesOf(kind, layout)) { (code, label) ->
        val command = Command(kind, code)
        ActionButton(label, {
            actions.change(controls.copy(touch = if (command == usual) controls.touch - name else controls.touch + (name to command)))
            close()
        }, isMain = command == current)
    }
    ActionButton(tr("Annuler"), close)
}

@Composable
private fun <T> Buttons(all: List<T>, button: @Composable (T) -> Unit) =
    FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
        for (one in all) button(one)
    }
