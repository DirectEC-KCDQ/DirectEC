// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.
package io.github.spetnaz971.directec.ui

import androidx.compose.animation.core.LinearEasing
import androidx.compose.animation.core.animateFloat
import androidx.compose.animation.core.animateFloatAsState
import androidx.compose.animation.core.infiniteRepeatable
import androidx.compose.animation.core.rememberInfiniteTransition
import androidx.compose.animation.core.tween
import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.Image
import androidx.compose.foundation.ScrollState
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.focusGroup
import androidx.compose.foundation.gestures.awaitEachGesture
import androidx.compose.foundation.gestures.awaitFirstDown
import androidx.compose.foundation.gestures.awaitHorizontalTouchSlopOrCancellation
import androidx.compose.foundation.gestures.horizontalDrag
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.interaction.collectIsFocusedAsState
import androidx.compose.foundation.interaction.collectIsHoveredAsState
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.FlowRow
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
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.foundation.text.TextAutoSize
import androidx.compose.foundation.text.input.InputTransformation
import androidx.compose.foundation.text.input.KeyboardActionHandler
import androidx.compose.foundation.text.input.TextFieldLineLimits
import androidx.compose.foundation.text.input.TextFieldState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.Button
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.SecureTextField
import androidx.compose.material3.Slider
import androidx.compose.material3.SliderState
import androidx.compose.material3.Surface
import androidx.compose.material3.Switch
import androidx.compose.material3.Text
import androidx.compose.material3.TextField
import androidx.compose.material3.TextFieldColors
import androidx.compose.material3.TextFieldDefaults
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.runtime.withFrameNanos
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.alpha
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.draw.drawWithContent
import androidx.compose.ui.draw.rotate
import androidx.compose.ui.draw.scale
import androidx.compose.ui.draw.shadow
import androidx.compose.ui.focus.FocusDirection
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.geometry.CornerRadius
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.BlendMode
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.ColorFilter
import androidx.compose.ui.graphics.CompositingStrategy
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.Shape
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.graphics.StrokeJoin
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.graphics.lerp
import androidx.compose.ui.graphics.luminance
import androidx.compose.ui.input.InputMode
import androidx.compose.ui.input.pointer.PointerType
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.input.pointer.positionChange
import androidx.compose.ui.layout.Layout
import androidx.compose.ui.layout.onPlaced
import androidx.compose.ui.layout.positionInParent
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.platform.LocalInputModeManager
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.semantics.ProgressBarRangeInfo
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.progressBarRangeInfo
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.semantics.stateDescription
import androidx.compose.ui.semantics.text
import androidx.compose.ui.text.AnnotatedString
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.Constraints
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.IntOffset
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import io.github.spetnaz971.directec.R
import io.github.spetnaz971.directec.core.tr
import kotlin.math.roundToInt

@Composable
fun Modifier.laid(shape: Shape): Modifier {
    val light = LocalLight.current
    val shade = light.shade
    val color = MaterialTheme.colorScheme.surfaceContainer
    if (light.cover < 1f) return background(color.copy(alpha = light.cover), shape)
    val lifted = if (!light.isDay) this else shadow(8.dp, shape, ambientColor = shade.copy(alpha = 0.14f), spotColor = shade.copy(alpha = 0.14f))
    return lifted.background(color, shape)
}

@Composable
fun Modifier.focusFrame(source: MutableInteractionSource, shape: Shape, growth: Float = 1.02f, isStart: Boolean = false): Modifier {
    val isFocused by source.collectIsFocusedAsState()
    val scale by animateFloatAsState(if (isFocused) growth else 1f, label = "focus")
    val color = if (isFocused) MaterialTheme.colorScheme.primary else Color.Transparent
    return kept(source, isStart).scale(scale).border(2.dp, color, shape)
}

@Composable
fun Modifier.lineFrame(source: MutableInteractionSource): Modifier {
    val isFocused by source.collectIsFocusedAsState()
    val isHovered by source.collectIsHoveredAsState()
    val colors = MaterialTheme.colorScheme
    return kept(source).drawBehind {
        val room = LINE_ROOM.toPx()
        val place = Offset(-room, 0f)
        val whole = Size(size.width + 2 * room, size.height)
        val round = CornerRadius(12.dp.toPx())
        if (isHovered) drawRoundRect(colors.onSurface, place, whole, round, alpha = HINT)
        if (isFocused) drawRoundRect(colors.primary, place, whole, round, Stroke(2.dp.toPx()))
    }
}

private val LINE_ROOM = 8.dp

@Composable
fun ActionButton(
    text: String,
    onClick: () -> Unit,
    modifier: Modifier = Modifier,
    isMain: Boolean = false,
    isEnabled: Boolean = true,
    icon: Int? = null,
    isStart: Boolean = false,
    detail: String? = null,
    isHarmful: Boolean = false,
    isTight: Boolean = false,
) {
    val source = remember { MutableInteractionSource() }
    val isFocused by source.collectIsFocusedAsState()
    val scale by animateFloatAsState(if (isFocused) 1.03f else 1f, label = "focus")
    val scheme = MaterialTheme.colorScheme
    val frame = BorderStroke(2.dp, if (isMain) scheme.onSurface else scheme.primary).takeIf { isFocused }
    val colors = ButtonDefaults.buttonColors(
        containerColor = if (isMain) scheme.primary else scheme.surfaceContainerHigh,
        contentColor = if (isMain) scheme.onPrimary else if (isHarmful) scheme.error else scheme.onSurface,
        disabledContainerColor = scheme.surfaceContainerHigh,
    )
    Button(
        onClick, modifier.kept(source, isStart).heightIn(min = if (detail == null) 48.dp else 60.dp).scale(scale), isEnabled, CircleShape, colors,
        border = frame, contentPadding = PaddingValues(horizontal = if (isTight) 10.dp else 22.dp, vertical = 8.dp), interactionSource = source,
    ) {
        if (icon != null) Icon(painterResource(icon), null, Modifier.padding(end = 8.dp).size(20.dp))
        val weight = if (isMain) FontWeight.SemiBold else FontWeight.Medium
        Column(horizontalAlignment = Alignment.CenterHorizontally) {
            Text(text, style = MaterialTheme.typography.titleMedium.copy(fontWeight = weight))
            if (detail != null) Text(detail, color = scheme.onSurfaceVariant, style = MaterialTheme.typography.bodySmall)
        }
    }
}

private const val STEAM_LOGO_SHAPE = 293.44f / 89.333f

@Composable
fun SteamLogo(
    height: Dp,
    modifier: Modifier = Modifier,
    color: Color = if (MaterialTheme.colorScheme.background.luminance() > 0.5f) Color.Black else Color.White,
) = Image(
    painterResource(R.drawable.steam_logo), "Steam", modifier.size(height * STEAM_LOGO_SHAPE, height),
    colorFilter = ColorFilter.tint(color),
)

private const val EPIC_LOGO_SHAPE = 485.374f / 563.226f

@Composable
fun EpicLogo(
    height: Dp,
    modifier: Modifier = Modifier,
    isOnDark: Boolean = MaterialTheme.colorScheme.background.luminance() <= 0.5f,
) = Image(
    painterResource(if (isOnDark) R.drawable.epic_logo_white else R.drawable.epic_logo_black), "Epic Games",
    modifier.size(height * EPIC_LOGO_SHAPE, height),
)

@Composable
fun Panel(modifier: Modifier = Modifier, title: String? = null, room: Dp = 20.dp, content: @Composable ColumnScope.() -> Unit) {
    Surface(modifier.laid(MaterialTheme.shapes.large), MaterialTheme.shapes.large, Color.Transparent, MaterialTheme.colorScheme.onSurface) {
        Column(Modifier.padding(room), Arrangement.spacedBy(12.dp)) {
            if (title != null) Text(title, style = MaterialTheme.typography.titleLarge)
            content()
        }
    }
}

@Composable
fun OutlinedText(text: String, style: TextStyle, modifier: Modifier = Modifier, outline: Float = 0.125f) = Box(modifier) {
    val width = with(LocalDensity.current) { style.fontSize.toPx() * outline }
    val line = style.copy(brush = SolidColor(Color.Black), drawStyle = Stroke(width, join = StrokeJoin.Round))
    Text(text, Modifier.clearAndSetSemantics {}, style = line)
    Text(text, style = style)
}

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
fun CheckRow(label: String, isOn: Boolean, onChange: (Boolean) -> Unit) {
    val source = remember { MutableInteractionSource() }
    Row(
        Modifier
            .fillMaxWidth()
            .lineFrame(source)
            .switched(isOn, source, Role.Checkbox, onChange = onChange)
            .heightIn(min = 48.dp),
        horizontalArrangement = Arrangement.spacedBy(12.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        CheckMark(isOn, Modifier.size(22.dp))
        Text(label, Modifier.weight(1f))
    }
}

@Composable
fun CheckMark(isOn: Boolean, modifier: Modifier = Modifier) {
    val colors = MaterialTheme.colorScheme
    val place by animateFloatAsState(if (isOn) 1f else 0f, label = "mark")
    Canvas(modifier) {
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

@Composable
fun SwitchRow(
    label: String,
    isOn: Boolean,
    onChange: (Boolean) -> Unit,
    help: String? = null,
    officialName: String? = null,
    isEnabled: Boolean = true,
) {
    val source = remember { MutableInteractionSource() }
    Row(
        Modifier
            .fillMaxWidth()
            .lineFrame(source)
            .switched(isOn, source, Role.Switch, isEnabled, onChange)
            .alpha(if (isEnabled) 1f else DISABLED)
            .padding(vertical = 6.dp),
        horizontalArrangement = Arrangement.spacedBy(16.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Column(Modifier.weight(1f), Arrangement.spacedBy(2.dp)) {
            Label(label, officialName)
            if (help != null) Help(help)
        }
        Toggle(isOn)
    }
}

@Composable
fun Label(text: String, officialName: String? = null) = FlowRow(
    horizontalArrangement = Arrangement.spacedBy(8.dp), itemVerticalAlignment = Alignment.CenterVertically,
) {
    Text(text, style = MaterialTheme.typography.titleMedium)
    if (officialName != null) Text(officialName, color = MaterialTheme.colorScheme.onSurfaceVariant, style = MaterialTheme.typography.labelMedium)
}

@Composable
fun Toggle(isOn: Boolean) {
    val colors = MaterialTheme.colorScheme
    val place by animateFloatAsState(if (isOn) 1f else 0f, label = "toggle")
    val isDay = LocalLight.current.isDay
    val track = lerp(if (isDay) colors.outlineVariant else colors.surfaceContainerHighest, colors.primary, place)
    val thumb = lerp(if (isDay) Color.White else colors.onSurfaceVariant, Color.White, place)
    Canvas(Modifier.size(48.dp, 28.dp)) {
        drawRoundRect(track, cornerRadius = CornerRadius(size.height / 2))
        val radius = size.height / 2 - 4.dp.toPx()
        drawCircle(thumb, radius, Offset(size.height / 2 + (size.width - size.height) * place, center.y))
    }
}

@Composable
fun ProgressLine(share: Float?, modifier: Modifier = Modifier) {
    val color = MaterialTheme.colorScheme.primary
    val track = MaterialTheme.colorScheme.surfaceContainerHighest
    val shown by animateFloatAsState(share ?: 0f, label = "progress")
    val run = if (share == null) {
        rememberInfiniteTransition(label = "wait").animateFloat(-RUNNER, 1f, infiniteRepeatable(tween(1400, easing = LinearEasing)), label = "run")
    } else {
        null
    }
    val range = if (share == null) ProgressBarRangeInfo.Indeterminate else ProgressBarRangeInfo(share.coerceIn(0f, 1f), 0f..1f)
    Canvas(modifier.fillMaxWidth().height(4.dp).clip(CircleShape).semantics { progressBarRangeInfo = range }) {
        drawRect(track)
        val start = run?.value ?: 0f
        val length = if (run == null) shown else RUNNER
        drawRoundRect(color, Offset(size.width * start, 0f), Size(size.width * length, size.height), CornerRadius(size.height / 2))
    }
}

private const val RUNNER = 0.35f

private const val DISABLED = 0.38f

@Composable
fun LinkRow(label: String, help: String, onClick: () -> Unit, picture: @Composable () -> Unit = {}) {
    val source = remember { MutableInteractionSource() }
    Row(
        Modifier
            .fillMaxWidth()
            .lineFrame(source)
            .clickable(source, null, role = Role.Button, onClick = onClick)
            .padding(vertical = 10.dp),
        horizontalArrangement = Arrangement.spacedBy(16.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Column(Modifier.weight(1f), Arrangement.spacedBy(2.dp)) {
            Text(label, style = MaterialTheme.typography.titleMedium)
            Help(help)
        }
        picture()
        Icon(painterResource(R.drawable.ic_next), null, Modifier.size(20.dp), tint = MaterialTheme.colorScheme.onSurfaceVariant)
    }
}

@Composable
fun Rule() = Box(Modifier.fillMaxWidth().height(1.dp).background(MaterialTheme.colorScheme.surfaceContainerHigh))

@Composable
fun ColumnScope.Fold(
    title: String,
    isOpen: Boolean,
    onChange: (Boolean) -> Unit,
    style: TextStyle = MaterialTheme.typography.titleMedium,
    detail: String? = null,
    count: Int? = null,
    content: @Composable ColumnScope.() -> Unit,
) {
    val source = remember { MutableInteractionSource() }
    val state = if (isOpen) tr("Ouvert") else tr("Replié")
    val soft = MaterialTheme.colorScheme.onSurfaceVariant
    Row(
        Modifier
            .fillMaxWidth()
            .lineFrame(source)
            .clickable(source, null, role = Role.Button) { onChange(!isOpen) }
            .semantics { stateDescription = state },
        horizontalArrangement = Arrangement.spacedBy(12.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Column(Modifier.weight(1f)) {
            Text(title, style = style)
            if (detail != null && !isOpen) {
                Text(detail, color = soft, maxLines = 1, overflow = TextOverflow.Ellipsis, style = MaterialTheme.typography.bodySmall)
            }
        }
        if (count != null) Text("$count", color = soft, style = MaterialTheme.typography.labelLarge)
        Icon(painterResource(R.drawable.ic_next), null, Modifier.size(20.dp).rotate(if (isOpen) -90f else 90f), tint = soft)
    }
    if (isOpen) content()
}

@Composable
fun <T> Ruled(lines: Iterable<T>, line: @Composable (T) -> Unit) {
    for ((index, value) in lines.withIndex()) {
        if (index > 0) Rule()
        line(value)
    }
}

@Composable
fun Window(
    onDismissRequest: () -> Unit,
    confirmButton: @Composable () -> Unit,
    dismissButton: @Composable (() -> Unit)? = null,
    title: @Composable (() -> Unit)? = null,
    isStartInside: Boolean = false,
    text: @Composable (() -> Unit)? = null,
) {
    val sounds = LocalSounds.current
    val harmless = remember { FocusRequester() }
    val heard = { part: @Composable () -> Unit ->
        @Composable { CompositionLocalProvider(LocalPlace provides null) { Heard(sounds, part) } }
    }
    val first = { part: @Composable () -> Unit ->
        heard {
            val input = LocalInputModeManager.current
            Box(Modifier.focusRequester(harmless).focusGroup()) { part() }
            LaunchedEffect(Unit) {
                withFrameNanos {}
                if (input.inputMode == InputMode.Keyboard && !isStartInside) harmless.requestFocus()
            }
        }
    }
    AlertDialog(
        onDismissRequest, if (dismissButton == null) first(confirmButton) else heard(confirmButton),
        Modifier.listened(sounds), dismissButton?.let(first),
        title = title, text = text?.let(heard), containerColor = MaterialTheme.colorScheme.surfaceContainer,
    )
}

val TextFieldState.content get() = text.toString()

@Composable
fun Field(
    state: TextFieldState,
    modifier: Modifier = Modifier,
    label: String? = null,
    minLines: Int = 1,
    isSingleLine: Boolean = minLines == 1,
    keyboard: KeyboardOptions = KeyboardOptions.Default,
    accepts: ((Char) -> Boolean)? = null,
    onDone: (() -> Unit)? = null,
) {
    val source = remember { MutableInteractionSource() }
    var isAsked by remember { mutableStateOf(false) }
    TextField(
        state, modifier.kept(source).crossed(state.takeIf { !isSingleLine }) { isAsked = it }.fieldFrame(source),
        inputTransformation = accepts?.let { InputTransformation { if (!asCharSequence().all(it)) replace(0, length, asCharSequence().filter(it)) } },
        keyboardOptions = keyboard.copy(showKeyboardOnFocus = isAsked || isTouched()),
        onKeyboardAction = onDone?.let { KeyboardActionHandler { _ -> it() } },
        lineLimits = if (isSingleLine) TextFieldLineLimits.SingleLine else TextFieldLineLimits.MultiLine(minLines),
        label = label?.let { { Text(it) } }, shape = FIELD_SHAPE, interactionSource = source,
        colors = fieldColors(),
    )
}

@Composable
fun SecretField(state: TextFieldState, modifier: Modifier = Modifier, onDone: () -> Unit) {
    val source = remember { MutableInteractionSource() }
    var isAsked by remember { mutableStateOf(false) }
    SecureTextField(
        state, modifier.kept(source).crossed { isAsked = it }.fieldFrame(source),
        keyboardOptions = KeyboardOptions(
            keyboardType = KeyboardType.Password, imeAction = ImeAction.Done,
            showKeyboardOnFocus = isAsked || isTouched(),
        ),
        onKeyboardAction = { onDone() }, shape = FIELD_SHAPE, interactionSource = source,
        colors = fieldColors(),
    )
}

private val FIELD_SHAPE = RoundedCornerShape(16.dp)

@Composable
fun Modifier.fieldFrame(source: MutableInteractionSource, shape: Shape = FIELD_SHAPE): Modifier {
    val isFocused by source.collectIsFocusedAsState()
    return border(2.dp, if (isFocused) MaterialTheme.colorScheme.primary else Color.Transparent, shape)
}

@Composable
private fun fieldColors(): TextFieldColors {
    val container = MaterialTheme.colorScheme.surfaceContainerHighest
    return TextFieldDefaults.colors(
        focusedContainerColor = container, unfocusedContainerColor = container,
        focusedIndicatorColor = Color.Transparent, unfocusedIndicatorColor = Color.Transparent,
    )
}

@Composable
fun <T> PickRow(
    label: String,
    help: String,
    options: List<Pair<T, String>>,
    selected: T?,
    onSelect: (T) -> Unit,
    isNew: (T) -> Boolean = { false },
    isValueApart: Boolean = false,
    officialName: String? = null,
    detailOf: (T) -> String? = { null },
    legend: List<String> = emptyList(),
) {
    var isOpen by remember { mutableStateOf(false) }
    val source = remember { MutableInteractionSource() }
    val colors = MaterialTheme.colorScheme
    val value = options.find { it.first == selected }?.second
    Row(
        Modifier
            .fillMaxWidth()
            .lineFrame(source)
            .clickable(source, null, role = Role.Button) { isOpen = true }
            .padding(vertical = 8.dp),
        Arrangement.spacedBy(12.dp),
        Alignment.CenterVertically,
    ) {
        Column(Modifier.weight(1f), Arrangement.spacedBy(2.dp)) {
            Label(label, officialName)
            val detail = selected?.let(detailOf)
            Help(if (isValueApart) help else listOfNotNull(value ?: help, detail).joinToString(" · "))
        }
        if (isValueApart && value != null) Text(value, color = colors.onSurfaceVariant, style = MaterialTheme.typography.labelLarge)
        if (options.any { isNew(it.first) }) EmojiView(Emoji.New, size = 24.dp)
        Icon(painterResource(R.drawable.ic_next), null, Modifier.size(20.dp), tint = MaterialTheme.colorScheme.onSurfaceVariant)
    }
    if (!isOpen) return
    Window(
        onDismissRequest = { isOpen = false },
        title = { Text(label, style = MaterialTheme.typography.titleLarge) },
        isStartInside = options.any { it.first == selected },
        text = {
            Column(Modifier.verticalScroll(rememberScrollState()).selectableGroup()) {
                Help(help, Modifier.padding(bottom = 8.dp))
                for ((value, name) in options) {
                    OptionRow(name, value == selected, isNew(value), detailOf(value)) {
                        isOpen = false
                        onSelect(value)
                    }
                }
                Legend(legend, Modifier.padding(top = 12.dp))
            }
        },
        confirmButton = { ActionButton(tr("Fermer"), { isOpen = false }) },
    )
}

@Composable
private fun OptionRow(name: String, isSelected: Boolean, isNew: Boolean, detail: String?, onClick: () -> Unit) {
    val source = remember { MutableInteractionSource() }
    val isFocused by source.collectIsFocusedAsState()
    val first = remember { FocusRequester() }
    val colors = MaterialTheme.colorScheme
    val shape = MaterialTheme.shapes.small
    if (isSelected) LaunchedEffect(Unit) { first.requestFocus() }
    Row(
        Modifier
            .fillMaxWidth()
            .heightIn(min = 48.dp)
            .focusRequester(first)
            .background(if (isSelected) colors.secondaryContainer else Color.Transparent, shape)
            .border(2.dp, if (isFocused) colors.primary else Color.Transparent, shape)
            .hinted(source, shape)
            .selectable(isSelected, source, null, role = Role.RadioButton, onClick = onClick)
            .padding(horizontal = 14.dp, vertical = 10.dp),
        Arrangement.spacedBy(10.dp),
        Alignment.CenterVertically,
    ) {
        Column(Modifier.weight(1f)) {
            Text(
                name, color = if (isSelected) colors.onSecondaryContainer else colors.onSurface,
                fontWeight = if (isSelected) FontWeight.SemiBold else FontWeight.Medium, style = MaterialTheme.typography.bodyMedium,
            )
            detail?.let {
                Text(it, color = if (isSelected) colors.onSecondaryContainer else colors.onSurfaceVariant, style = MaterialTheme.typography.bodySmall)
            }
        }
        if (isNew) EmojiView(Emoji.New, size = 22.dp)
    }
}

@Composable
fun Legend(lines: List<String>, modifier: Modifier = Modifier) {
    if (lines.isEmpty()) return
    Column(modifier.fillMaxWidth(), Arrangement.spacedBy(4.dp)) {
        Text(tr("Légende"), style = MaterialTheme.typography.labelLarge)
        for (line in lines) Help(line)
    }
}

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

@Composable
fun SliderRow(label: String, value: Int, range: IntRange, step: Int, onChange: (Int) -> Unit, description: String = label) = Column {
    val colors = MaterialTheme.colorScheme
    Row(Modifier.fillMaxWidth(), Arrangement.spacedBy(12.dp)) {
        Text(
            label, Modifier.weight(1f).semantics { text = AnnotatedString("$label : $value %") },
            style = MaterialTheme.typography.titleMedium,
        )
        Text("$value %", Modifier.clearAndSetSemantics {}, color = colors.onSecondaryContainer, style = MaterialTheme.typography.titleMedium)
    }
    val slider = remember {
        SliderState(
            value.toFloat(),
            steps = (range.last - range.first) / step - 1,
            trackRange = range.first.toFloat()..range.last.toFloat(),
        )
    }
    val source = remember { MutableInteractionSource() }
    val isFocused by source.collectIsFocusedAsState()
    Slider(
        slider,
        {
            slider.value = it
            onChange(it.roundToInt())
        },
        Modifier.kept(source).semantics { contentDescription = description },
        interactionSource = source,
        thumb = {
            val frame = if (isFocused) Modifier.border(3.dp, colors.onSurface, CircleShape) else Modifier
            Box(Modifier.size(22.dp).then(frame).background(colors.primary, CircleShape))
        },
        track = {
            val share = (it.value - range.first) / (range.last - range.first)
            Canvas(Modifier.fillMaxWidth().height(4.dp)) {
                val round = CornerRadius(size.height / 2)
                drawRoundRect(colors.surfaceContainerHighest, cornerRadius = round)
                drawRoundRect(colors.primary, size = Size(size.width * share, size.height), cornerRadius = round)
            }
        },
    )
}

@Composable
fun <T> Choice(
    options: List<Pair<T, String>>,
    selected: T?,
    onSelect: (T) -> Unit,
    modifier: Modifier = Modifier,
    isNew: (T) -> Boolean = { false },
    isEnabled: (T) -> Boolean = { true },
    fills: Boolean = false,
    height: Dp = 42.dp,
) {
    val scroll = rememberScrollState()
    var chosen by remember { mutableStateOf<IntRange?>(null) }
    LaunchedEffect(chosen, scroll.maxValue) {
        val place = chosen ?: return@LaunchedEffect
        scroll.scrollTo((place.first + place.last - scroll.viewportSize) / 2)
    }
    val shape = RoundedCornerShape(15.dp)
    Shared(
        (if (fills) modifier.fillMaxWidth() else modifier)
            .selectableGroup()
            .clip(shape)
            .background(MaterialTheme.colorScheme.surfaceContainerHigh)
            .fadingEnds(scroll)
            .horizontalScroll(scroll)
            .pulled(scroll)
            .padding(3.dp),
    ) {
        for ((value, label) in options) {
            val isSelected = value == selected
            val place = Modifier.onPlaced {
                val start = it.positionInParent().x.roundToInt()
                if (isSelected) chosen = start..start + it.size.width
            }
            Chip(label, isSelected, { onSelect(value) }, isNew(value), isEnabled(value), place, height)
        }
    }
}

@Composable
private fun Shared(modifier: Modifier, content: @Composable () -> Unit) = Layout(content, modifier) { items, limits ->
    val gap = 2.dp.roundToPx()
    val wanted = items.map { it.maxIntrinsicWidth(limits.maxHeight) }
    val left = (limits.minWidth - wanted.sum() - gap * (items.size - 1)).coerceAtLeast(0)
    val placed = items.mapIndexed { index, item ->
        val more = left / items.size + if (index < left % items.size) 1 else 0
        item.measure(Constraints(minWidth = wanted[index] + more, maxWidth = wanted[index] + more, maxHeight = limits.maxHeight))
    }
    val height = (placed.maxOfOrNull { it.height } ?: 0).coerceAtLeast(limits.minHeight)
    layout(placed.sumOf { it.width } + gap * (placed.size - 1).coerceAtLeast(0), height) {
        var x = 0
        for (item in placed) {
            item.placeRelative(x, (height - item.height) / 2)
            x += item.width + gap
        }
    }
}

private fun Modifier.pulled(scroll: ScrollState) = pointerInput(scroll) {
    awaitEachGesture {
        val down = awaitFirstDown(requireUnconsumed = false)
        if (down.type != PointerType.Mouse) return@awaitEachGesture
        val start = awaitHorizontalTouchSlopOrCancellation(down.id) { change, _ -> change.consume() } ?: return@awaitEachGesture
        horizontalDrag(start.id) {
            scroll.dispatchRawDelta(-it.positionChange().x)
            it.consume()
        }
    }
}

private fun Modifier.fadingEnds(scroll: ScrollState) = graphicsLayer { compositingStrategy = CompositingStrategy.Offscreen }.drawWithContent {
    drawContent()
    val width = 28.dp.toPx().coerceAtMost(size.width / 2)
    val ends = listOf(Color.Transparent, Color.Black)
    if (scroll.value > 0) {
        drawRect(Brush.horizontalGradient(ends, 0f, width), size = Size(width, size.height), blendMode = BlendMode.DstIn)
    }
    if (scroll.value < scroll.maxValue) {
        val start = size.width - width
        drawRect(Brush.horizontalGradient(ends.reversed(), start, size.width), Offset(start, 0f), Size(width, size.height), blendMode = BlendMode.DstIn)
    }
}

private val HALF = 96.dp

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
            .hinted(source, CircleShape)
            .background(colors.surfaceContainerHigh, CircleShape)
            .switched(isSecond, source, Role.Switch, onChange = onChange)
            .semantics { stateDescription = chosen },
    ) {
        Box(
            Modifier
                .offset { IntOffset((HALF.toPx() * place).roundToInt(), 0) }
                .size(HALF, 48.dp)
                .padding(4.dp)
                .background(light.chosen, CircleShape),
        )
        Row(Modifier.fillMaxHeight(), verticalAlignment = Alignment.CenterVertically) {
            for (side in listOf(first, second)) {
                Text(
                    side, Modifier.width(HALF).padding(horizontal = 12.dp),
                    color = if (side == chosen) colors.onSecondaryContainer else colors.onSurfaceVariant,
                    textAlign = TextAlign.Center, maxLines = 1, style = MaterialTheme.typography.labelLarge,
                    autoSize = TextAutoSize.StepBased(10.sp, 14.sp, 0.5.sp),
                )
            }
        }
    }
}

private val cyrillicLetters = '\u0400'..'\u045F'

@Composable
private fun Chip(label: String, isSelected: Boolean, onClick: () -> Unit, isNew: Boolean, isEnabled: Boolean, modifier: Modifier, height: Dp) {
    val source = remember { MutableInteractionSource() }
    val colors = MaterialTheme.colorScheme
    val shape = MaterialTheme.shapes.small
    val isFocused by source.collectIsFocusedAsState()
    Surface(
        modifier.kept(source).height(height).hinted(source, shape).selectable(isSelected, source, null, isEnabled, Role.RadioButton, onClick),
        shape,
        if (isSelected) LocalLight.current.chosen else Color.Transparent,
        when {
            isSelected -> colors.onSecondaryContainer
            isEnabled -> colors.onSurfaceVariant
            else -> colors.onSurfaceVariant.copy(alpha = 0.38f)
        },
        border = BorderStroke(2.dp, colors.primary).takeIf { isFocused },
    ) {
        Row(Modifier.padding(horizontal = 15.dp), Arrangement.Center, Alignment.CenterVertically) {
            if (isNew) {
                val description = tr("Nouveau")
                Box(Modifier.padding(end = 8.dp).semantics { contentDescription = description }) { EmojiView(Emoji.New, size = 22.dp) }
            }
            val family = if (label.any { it in cyrillicLetters }) Montserrat else null
            val weight = if (isSelected) FontWeight.SemiBold else FontWeight.Medium
            Text(label, fontFamily = family, fontWeight = weight, maxLines = 1, style = MaterialTheme.typography.labelLarge)
        }
    }
}

@Composable
fun ScreenTitle(
    title: String,
    onBack: (() -> Unit)?,
    onTwice: (() -> Unit)? = null,
    actions: @Composable () -> Unit = {},
) {
    val place = LocalPlace.current
    val entered = if (onBack == null) Modifier else Modifier.enteredBy(FocusDirection.Up) { place?.hasFocus == true }
    Row(
        entered.fillMaxWidth().padding(vertical = 12.dp).heightIn(min = 48.dp),
        Arrangement.spacedBy(12.dp),
        Alignment.CenterVertically,
    ) {
        if (onBack != null) IconAction(R.drawable.ic_back, tr("Retour"), onBack)
        if (onTwice != null) Box(Modifier.weight(1f)) { Brand(title, onTwice) } else Text(
            title, Modifier.weight(1f), style = MaterialTheme.typography.headlineMedium, maxLines = 1,
            overflow = TextOverflow.Ellipsis, autoSize = TextAutoSize.StepBased(16.sp, 25.sp, 1.sp),
        )
        actions()
    }
}

@Composable
fun IconAction(icon: Int, label: String, onClick: () -> Unit, isEnabled: Boolean = true) {
    val source = remember { MutableInteractionSource() }
    Surface(
        onClick,
        Modifier.size(48.dp).focusFrame(source, CircleShape),
        isEnabled,
        shape = CircleShape,
        color = MaterialTheme.colorScheme.surfaceContainerHigh,
        contentColor = MaterialTheme.colorScheme.onSurface.copy(alpha = if (isEnabled) 1f else DISABLED),
        interactionSource = source,
    ) {
        Icon(painterResource(icon), label, Modifier.padding(13.dp))
    }
}

@Composable
fun Badge(text: String, isWarning: Boolean = false, isSoft: Boolean = false) {
    val colors = MaterialTheme.colorScheme
    Surface(
        shape = RoundedCornerShape(10.dp),
        color = if (isWarning) colors.errorContainer else if (isSoft) colors.surfaceContainerHighest else colors.secondaryContainer,
        contentColor = if (isWarning) colors.onErrorContainer else if (isSoft) colors.onSurfaceVariant else colors.onSecondaryContainer,
    ) {
        Text(text, Modifier.padding(horizontal = 8.dp, vertical = 3.dp), style = MaterialTheme.typography.labelMedium)
    }
}

@Composable
fun NewMark(text: String) = Row(Modifier.fillMaxWidth(), Arrangement.spacedBy(8.dp), Alignment.CenterVertically) {
    EmojiView(Emoji.New, size = 26.dp)
    Text(text, color = MaterialTheme.colorScheme.primary, style = MaterialTheme.typography.labelLarge)
}

val screenPadding = PaddingValues(start = 20.dp, end = 20.dp, bottom = 24.dp)
