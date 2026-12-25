// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.
package io.github.spetnaz971.directec.ui

import android.os.SystemClock
import android.view.Choreographer
import android.view.InputDevice
import android.view.KeyEvent
import android.view.MotionEvent
import android.view.View
import androidx.compose.foundation.focusGroup
import androidx.compose.foundation.gestures.BringIntoViewSpec
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.interaction.collectIsFocusedAsState
import androidx.compose.foundation.interaction.collectIsHoveredAsState
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.text.input.TextFieldState
import androidx.compose.material3.MaterialTheme
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.currentCompositeKeyHashCode
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableLongStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.Saver
import androidx.compose.runtime.setValue
import androidx.compose.runtime.staticCompositionLocalOf
import androidx.compose.runtime.withFrameNanos
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.drawWithContent
import androidx.compose.ui.focus.FocusDirection
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusProperties
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.focus.onFocusChanged
import androidx.compose.ui.graphics.Shape
import androidx.compose.ui.graphics.drawOutline
import androidx.compose.ui.input.InputMode
import androidx.compose.ui.input.key.Key
import androidx.compose.ui.input.key.KeyEventType
import androidx.compose.ui.input.key.isShiftPressed
import androidx.compose.ui.input.key.key
import androidx.compose.ui.input.key.onPreviewKeyEvent
import androidx.compose.ui.input.key.type
import androidx.compose.ui.platform.LocalFocusManager
import androidx.compose.ui.platform.LocalInputModeManager
import androidx.compose.ui.platform.LocalSoftwareKeyboardController
import androidx.compose.ui.text.TextRange
import kotlin.math.abs
import kotlinx.coroutines.delay

class Place(var last: Long) {
    var wanted by mutableLongStateOf(NOWHERE)

    var start: FocusRequester? = null
    var hasFocus = false

    var isTyping = false

    companion object {
        const val NOWHERE = 0L
    }
}

class Keys(places: Map<String, Long> = emptyMap()) {
    private val places = places.mapValues { Place(it.value) }.toMutableMap()
    var isOnTabs by mutableStateOf(false)
    var isOnPage by mutableStateOf(false)

    var mode: InputMode? = null

    fun placeOf(screen: String) = places.getOrPut(screen) { Place(Place.NOWHERE) }

    fun keep(screens: Collection<String>) {
        places.keys.retainAll(screens.toSet())
    }

    companion object {
        val saver = Saver<Keys, HashMap<String, Long>>({ keys -> HashMap(keys.places.mapValues { it.value.last }) }, ::Keys)
    }
}

val LocalPlace = staticCompositionLocalOf<Place?> { null }

private const val PATIENCE = 8
private const val LONG_PATIENCE = 50

@Composable
fun Keyed(screen: String, isCovered: Boolean, keys: Keys, content: @Composable () -> Unit) {
    val place = remember { keys.placeOf(screen) }
    val input = LocalInputModeManager.current
    val all = remember { FocusRequester() }
    CompositionLocalProvider(LocalPlace provides place) {
        val watched = Modifier.onFocusChanged {
            place.hasFocus = it.hasFocus
            keys.isOnPage = it.hasFocus
        }
        Box(watched.focusRequester(all).focusGroup()) { content() }
    }
    DisposableEffect(Unit) {
        onDispose {
            place.hasFocus = false
            place.isTyping = false
        }
    }
    LaunchedEffect(input.inputMode, isCovered) {
        val isWanted = keys.mode != InputMode.Keyboard
        keys.mode = input.inputMode
        if (input.inputMode != InputMode.Keyboard || isCovered || place.isTyping || keys.isOnTabs && !isWanted) return@LaunchedEffect
        place.wanted = place.last
        repeat(PATIENCE) {
            withFrameNanos {}
            val start = place.start
            when {
                place.last == Place.NOWHERE && start != null -> return@LaunchedEffect start.requestFocus().let {}
                place.last != Place.NOWHERE && place.wanted == Place.NOWHERE -> return@LaunchedEffect
            }
        }
        place.wanted = Place.NOWHERE
        repeat(LONG_PATIENCE) {
            if (place.hasFocus || keys.isOnTabs && !isWanted || all.requestFocus()) return@LaunchedEffect
            delay(100)
        }
    }
}

@Composable
fun Modifier.kept(source: MutableInteractionSource, isStart: Boolean = false): Modifier {
    val place = LocalPlace.current ?: return this
    val self = currentCompositeKeyHashCode
    val requester = remember { FocusRequester() }
    val isFocused by source.collectIsFocusedAsState()
    LaunchedEffect(isFocused) { if (isFocused) place.last = self }
    LaunchedEffect(place.wanted) {
        if (place.wanted == self && requester.requestFocus()) place.wanted = Place.NOWHERE
    }
    if (isStart) {
        DisposableEffect(Unit) {
            place.start = requester
            onDispose { if (place.start === requester) place.start = null }
        }
    }
    return focusRequester(requester)
}

private val arrows = listOf(FocusDirection.Up, FocusDirection.Down, FocusDirection.Left, FocusDirection.Right)

fun Modifier.enteredBy(direction: FocusDirection, first: FocusRequester? = null, isFromSomewhere: () -> Boolean) = focusProperties {
    onEnter = {
        when (requestedFocusDirection) {
            direction -> first?.requestFocus()
            in arrows -> if (isFromSomewhere()) cancelFocusChange()
        }
    }
}.focusGroup()

@Composable
fun isTouched() = LocalInputModeManager.current.inputMode == InputMode.Touch

@Composable
fun Modifier.crossed(lines: TextFieldState? = null, onAsk: (Boolean) -> Unit): Modifier {
    val focus = LocalFocusManager.current
    val keyboard = LocalSoftwareKeyboardController.current
    val place = LocalPlace.current
    val watched = onFocusChanged {
        place?.isTyping = it.hasFocus
        if (!it.hasFocus) onAsk(false)
    }
    return watched.onPreviewKeyEvent {
        if (it.type != KeyEventType.KeyDown) return@onPreviewKeyEvent false
        val isByPad = isOfPad(it.nativeKeyEvent)
        val direction = when (it.key) {
            Key.DirectionUp -> FocusDirection.Up.takeIf { isByPad || lines == null || lines.selection == TextRange.Zero }
            Key.DirectionDown -> FocusDirection.Down.takeIf { isByPad || lines == null || lines.selection == TextRange(lines.text.length) }
            Key.DirectionLeft -> FocusDirection.Left.takeIf { isByPad }
            Key.DirectionRight -> FocusDirection.Right.takeIf { isByPad }
            Key.Tab -> if (it.isShiftPressed) FocusDirection.Previous else FocusDirection.Next
            Key.DirectionCenter -> {
                onAsk(true)
                keyboard?.show()
                return@onPreviewKeyEvent true
            }
            else -> null
        } ?: return@onPreviewKeyEvent false
        focus.moveFocus(direction)
        true
    }
}

@Composable
fun Modifier.hinted(source: MutableInteractionSource, shape: Shape): Modifier {
    val isHovered by source.collectIsHoveredAsState()
    val color = MaterialTheme.colorScheme.onSurface
    return drawWithContent {
        drawContent()
        if (isHovered) drawOutline(shape.createOutline(size, layoutDirection, this), color, HINT)
    }
}

internal const val HINT = 0.07f

class Margin(private val margin: Float) : BringIntoViewSpec {
    override fun calculateScrollDistance(offset: Float, size: Float, containerSize: Float): Float {
        val room = margin.coerceAtMost(((containerSize - size) / 2).coerceAtLeast(0f))
        val end = offset + size
        return when {
            offset <= 0 && end >= containerSize -> 0f
            offset < room -> offset - room
            end > containerSize - room -> (end - containerSize + room).coerceAtMost(offset)
            else -> 0f
        }
    }
}

fun isOfPad(event: KeyEvent) = event.isFromSource(InputDevice.SOURCE_GAMEPAD) || event.isFromSource(InputDevice.SOURCE_JOYSTICK)

class Steering(
    private val view: View,
    private val turnTab: (Int) -> Unit,
    private val callBigPicture: () -> Unit,
    private val back: () -> Unit,
) : Choreographer.FrameCallback {
    private var speed = 0f
    private var before = 0L

    fun press(event: KeyEvent): Boolean {
        val isFirst = event.repeatCount == 0
        when (event.keyCode) {
            KeyEvent.KEYCODE_BUTTON_L1 -> if (isFirst) turnTab(-1)
            KeyEvent.KEYCODE_BUTTON_R1 -> if (isFirst) turnTab(1)
            KeyEvent.KEYCODE_BUTTON_MODE -> if (isFirst) callBigPicture()
            KeyEvent.KEYCODE_ESCAPE -> if (isFirst) back()
            KeyEvent.KEYCODE_DPAD_UP -> scroll(-STEP)
            KeyEvent.KEYCODE_DPAD_DOWN -> scroll(STEP)
            else -> return false
        }
        return true
    }

    fun lean(event: MotionEvent) {
        if (!event.isFromSource(InputDevice.SOURCE_JOYSTICK) || event.action != MotionEvent.ACTION_MOVE) return
        val hasZ = event.device?.getMotionRange(MotionEvent.AXIS_RZ, InputDevice.SOURCE_JOYSTICK) != null
        lean(event.getAxisValue(if (hasZ) MotionEvent.AXIS_RZ else MotionEvent.AXIS_RY))
    }

    fun lean(lean: Float) {
        val wasStill = speed == 0f
        speed = if (abs(lean) < DEAD_ZONE) 0f else lean * SPEED
        if (wasStill && speed != 0f) {
            before = System.nanoTime()
            Choreographer.getInstance().removeFrameCallback(this)
            Choreographer.getInstance().postFrameCallback(this)
        }
    }

    fun stop() {
        speed = 0f
    }

    override fun doFrame(now: Long) {
        if (speed == 0f) return
        scroll(speed * ((now - before) / 1e9f).coerceIn(0f, LONGEST_FRAME))
        before = now
        Choreographer.getInstance().postFrameCallback(this)
    }

    private fun scroll(steps: Float) {
        val now = SystemClock.uptimeMillis()
        val pointer = MotionEvent.PointerProperties().apply { toolType = MotionEvent.TOOL_TYPE_UNKNOWN }
        val place = MotionEvent.PointerCoords().apply {
            x = view.width * 0.75f
            y = view.height / 2f
            setAxisValue(MotionEvent.AXIS_VSCROLL, -steps)
        }
        val event = MotionEvent.obtain(
            now, now, MotionEvent.ACTION_SCROLL, 1, arrayOf(pointer), arrayOf(place), 0, 0, 1f, 1f, 0, 0, InputDevice.SOURCE_MOUSE, 0,
        )
        view.dispatchGenericMotionEvent(event)
        event.recycle()
    }

    private companion object {
        const val STEP = 2.5f
        const val SPEED = 18f
        const val DEAD_ZONE = 0.2f
        const val LONGEST_FRAME = 0.05f
    }
}
