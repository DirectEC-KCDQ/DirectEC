// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.
package io.github.spetnaz971.directec.ui

import androidx.compose.animation.core.animateFloatAsState
import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.Image
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.interaction.collectIsFocusedAsState
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.selection.selectable
import androidx.compose.foundation.selection.selectableGroup
import androidx.compose.foundation.selection.toggleable
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.text.TextAutoSize
import androidx.compose.material3.Button
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.Slider
import androidx.compose.material3.SliderState
import androidx.compose.material3.Surface
import androidx.compose.material3.Switch
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.scale
import androidx.compose.ui.draw.shadow
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.Shape
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.graphics.StrokeJoin
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.semantics.stateDescription
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.IntOffset
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import io.github.spetnaz971.directec.R
import io.github.spetnaz971.directec.core.tr
import kotlin.math.roundToInt

/** A surface that catches the light of the room, over a soft halo. */
@Composable
fun Modifier.raised(shape: Shape): Modifier {
    val light = LocalLight.current
    return shadow(10.dp, shape, ambientColor = light.halo.copy(alpha = 0.3f), spotColor = light.halo.copy(alpha = 0.3f))
        .background(Brush.verticalGradient(listOf(light.panelTop, light.panelBottom)), shape)
        .border(1.dp, light.edge(), shape)
}

private fun Light.edge() = Brush.verticalGradient(listOf(edgeTop, edgeBottom))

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
        val light = LocalLight.current
        val border = if (isFocused) {
            BorderStroke(3.dp, MaterialTheme.colorScheme.onSurface)
        } else {
            BorderStroke(1.dp, Brush.verticalGradient(listOf(Color(0x59FFFFFF), Color.Transparent))).takeIf { isEnabled }
        }
        val lit = if (isEnabled) {
            framed.shadow(12.dp, shape, ambientColor = light.halo, spotColor = light.halo)
                .background(Brush.verticalGradient(listOf(light.mainTop, light.mainBottom)), shape)
        } else {
            framed
        }
        val colors = ButtonDefaults.buttonColors(containerColor = Color.Transparent)
        Button(onClick, lit, isEnabled, shape, colors, border = border, interactionSource = source) { content() }
    } else {
        val colors = ButtonDefaults.outlinedButtonColors(
            containerColor = MaterialTheme.colorScheme.surfaceContainerHigh,
            contentColor = MaterialTheme.colorScheme.onSurface,
        )
        val border = BorderStroke(1.dp, LocalLight.current.edge())
        OutlinedButton(onClick, framed, isEnabled, shape, colors, border = border, interactionSource = source) {
            content()
        }
    }
}

/** Container of related things. */
@Composable
fun Panel(modifier: Modifier = Modifier, title: String? = null, content: @Composable ColumnScope.() -> Unit) {
    Surface(modifier.raised(MaterialTheme.shapes.large), MaterialTheme.shapes.large, Color.Transparent, MaterialTheme.colorScheme.onSurface) {
        Column(Modifier.padding(20.dp), Arrangement.spacedBy(12.dp)) {
            if (title != null) Text(title, style = MaterialTheme.typography.titleLarge)
            content()
        }
    }
}

/** Bright text with a dark line around its letters: readable on anything, from black to white. */
@Composable
fun OutlinedText(text: String, style: TextStyle, modifier: Modifier = Modifier) = Box(modifier) {
    val width = with(LocalDensity.current) { style.fontSize.toPx() / 8 }
    val line = style.copy(brush = SolidColor(Color.Black), drawStyle = Stroke(width, join = StrokeJoin.Round))
    Text(text, Modifier.clearAndSetSemantics {}, style = line)
    Text(text, style = style)
}

/** Text with an emoji before it. */
@Composable
fun EmojiRow(emoji: Emoji, content: @Composable ColumnScope.() -> Unit) = Row(
    Modifier.fillMaxWidth(),
    Arrangement.spacedBy(12.dp),
    Alignment.CenterVertically,
) {
    EmojiView(emoji, size = 36.dp)
    Column(Modifier.weight(1f), Arrangement.spacedBy(8.dp), content = content)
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

/** Leads to another screen. */
@Composable
fun LinkRow(label: String, help: String, onClick: () -> Unit) {
    val source = remember { MutableInteractionSource() }
    Row(
        Modifier
            .fillMaxWidth()
            .focusFrame(source, MaterialTheme.shapes.small, growth = 1f)
            .clickable(source, null, role = Role.Button, onClick = onClick)
            .padding(horizontal = 8.dp, vertical = 10.dp),
        horizontalArrangement = Arrangement.spacedBy(16.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Column(Modifier.weight(1f)) {
            Text(label, style = MaterialTheme.typography.titleMedium)
            Help(help)
        }
        Icon(painterResource(R.drawable.ic_next), null, tint = MaterialTheme.colorScheme.primary)
    }
}

/** A name, and what is known of it. */
@Composable
fun FactRow(label: String, value: String) = Row(Modifier.fillMaxWidth(), Arrangement.spacedBy(16.dp)) {
    Text(label, Modifier.weight(0.4f), color = MaterialTheme.colorScheme.onSurfaceVariant)
    Text(value, Modifier.weight(0.6f))
}

@Composable
fun Help(text: String, modifier: Modifier = Modifier) = Text(
    text,
    modifier,
    style = MaterialTheme.typography.bodySmall,
    color = MaterialTheme.colorScheme.onSurfaceVariant,
)

/** A share, in hundredths, in steps of [step]. */
@Composable
fun SliderRow(label: String, value: Int, range: IntRange, step: Int, onChange: (Int) -> Unit, description: String = label) = Column {
    Text("$label : $value %", style = MaterialTheme.typography.titleMedium)
    val slider = remember {
        SliderState(
            value.toFloat(),
            steps = (range.last - range.first) / step - 1,
            trackRange = range.first.toFloat()..range.last.toFloat(),
        )
    }
    Slider(
        slider,
        {
            slider.value = it
            onChange(it.roundToInt())
        },
        Modifier.semantics { contentDescription = description },
    )
}

/** One value among a few, all visible. */
@Composable
fun <T> Choice(
    options: List<Pair<T, String>>,
    selected: T?,
    onSelect: (T) -> Unit,
    modifier: Modifier = Modifier,
    isNew: (T) -> Boolean = { false },
) {
    Row(
        modifier.selectableGroup().horizontalScroll(rememberScrollState()),
        Arrangement.spacedBy(8.dp),
        Alignment.CenterVertically,
    ) {
        for ((value, label) in options) Chip(label, value == selected, { onSelect(value) }, isNew(value))
    }
}

private val HALF = 104.dp

/** One control with two sides: a press anywhere slides it to the other one. */
@Composable
fun TwoSides(first: String, second: String, isSecond: Boolean, onChange: (Boolean) -> Unit) {
    val source = remember { MutableInteractionSource() }
    val colors = MaterialTheme.colorScheme
    val light = LocalLight.current
    val place by animateFloatAsState(if (isSecond) 1f else 0f, label = "side")
    val chosen = if (isSecond) second else first
    Box(
        Modifier
            .size(HALF * 2, 48.dp)
            .focusFrame(source, CircleShape)
            .background(colors.surfaceContainerHigh, CircleShape)
            .border(1.dp, light.edge(), CircleShape)
            .toggleable(isSecond, source, null, role = Role.Switch, onValueChange = onChange)
            .semantics { stateDescription = chosen },
    ) {
        Box(
            Modifier
                .offset { IntOffset((HALF.toPx() * place).roundToInt(), 0) }
                .size(HALF, 48.dp)
                .padding(4.dp)
                .background(Brush.verticalGradient(listOf(light.mainTop, light.mainBottom)), CircleShape),
        )
        Row(Modifier.fillMaxHeight(), verticalAlignment = Alignment.CenterVertically) {
            for (side in listOf(first, second)) {
                Text(
                    side, Modifier.width(HALF).padding(horizontal = 12.dp),
                    color = if (side == chosen) colors.onPrimary else colors.onSurface,
                    textAlign = TextAlign.Center, maxLines = 1, style = MaterialTheme.typography.labelLarge,
                    autoSize = TextAutoSize.StepBased(10.sp, 14.sp, 0.5.sp),
                )
            }
        }
    }
}

/** They may be shown in any language: Russian calls itself by its own name. */
private val cyrillicLetters = '\u0400'..'\u045F'

@Composable
private fun Chip(label: String, isSelected: Boolean, onClick: () -> Unit, isNew: Boolean) {
    val source = remember { MutableInteractionSource() }
    val colors = MaterialTheme.colorScheme
    val shape = MaterialTheme.shapes.small
    val light = LocalLight.current
    val isFocused by source.collectIsFocusedAsState()
    val border = when {
        isFocused -> BorderStroke(3.dp, if (isSelected) colors.onSurface else colors.primary)
        else -> BorderStroke(1.dp, light.edge())
    }
    val fill = if (isSelected) listOf(light.mainTop, light.mainBottom) else List(2) { colors.surfaceContainerHigh }
    Surface(
        Modifier
            .heightIn(min = 48.dp)
            .background(Brush.verticalGradient(fill), shape)
            .selectable(isSelected, source, null, role = Role.RadioButton, onClick = onClick),
        shape,
        Color.Transparent,
        if (isSelected) colors.onPrimary else colors.onSurface,
        border = border,
    ) {
        Row(Modifier.padding(horizontal = 16.dp), verticalAlignment = Alignment.CenterVertically) {
            if (isNew) {
                val description = tr("Nouveau")
                Box(Modifier.padding(end = 8.dp).semantics { contentDescription = description }) { EmojiView(Emoji.New, size = 22.dp) }
            }
            val family = if (label.any { it in cyrillicLetters }) Montserrat else null
            Text(label, fontFamily = family, style = MaterialTheme.typography.labelLarge)
        }
    }
}

/** Title of a screen, with the way back. */
@Composable
fun ScreenTitle(
    title: String,
    onBack: (() -> Unit)?,
    isHome: Boolean = false,
    emoji: Emoji? = null,
    actions: @Composable () -> Unit = {},
) {
    Row(
        Modifier.fillMaxWidth().padding(vertical = 12.dp).heightIn(min = 48.dp),
        Arrangement.spacedBy(12.dp),
        Alignment.CenterVertically,
    ) {
        if (onBack != null) IconAction(R.drawable.ic_back, tr("Retour"), onBack)
        if (isHome) Image(painterResource(R.drawable.logo_symbol), null, Modifier.height(44.dp))
        if (emoji != null) EmojiView(emoji, size = 36.dp)
        // Smaller rather than cut, whatever the language.
        Text(
            title, Modifier.weight(1f), style = MaterialTheme.typography.headlineMedium, maxLines = 1,
            overflow = TextOverflow.Ellipsis, autoSize = TextAutoSize.StepBased(16.sp, 28.sp, 1.sp),
        )
        actions()
    }
}

@Composable
fun IconAction(icon: Int, label: String, onClick: () -> Unit) {
    val source = remember { MutableInteractionSource() }
    val shape = MaterialTheme.shapes.small
    Surface(
        onClick,
        Modifier.size(48.dp).focusFrame(source, shape).raised(shape),
        shape = shape,
        color = Color.Transparent,
        contentColor = MaterialTheme.colorScheme.onSurface,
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

/** Follows a component from its installation to the first game that ran with it. */
@Composable
fun NewMark(text: String) = Row(Modifier.fillMaxWidth(), Arrangement.spacedBy(8.dp), Alignment.CenterVertically) {
    EmojiView(Emoji.New, size = 26.dp)
    Text(text, color = MaterialTheme.colorScheme.primary, style = MaterialTheme.typography.labelLarge)
}

/** Room left around the content of a screen. */
val screenPadding = PaddingValues(start = 20.dp, end = 20.dp, bottom = 24.dp)
