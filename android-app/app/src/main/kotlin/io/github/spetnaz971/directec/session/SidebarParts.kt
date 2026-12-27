// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.
package io.github.spetnaz971.directec.session

import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.RowScope
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.widthIn
import androidx.compose.material3.Icon
import androidx.compose.material3.LocalMinimumInteractiveComponentSize
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.rotate
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusProperties
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.input.key.Key
import androidx.compose.ui.input.key.KeyEventType
import androidx.compose.ui.input.key.key
import androidx.compose.ui.input.key.onKeyEvent
import androidx.compose.ui.input.key.type
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.semantics.stateDescription
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import io.github.spetnaz971.directec.R
import io.github.spetnaz971.directec.core.tr
import io.github.spetnaz971.directec.ui.Choice
import io.github.spetnaz971.directec.ui.SliderRow
import io.github.spetnaz971.directec.ui.SwitchRow
import io.github.spetnaz971.directec.ui.Toggle
import io.github.spetnaz971.directec.ui.focusFrame
import io.github.spetnaz971.directec.ui.switched

internal val TARGET = 54.dp
internal val GAP = 8.dp
private val LEAST_TILE = 80.dp
private val LARGEST_TILE = 108.dp

@Composable
private fun Modifier.card() = background(MaterialTheme.colorScheme.surfaceContainerHigh, MaterialTheme.shapes.medium)

@Composable
internal fun Modifier.leadsTo(layout: SidebarLayout, spot: Spot): Modifier {
    val requester = remember { FocusRequester() }
    LaunchedEffect(Unit) { if (layout.left == spot && requester.requestFocus()) layout.left = null }
    return focusRequester(requester)
}

internal fun tileHeight(room: Dp, others: Dp, rows: Int): Dp =
    ((room - others - GAP * (rows - 1)) / rows).coerceIn(LEAST_TILE, LARGEST_TILE)

@Composable
internal fun Pair(content: @Composable RowScope.() -> Unit) = Row(Modifier.fillMaxWidth(), Arrangement.spacedBy(GAP), content = content)

@Composable
private fun TileContent(icon: Int, title: String, state: String, isLit: Boolean, mark: @Composable () -> Unit) {
    val colors = MaterialTheme.colorScheme
    Row(Modifier.fillMaxWidth(), Arrangement.SpaceBetween, Alignment.CenterVertically) {
        val tint = if (isLit) colors.onSecondaryContainer else colors.onSurfaceVariant
        Icon(painterResource(icon), null, Modifier.size(22.dp), tint = tint)
        mark()
    }
    Column {
        val style = MaterialTheme.typography.titleMedium.copy(fontWeight = FontWeight.SemiBold, lineHeight = 20.sp)
        Text(title, maxLines = 1, overflow = TextOverflow.Ellipsis, style = style)
        Text(state, color = colors.onSurfaceVariant, maxLines = 1, overflow = TextOverflow.Ellipsis, style = MaterialTheme.typography.bodySmall.copy(lineHeight = 16.sp))
    }
}

private val TILE_ROOM = Modifier.padding(horizontal = 12.dp, vertical = 7.dp)

@Composable
internal fun RowScope.LinkTile(layout: SidebarLayout, part: Part, icon: Int, title: String, state: String, height: Dp) {
    val source = remember { MutableInteractionSource() }
    val spot = Spot(part)
    Column(
        Modifier.weight(1f).height(height).leadsTo(layout, spot).focusFrame(source, MaterialTheme.shapes.medium, growth = 1f).card()
            .clickable(source, null, role = Role.Button) { layout.open(spot) }.then(TILE_ROOM),
        Arrangement.SpaceBetween,
    ) { TileContent(icon, title, state, isLit = false) {} }
}

@Composable
internal fun RowScope.SwitchTile(icon: Int, title: String, state: String, isOn: Boolean, height: Dp, onChange: (Boolean) -> Unit) {
    val source = remember { MutableInteractionSource() }
    Column(
        Modifier.weight(1f).height(height).focusFrame(source, MaterialTheme.shapes.medium, growth = 1f).card()
            .switched(isOn, source, Role.Switch, onChange = onChange).then(TILE_ROOM),
        Arrangement.SpaceBetween,
    ) { TileContent(icon, title, state, isOn) { Toggle(isOn) } }
}

@Composable
internal fun SwitchCard(label: String, isOn: Boolean, onChange: (Boolean) -> Unit, help: String? = null) =
    Box(Modifier.fillMaxWidth().card().padding(horizontal = 14.dp).heightIn(min = TARGET), Alignment.Center, propagateMinConstraints = true) {
        SwitchRow(label, isOn, onChange, help)
    }

@Composable
internal fun SliderCard(label: String, value: Int, range: IntRange, step: Int, onChange: (Int) -> Unit, description: String = label) =
    Box(Modifier.fillMaxWidth().card().padding(start = 14.dp, top = 3.dp, end = 14.dp)) {
        CompositionLocalProvider(LocalMinimumInteractiveComponentSize provides 28.dp) {
            SliderRow(label, value, range, step, onChange, description)
        }
    }

@Composable
internal fun <T> Segments(options: List<Pair<T, String>>, selected: T?, onSelect: (T) -> Unit, isEnabled: (T) -> Boolean = { true }) =
    Choice(options, selected, onSelect, isEnabled = isEnabled, fills = true, height = TARGET - 6.dp)

@Composable
internal fun <T> StepRow(label: String, options: List<Pair<T, String>>, selected: T, onSelect: (T) -> Unit) {
    val index = options.indexOfFirst { it.first == selected }.coerceAtLeast(0)
    val turn = { by: Int -> onSelect(options[(index + by).mod(options.size)].first) }
    val value = options[index].second
    val source = remember { MutableInteractionSource() }
    val turned = Modifier.onKeyEvent {
        val by = when (it.key) {
            Key.DirectionLeft -> -1
            Key.DirectionRight -> 1
            else -> return@onKeyEvent false
        }
        if (it.type == KeyEventType.KeyDown) turn(by)
        true
    }
    Row(
        Modifier.fillMaxWidth().heightIn(min = TARGET).focusFrame(source, MaterialTheme.shapes.medium, growth = 1f).card().then(turned)
            .clickable(source, null, role = Role.Button) { turn(1) }.semantics { stateDescription = value }.padding(start = 14.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Text(label, Modifier.weight(1f), style = MaterialTheme.typography.titleMedium)
        Arrow(tr("Précédent"), 180f) { turn(-1) }
        Text(
            value, Modifier.widthIn(min = 92.dp), MaterialTheme.colorScheme.onSecondaryContainer, textAlign = TextAlign.Center,
            maxLines = 1, style = MaterialTheme.typography.titleMedium,
        )
        Arrow(tr("Suivant"), 0f) { turn(1) }
    }
}

@Composable
private fun Arrow(description: String, angle: Float, onClick: () -> Unit) = Box(
    Modifier.size(44.dp, TARGET).focusProperties { canFocus = false }.clickable(null, null, role = Role.Button, onClick = onClick)
        .semantics { contentDescription = description },
    Alignment.Center,
) { Icon(painterResource(R.drawable.ic_next), null, Modifier.size(18.dp).rotate(angle), tint = MaterialTheme.colorScheme.onSurfaceVariant) }

@Composable
internal fun GoRow(layout: SidebarLayout, spot: Spot, detail: String, title: String = spot.title) {
    val source = remember { MutableInteractionSource() }
    Row(
        Modifier.fillMaxWidth().heightIn(min = TARGET).leadsTo(layout, spot).focusFrame(source, MaterialTheme.shapes.medium, growth = 1f).card()
            .clickable(source, null, role = Role.Button) { layout.open(spot) }.padding(horizontal = 14.dp, vertical = 5.dp),
        Arrangement.spacedBy(12.dp),
        Alignment.CenterVertically,
    ) {
        Titled(title, detail, Modifier.weight(1f))
        Icon(painterResource(R.drawable.ic_next), null, Modifier.size(18.dp), tint = MaterialTheme.colorScheme.onSurfaceVariant)
    }
}

@Composable
internal fun FactCard(title: String, detail: String) = Row(
    Modifier.fillMaxWidth().heightIn(min = TARGET).card().padding(horizontal = 14.dp, vertical = 5.dp),
    verticalAlignment = Alignment.CenterVertically,
) { Titled(title, detail) }

@Composable
private fun Titled(title: String, detail: String, modifier: Modifier = Modifier) = Column(modifier) {
    Text(title, maxLines = 1, overflow = TextOverflow.Ellipsis, style = MaterialTheme.typography.titleMedium)
    Text(detail, color = MaterialTheme.colorScheme.onSurfaceVariant, style = MaterialTheme.typography.bodySmall)
}

@Composable
internal fun <T> Grid(all: List<T>, columns: Int = 3, cell: @Composable RowScope.(T) -> Unit) {
    for (line in all.chunked(columns)) {
        Row(Modifier.fillMaxWidth(), Arrangement.spacedBy(GAP)) {
            for (one in line) cell(one)
            repeat(columns - line.size) { Spacer(Modifier.weight(1f)) }
        }
    }
}

@Composable
internal fun RowScope.Cell(text: String, isChosen: Boolean, modifier: Modifier = Modifier, onClick: () -> Unit) {
    val source = remember { MutableInteractionSource() }
    val colors = MaterialTheme.colorScheme
    val back = if (isChosen) colors.secondaryContainer else colors.surfaceContainerHigh
    Box(
        modifier.weight(1f).heightIn(min = TARGET).focusFrame(source, MaterialTheme.shapes.medium, growth = 1f)
            .background(back, MaterialTheme.shapes.medium).clickable(source, null, role = Role.Button, onClick = onClick).padding(6.dp),
        Alignment.Center,
    ) {
        val color = if (isChosen) colors.onSecondaryContainer else colors.onSurface
        Text(text, color = color, textAlign = TextAlign.Center, maxLines = 2, style = MaterialTheme.typography.titleSmall)
    }
}

@Composable
internal fun Heading(text: String) = Text(
    text, Modifier.padding(start = 4.dp, top = 2.dp), MaterialTheme.colorScheme.onSurfaceVariant, style = MaterialTheme.typography.bodySmall,
)

@Composable
internal fun LoadedRow(label: String, value: String) = Row(Modifier.fillMaxWidth().padding(horizontal = 4.dp), Arrangement.spacedBy(12.dp)) {
    val style = MaterialTheme.typography.bodyMedium
    Text(label, color = MaterialTheme.colorScheme.onSurfaceVariant, style = style)
    Text(value, Modifier.weight(1f), fontWeight = FontWeight.Medium, textAlign = TextAlign.End, style = style)
}

@Composable
internal fun Notice(text: String) = Text(
    text, Modifier.padding(horizontal = 4.dp), MaterialTheme.colorScheme.primary, style = MaterialTheme.typography.bodyMedium,
)

@Composable
internal fun KeyMark(name: String, modifier: Modifier = Modifier, isOnMain: Boolean = false) {
    val colors = MaterialTheme.colorScheme
    val back = if (isOnMain) colors.onPrimary.copy(alpha = 0.14f) else colors.surfaceContainerHighest
    Box(modifier.height(28.dp).widthIn(min = 28.dp).background(back, MaterialTheme.shapes.medium).padding(horizontal = 9.dp), Alignment.Center) {
        Text(name, color = if (isOnMain) colors.onPrimary else colors.onSurface, style = MaterialTheme.typography.labelMedium.copy(fontWeight = FontWeight.SemiBold))
    }
}
