// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.
package io.github.spetnaz971.directec.session

import kotlin.math.hypot

/** Codes of `linux/input-event-codes.h`. */
const val BUTTON_LEFT = 0x110
const val BUTTON_RIGHT = 0x111
const val BUTTON_MIDDLE = 0x112
const val BUTTON_SIDE = 0x113
const val BUTTON_EXTRA = 0x114

interface MouseSink {
    fun move(x: Float, y: Float, time: Long)

    /** Movement of a mouse held by the game. */
    fun look(dx: Float, dy: Float, time: Long)

    fun button(button: Int, isPressed: Boolean, time: Long)

    fun scroll(dx: Float, dy: Float, time: Long)
}

/**
 * Uses the screen as a mouse: a tap clicks, a drag drags, a long press or a tap
 * with two fingers clicks on the right, and two fingers scroll. While the game
 * holds the mouse, a drag looks around.
 */
class TouchMouse(private val sink: MouseSink, private val slop: Float) {
    private enum class Gesture { None, Pressing, Dragging, Looking, TwoFingers, Scrolling, Done }

    var isLocked = false

    /** How fast a drag looks around. Elsewhere, the pointer is under the finger. */
    var speed = 1f

    private var gesture = Gesture.None
    private var startX = 0f
    private var startY = 0f
    private var lastX = 0f
    private var lastY = 0f

    /** True while a long press is still possible. */
    val isPressing: Boolean get() = gesture == Gesture.Pressing

    fun down(x: Float, y: Float, time: Long) {
        gesture = Gesture.Pressing
        startX = x
        startY = y
        lastX = x
        lastY = y
        if (!isLocked) sink.move(x, y, time)
    }

    /** Positions are the middle of both fingers. */
    fun secondDown(x: Float, y: Float, time: Long) {
        if (gesture == Gesture.Dragging) sink.button(BUTTON_LEFT, false, time)
        gesture = if (gesture == Gesture.Pressing) Gesture.TwoFingers else Gesture.Done
        startX = x
        startY = y
        lastX = x
        lastY = y
    }

    fun move(x: Float, y: Float, time: Long) {
        val isFar = hypot(x - startX, y - startY) > slop
        when (gesture) {
            Gesture.Pressing -> if (isFar && isLocked) {
                gesture = Gesture.Looking
                look(x, y, time)
            } else if (isFar) {
                // The pointer is still where the finger landed: what is there is dragged.
                sink.button(BUTTON_LEFT, true, time)
                sink.move(x, y, time)
                gesture = Gesture.Dragging
            }
            Gesture.Dragging -> sink.move(x, y, time)
            Gesture.Looking -> look(x, y, time)
            Gesture.TwoFingers -> if (isFar) {
                gesture = Gesture.Scrolling
                scroll(x, y, time)
            }
            Gesture.Scrolling -> scroll(x, y, time)
            Gesture.None, Gesture.Done -> Unit
        }
    }

    fun longPress(time: Long) {
        if (gesture != Gesture.Pressing) return
        click(BUTTON_RIGHT, time)
        gesture = Gesture.Done
    }

    /** One of two fingers, or the last one, leaves the screen. */
    fun up(isLast: Boolean, time: Long) {
        when (gesture) {
            Gesture.Pressing -> click(BUTTON_LEFT, time)
            Gesture.Dragging -> sink.button(BUTTON_LEFT, false, time)
            Gesture.TwoFingers -> click(BUTTON_RIGHT, time)
            Gesture.None, Gesture.Looking, Gesture.Scrolling, Gesture.Done -> Unit
        }
        gesture = if (isLast) Gesture.None else Gesture.Done
    }

    /** Android took the gesture: nothing is clicked. */
    fun cancel(time: Long) {
        if (gesture == Gesture.Dragging) sink.button(BUTTON_LEFT, false, time)
        gesture = Gesture.None
    }

    private fun click(button: Int, time: Long) {
        sink.button(button, true, time)
        sink.button(button, false, time)
    }

    private fun look(x: Float, y: Float, time: Long) {
        sink.look((x - lastX) * speed, (y - lastY) * speed, time)
        lastX = x
        lastY = y
    }

    /** Contents follow the fingers. */
    private fun scroll(x: Float, y: Float, time: Long) {
        sink.scroll(lastX - x, lastY - y, time)
        lastX = x
        lastY = y
    }
}
