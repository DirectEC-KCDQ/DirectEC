// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.
package io.github.spetnaz971.directec.session

import android.annotation.SuppressLint
import android.content.Context
import android.os.SystemClock
import android.text.InputType
import android.view.InputDevice
import android.view.KeyEvent
import android.view.MotionEvent
import android.view.PointerIcon
import android.view.SurfaceView
import android.view.ViewConfiguration
import android.view.inputmethod.BaseInputConnection
import android.view.inputmethod.EditorInfo
import android.view.inputmethod.InputConnection
import io.github.spetnaz971.directec.core.NativeCore
import io.github.spetnaz971.directec.core.tr

/** Android scrolls by notches, Wayland by pixels. */
private const val NOTCH = 15f

/** Longer texts would take seconds to be typed. */
private const val LONGEST_TYPED = 1_000

/** Mouse buttons of Android and of Linux. */
private val MOUSE_BUTTONS = listOf(
    MotionEvent.BUTTON_PRIMARY to BUTTON_LEFT,
    MotionEvent.BUTTON_SECONDARY to BUTTON_RIGHT,
    MotionEvent.BUTTON_TERTIARY to BUTTON_MIDDLE,
    MotionEvent.BUTTON_BACK to BUTTON_SIDE,
    MotionEvent.BUTTON_FORWARD to BUTTON_EXTRA,
)

private object CoreMouse : MouseSink {
    override fun move(x: Float, y: Float, time: Long) = NativeCore.pointerMotion(x, y, time)

    override fun look(dx: Float, dy: Float, time: Long) = NativeCore.pointerDelta(dx, dy, time)

    override fun button(button: Int, isPressed: Boolean, time: Long) =
        NativeCore.pointerButton(button, isPressed, time)

    override fun scroll(dx: Float, dy: Float, time: Long) = NativeCore.pointerScroll(dx, dy, time)
}

/** Shows the game, and gives it the mouse, the keyboard and the fingers. */
class GameView(context: Context) : SurfaceView(context) {
    private val touchMouse = TouchMouse(CoreMouse, ViewConfiguration.get(context).scaledTouchSlop.toFloat())
    private val longPress = Runnable { touchMouse.longPress(SystemClock.uptimeMillis()) }
    private var mouseButtons = 0
    private var cursor = PointerIcon.getSystemIcon(context, PointerIcon.TYPE_ARROW)
    private var wantsCapture = false

    /** In hundredths. */
    fun setTouchSpeed(speed: Int) {
        touchMouse.speed = speed / 100f
    }

    init {
        isFocusable = true
        isFocusableInTouchMode = true
        // The game draws everything: no highlight around it.
        defaultFocusHighlightEnabled = false
        contentDescription = tr("Jeu")
    }

    /**
     * Whether the player plays. Otherwise the keys, the sticks and the mouse belong to what covers
     * the game: after a touch, Android leaves them to the view that had them.
     */
    var isPlayed = true
        set(value) {
            field = value
            isFocusable = value
            isFocusableInTouchMode = value
            if (value) requestFocus()
            updateCapture()
        }

    fun setPointer(pointer: Pointer) {
        cursor = PointerIcon.getSystemIcon(context, iconOf(pointer.cursor))
        wantsCapture = pointer.isLocked
        touchMouse.isLocked = pointer.isLocked
        updateCapture()
    }

    private fun updateCapture() {
        if (wantsCapture && isPlayed && hasWindowFocus() && isFocused) requestPointerCapture() else releasePointerCapture()
    }

    override fun onWindowFocusChanged(hasWindowFocus: Boolean) {
        super.onWindowFocusChanged(hasWindowFocus)
        updateCapture()
    }

    override fun onFocusChanged(gainFocus: Boolean, direction: Int, previous: android.graphics.Rect?) {
        super.onFocusChanged(gainFocus, direction, previous)
        updateCapture()
    }

    /** The game may hide its cursor, but not the one the player needs elsewhere. */
    override fun onResolvePointerIcon(event: MotionEvent, pointerIndex: Int): PointerIcon =
        if (isPlayed) cursor else PointerIcon.getSystemIcon(context, PointerIcon.TYPE_ARROW)

    // Taps belong to the game, not to accessibility actions of this view.
    @SuppressLint("ClickableViewAccessibility")
    override fun onTouchEvent(event: MotionEvent): Boolean {
        if (event.isFromSource(InputDevice.SOURCE_MOUSE)) {
            CoreMouse.move(event.x, event.y, event.eventTime)
            updateButtons(event)
            return true
        }
        val time = event.eventTime
        when (event.actionMasked) {
            MotionEvent.ACTION_DOWN -> {
                requestFocus()
                touchMouse.down(event.x, event.y, time)
                postDelayed(longPress, ViewConfiguration.getLongPressTimeout().toLong())
            }
            MotionEvent.ACTION_POINTER_DOWN -> if (event.pointerCount == 2) {
                touchMouse.secondDown(middle(event, MotionEvent.AXIS_X), middle(event, MotionEvent.AXIS_Y), time)
            }
            MotionEvent.ACTION_MOVE ->
                touchMouse.move(middle(event, MotionEvent.AXIS_X), middle(event, MotionEvent.AXIS_Y), time)
            MotionEvent.ACTION_POINTER_UP -> if (event.pointerCount == 2) touchMouse.up(isLast = false, time)
            MotionEvent.ACTION_UP -> touchMouse.up(isLast = true, time)
            MotionEvent.ACTION_CANCEL -> touchMouse.cancel(time)
        }
        if (!touchMouse.isPressing) removeCallbacks(longPress)
        return true
    }

    /** Of the two first fingers, or the only one. */
    private fun middle(event: MotionEvent, axis: Int): Float {
        val count = minOf(event.pointerCount, 2)
        return (0 until count).sumOf { event.getAxisValue(axis, it).toDouble() }.toFloat() / count
    }

    override fun onGenericMotionEvent(event: MotionEvent): Boolean {
        if (!event.isFromSource(InputDevice.SOURCE_MOUSE)) return super.onGenericMotionEvent(event)
        when (event.actionMasked) {
            MotionEvent.ACTION_HOVER_ENTER, MotionEvent.ACTION_HOVER_MOVE ->
                CoreMouse.move(event.x, event.y, event.eventTime)
            MotionEvent.ACTION_SCROLL -> scroll(event)
            else -> updateButtons(event)
        }
        return true
    }

    override fun onCapturedPointerEvent(event: MotionEvent): Boolean {
        if (event.actionMasked == MotionEvent.ACTION_SCROLL) {
            scroll(event)
            return true
        }
        // Movements since the previous event may have been grouped.
        for (i in 0 until event.historySize) {
            CoreMouse.look(event.getHistoricalX(i), event.getHistoricalY(i), event.getHistoricalEventTime(i))
        }
        if (event.x != 0f || event.y != 0f) CoreMouse.look(event.x, event.y, event.eventTime)
        updateButtons(event)
        return true
    }

    private fun scroll(event: MotionEvent) = CoreMouse.scroll(
        event.getAxisValue(MotionEvent.AXIS_HSCROLL) * NOTCH,
        -event.getAxisValue(MotionEvent.AXIS_VSCROLL) * NOTCH,
        event.eventTime,
    )

    private fun updateButtons(event: MotionEvent) {
        val changed = mouseButtons xor event.buttonState
        for ((android, linux) in MOUSE_BUTTONS) {
            if (changed and android != 0) {
                CoreMouse.button(linux, event.buttonState and android != 0, event.eventTime)
            }
        }
        mouseButtons = event.buttonState
    }

    /** Returns false for the keys Android keeps. */
    fun key(event: KeyEvent): Boolean {
        if (belongsToPhone(event.keyCode)) return false
        // The game repeats keys by itself.
        if (event.repeatCount > 0) return true
        val code = event.scanCode.takeIf { it > 0 } ?: codeOf(event.keyCode) ?: return false
        NativeCore.key(code, event.action == KeyEvent.ACTION_DOWN, event.eventTime)
        return true
    }

    /** Types a short text where the player writes. Any program may paste a longer one with Ctrl+V. */
    fun paste(text: String) {
        NativeCore.setClipboard(text)
        if (text.length <= LONGEST_TYPED) type(text)
    }

    private fun type(text: String) {
        // Windows expects the Enter key, not a character.
        text.lines().forEachIndexed { index, line ->
            if (index > 0) press(KeyEvent.KEYCODE_ENTER)
            if (line.isNotEmpty()) NativeCore.commitText(line)
        }
    }

    private fun erase(count: Int) = repeat(count) { press(KeyEvent.KEYCODE_DEL) }

    private fun press(keyCode: Int) {
        val code = codeOf(keyCode) ?: return
        val time = SystemClock.uptimeMillis()
        NativeCore.key(code, true, time)
        NativeCore.key(code, false, time)
    }

    override fun onCheckIsTextEditor(): Boolean = true

    override fun onCreateInputConnection(attributes: EditorInfo): InputConnection {
        // Games have no use for suggestions. Never a password, even a visible one, which would
        // also avoid them: some phones hide the game from an external screen for that.
        attributes.inputType = InputType.TYPE_CLASS_TEXT or InputType.TYPE_TEXT_FLAG_NO_SUGGESTIONS
        attributes.imeOptions = EditorInfo.IME_FLAG_NO_FULLSCREEN or EditorInfo.IME_FLAG_NO_EXTRACT_UI or
            EditorInfo.IME_ACTION_NONE
        return TextConnection()
    }

    private inner class TextConnection : BaseInputConnection(this@GameView, false) {
        private val composer = Composer(::erase, ::type)

        override fun setComposingText(text: CharSequence, newCursorPosition: Int): Boolean {
            composer.compose(text.toString())
            return true
        }

        override fun finishComposingText(): Boolean {
            composer.finish()
            return true
        }

        override fun commitText(text: CharSequence, newCursorPosition: Int): Boolean {
            composer.compose(text.toString())
            composer.finish()
            return true
        }

        override fun deleteSurroundingText(beforeLength: Int, afterLength: Int): Boolean {
            composer.shorten(beforeLength)
            repeat(afterLength) { press(KeyEvent.KEYCODE_FORWARD_DEL) }
            return true
        }

        override fun sendKeyEvent(event: KeyEvent): Boolean = key(event)
    }

    private companion object {
        /** From the names of CSS, used by Wayland. */
        fun iconOf(cursor: String): Int = when (cursor) {
            "none" -> PointerIcon.TYPE_NULL
            "pointer" -> PointerIcon.TYPE_HAND
            "text" -> PointerIcon.TYPE_TEXT
            "vertical-text" -> PointerIcon.TYPE_VERTICAL_TEXT
            "wait", "progress" -> PointerIcon.TYPE_WAIT
            "help" -> PointerIcon.TYPE_HELP
            "crosshair" -> PointerIcon.TYPE_CROSSHAIR
            "cell" -> PointerIcon.TYPE_CELL
            "context-menu" -> PointerIcon.TYPE_CONTEXT_MENU
            "move", "all-scroll" -> PointerIcon.TYPE_ALL_SCROLL
            "copy" -> PointerIcon.TYPE_COPY
            "alias" -> PointerIcon.TYPE_ALIAS
            "no-drop", "not-allowed" -> PointerIcon.TYPE_NO_DROP
            "grab" -> PointerIcon.TYPE_GRAB
            "grabbing" -> PointerIcon.TYPE_GRABBING
            "zoom-in" -> PointerIcon.TYPE_ZOOM_IN
            "zoom-out" -> PointerIcon.TYPE_ZOOM_OUT
            "e-resize", "w-resize", "ew-resize", "col-resize" -> PointerIcon.TYPE_HORIZONTAL_DOUBLE_ARROW
            "n-resize", "s-resize", "ns-resize", "row-resize" -> PointerIcon.TYPE_VERTICAL_DOUBLE_ARROW
            "ne-resize", "sw-resize", "nesw-resize" -> PointerIcon.TYPE_TOP_RIGHT_DIAGONAL_DOUBLE_ARROW
            "nw-resize", "se-resize", "nwse-resize" -> PointerIcon.TYPE_TOP_LEFT_DIAGONAL_DOUBLE_ARROW
            else -> PointerIcon.TYPE_ARROW
        }
    }
}
