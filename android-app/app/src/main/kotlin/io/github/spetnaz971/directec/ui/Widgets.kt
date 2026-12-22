// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.
package io.github.spetnaz971.directec.ui

import androidx.compose.animation.core.animateFloatAsState
import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.border
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.interaction.collectIsFocusedAsState
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.selection.selectable
import androidx.compose.foundation.selection.selectableGroup
import androidx.compose.foundation.selection.toggleable
import androidx.compose.material3.Button
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.Surface
import androidx.compose.material3.Switch
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.scale
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.Shape
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.unit.dp
import io.github.spetnaz971.directec.R

/** Shows where the controller is. */
@Composable
fun Modifier.focusFrame(source: MutableInteractionSource, shape: Shape, growth: Float = 1.02f): Modifier {
    val isFocused by source.collectIsFocusedAsState()
    val scale by animateFloatAsState(if (isFocused) growth else 1f, label = "focus")
    val color = if (isFocused) MaterialTheme.colorScheme.primary else Color.Transparent
    return scale(scale).border(2.dp, color, shape)
}

@Composable
fun ActionButton(
    text: String,
    onClick: () -> Unit,
    modifier: Modifier = Modifier,
    isMain: Boolean = false,
    isEnabled: Boolean = true,
    icon: Int? = null,
) {
    val source = remember { MutableInteractionSource() }
    val shape = MaterialTheme.shapes.medium
    val framed = modifier.heightIn(min = 48.dp).focusFrame(source, shape)
    val content: @Composable () -> Unit = {
        if (icon != null) Icon(painterResource(icon), null, Modifier.padding(end = 8.dp).size(20.dp))
        Text(text, style = MaterialTheme.typography.titleMedium)
    }
    if (isMain) {
        // The frame would not show on a button of the same colour.
        val isFocused by source.collectIsFocusedAsState()
        val border = BorderStroke(3.dp, MaterialTheme.colorScheme.onSurface).takeIf { isFocused }
        Button(onClick, framed, isEnabled, shape, border = border, interactionSource = source) { content() }
    } else {
        val colors = ButtonDefaults.outlinedButtonColors(contentColor = MaterialTheme.colorScheme.onSurface)
        val border = BorderStroke(1.dp, MaterialTheme.colorScheme.outline)
        OutlinedButton(onClick, framed, isEnabled, shape, colors, border = border, interactionSource = source) {
            content()
        }
    }
}

/** Container of related things. */
@Composable
fun Panel(modifier: Modifier = Modifier, title: String? = null, content: @Composable ColumnScope.() -> Unit) {
    Surface(modifier, MaterialTheme.shapes.large, MaterialTheme.colorScheme.surfaceContainer) {
        Column(Modifier.padding(20.dp), Arrangement.spacedBy(12.dp)) {
            if (title != null) Text(title, style = MaterialTheme.typography.titleLarge)
            content()
        }
    }
}

@Composable
fun SwitchRow(label: String, isOn: Boolean, onChange: (Boolean) -> Unit, help: String? = null) {
    val source = remember { MutableInteractionSource() }
    Row(
        Modifier
            .fillMaxWidth()
            .focusFrame(source, MaterialTheme.shapes.small, growth = 1f)
            .toggleable(isOn, source, null, role = Role.Switch, onValueChange = onChange)
            .padding(horizontal = 8.dp, vertical = 6.dp),
        horizontalArrangement = Arrangement.spacedBy(16.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Column(Modifier.weight(1f)) {
            Text(label, style = MaterialTheme.typography.bodyLarge)
            if (help != null) Help(help)
        }
        Switch(isOn, onCheckedChange = null)
    }
}

@Composable
fun Help(text: String, modifier: Modifier = Modifier) = Text(
    text,
    modifier,
    style = MaterialTheme.typography.bodySmall,
    color = MaterialTheme.colorScheme.onSurfaceVariant,
)

/** One value among a few, all visible. */
@Composable
fun <T> Choice(options: List<Pair<T, String>>, selected: T?, onSelect: (T) -> Unit, modifier: Modifier = Modifier) {
    Row(
        modifier.selectableGroup().horizontalScroll(rememberScrollState()),
        Arrangement.spacedBy(8.dp),
        Alignment.CenterVertically,
    ) {
        for ((value, label) in options) Chip(label, value == selected, { onSelect(value) })
    }
}

@Composable
private fun Chip(label: String, isSelected: Boolean, onClick: () -> Unit) {
    val source = remember { MutableInteractionSource() }
    val colors = MaterialTheme.colorScheme
    val shape = MaterialTheme.shapes.small
    val isFocused by source.collectIsFocusedAsState()
    val border = when {
        isFocused -> BorderStroke(3.dp, if (isSelected) colors.onSurface else colors.primary)
        isSelected -> BorderStroke(1.dp, colors.primary)
        else -> BorderStroke(1.dp, colors.outline)
    }
    Surface(
        Modifier
            .heightIn(min = 48.dp)
            .selectable(isSelected, source, null, role = Role.RadioButton, onClick = onClick),
        shape,
        if (isSelected) colors.primary else colors.surfaceContainerHigh,
        if (isSelected) colors.onPrimary else colors.onSurface,
        border = border,
    ) {
        Row(Modifier.padding(horizontal = 16.dp), verticalAlignment = Alignment.CenterVertically) {
            Text(label, style = MaterialTheme.typography.labelLarge)
        }
    }
}

/** Title of a screen, with the way back. */
@Composable
fun ScreenTitle(title: String, onBack: (() -> Unit)?, actions: @Composable () -> Unit = {}) {
    Row(
        Modifier.fillMaxWidth().padding(vertical = 12.dp).heightIn(min = 48.dp),
        Arrangement.spacedBy(12.dp),
        Alignment.CenterVertically,
    ) {
        if (onBack != null) IconAction(R.drawable.ic_back, "Retour", onBack)
        Text(title, Modifier.weight(1f), style = MaterialTheme.typography.headlineMedium, maxLines = 1)
        actions()
    }
}

@Composable
fun IconAction(icon: Int, label: String, onClick: () -> Unit) {
    val source = remember { MutableInteractionSource() }
    val shape = MaterialTheme.shapes.small
    Surface(
        onClick,
        Modifier.size(48.dp).focusFrame(source, shape),
        shape = shape,
        color = MaterialTheme.colorScheme.surfaceContainer,
        interactionSource = source,
    ) {
        Icon(painterResource(icon), label, Modifier.padding(12.dp))
    }
}

/** Short fact about a game. */
@Composable
fun Badge(text: String, isWarning: Boolean = false) {
    val colors = MaterialTheme.colorScheme
    Surface(
        shape = MaterialTheme.shapes.small,
        color = if (isWarning) colors.errorContainer else colors.secondaryContainer,
        contentColor = if (isWarning) colors.onErrorContainer else colors.onSecondaryContainer,
    ) {
        Text(text, Modifier.padding(horizontal = 8.dp, vertical = 3.dp), style = MaterialTheme.typography.labelMedium)
    }
}

/** Room left around the content of a screen. */
val screenPadding = PaddingValues(start = 20.dp, end = 20.dp, bottom = 24.dp)
