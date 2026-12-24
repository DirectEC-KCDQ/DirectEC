// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.
package io.github.spetnaz971.directec.ui

import androidx.compose.animation.animateContentSize
import androidx.compose.animation.core.animateFloatAsState
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.selection.toggleable
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.foundation.text.input.TextFieldState
import androidx.compose.foundation.text.input.clearText
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.key
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.geometry.CornerRadius
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.graphics.StrokeJoin
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.unit.dp
import io.github.spetnaz971.directec.R
import io.github.spetnaz971.directec.core.tr
import io.github.spetnaz971.directec.data.LineFormat
import io.github.spetnaz971.directec.data.linesOf

private val NAMES = KeyboardOptions(autoCorrectEnabled = false, imeAction = ImeAction.Done)

@Composable
internal fun VariableList(saved: Map<String, String>, format: LineFormat, onSave: (Map<String, String>) -> Unit) {
    var marked by remember { mutableStateOf(emptySet<String>()) }
    val chosen = marked.filter { it in saved }.toSet()
    val next = remember { FocusRequester() }
    val isTouched = isTouched()
    val goOn = { if (!isTouched) next.requestFocus() }
    Column(Modifier.fillMaxWidth().animateContentSize(), Arrangement.spacedBy(8.dp)) {
        if (saved.isNotEmpty()) {
            Row(Modifier.fillMaxWidth(), Arrangement.spacedBy(12.dp), Alignment.CenterVertically) {
                val count = tr(chosen.size, "{0} ligne sélectionnée|{0} lignes sélectionnées")
                Help(if (chosen.isEmpty()) tr("Coche les lignes à supprimer.") else count, Modifier.weight(1f))
                IconAction(R.drawable.ic_delete, tr("Supprimer la sélection"), {
                    marked = emptySet()
                    onSave(saved - chosen)
                    goOn()
                }, isEnabled = chosen.isNotEmpty())
            }
        }
        for ((name, value) in saved) {
            key(name) {
                Row(Modifier.fillMaxWidth(), Arrangement.spacedBy(8.dp), Alignment.CenterVertically) {
                    Mark(tr("Sélectionner {0}", name), name in chosen) { marked = if (it) chosen + name else chosen - name }
                    Line(remember(value) { TextFieldState("$name=$value") }, "$name=$value", format, "OK", Modifier) { written ->
                        marked = chosen - name
                        onSave(saved.entries.flatMap { if (it.key == name) written.entries.toList() else listOf(it) }.associate { it.key to it.value })
                        goOn()
                    }
                }
            }
        }
        Row(Modifier.fillMaxWidth(), Arrangement.spacedBy(8.dp), Alignment.CenterVertically) {
            if (saved.isNotEmpty()) Box(Modifier.width(48.dp))
            val text = remember { TextFieldState() }
            Line(text, "", format, tr("Ajouter"), Modifier.focusRequester(next)) {
                text.clearText()
                onSave(saved + it)
                goOn()
            }
        }
    }
}

@Composable
private fun Line(
    state: TextFieldState,
    saved: String,
    format: LineFormat,
    action: String,
    modifier: Modifier,
    onSave: (Map<String, String>) -> Unit,
) {
    val text = state.content
    var refused by remember { mutableStateOf<String?>(null) }
    val save = { linesOf(text, format)?.let(onSave) ?: run { refused = text } }
    val isChanged = text.isNotBlank() && text != saved
    Column(Modifier.fillMaxWidth(), Arrangement.spacedBy(4.dp)) {
        Row(Modifier.fillMaxWidth(), Arrangement.spacedBy(12.dp), Alignment.CenterVertically) {
            Field(state, modifier.weight(1f), format.example.takeIf { saved.isEmpty() }, isSingleLine = true, keyboard = NAMES) { if (isChanged) save() }
            if (isChanged) ActionButton(action, save, isMain = true)
        }
        if (isChanged && text == refused) Text(format.rule, color = MaterialTheme.colorScheme.error, style = MaterialTheme.typography.bodySmall)
    }
}

@Composable
private fun Mark(label: String, isOn: Boolean, onChange: (Boolean) -> Unit) {
    val source = remember { MutableInteractionSource() }
    val colors = MaterialTheme.colorScheme
    val place by animateFloatAsState(if (isOn) 1f else 0f, label = "mark")
    Canvas(
        Modifier
            .focusFrame(source, CircleShape, growth = 1f)
            .hinted(source, CircleShape)
            .toggleable(isOn, source, null, role = Role.Checkbox, onValueChange = onChange)
            .semantics { contentDescription = label }
            .size(48.dp),
    ) {
        val side = 22.dp.toPx()
        val corner = Offset((size.width - side) / 2, (size.height - side) / 2)
        val radius = CornerRadius(7.dp.toPx())
        val line = 2.dp.toPx()
        drawRoundRect(colors.outline, corner, Size(side, side), radius, Stroke(line), alpha = 1 - place)
        drawRoundRect(colors.primary, corner, Size(side, side), radius, alpha = place)
        val tick = Path().apply {
            moveTo(corner.x + side * 0.27f, corner.y + side * 0.52f)
            lineTo(corner.x + side * 0.44f, corner.y + side * 0.68f)
            lineTo(corner.x + side * 0.74f, corner.y + side * 0.34f)
        }
        drawPath(tick, colors.onPrimary, place, Stroke(line * 1.2f, cap = StrokeCap.Round, join = StrokeJoin.Round))
    }
}
