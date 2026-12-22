// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.
package io.github.spetnaz971.directec.session

import android.view.KeyEvent
import android.view.MotionEvent
import kotlin.math.roundToInt

/** Bits and axes of a controller, as expected by the core. */
object Pad {
    const val A = 1 shl 0
    const val B = 1 shl 1
    const val X = 1 shl 2
    const val Y = 1 shl 3
    const val BACK = 1 shl 4
    const val GUIDE = 1 shl 5
    const val START = 1 shl 6
    const val LEFT_STICK = 1 shl 7
    const val RIGHT_STICK = 1 shl 8
    const val LEFT_SHOULDER = 1 shl 9
    const val RIGHT_SHOULDER = 1 shl 10
    const val UP = 1 shl 11
    const val DOWN = 1 shl 12
    const val LEFT = 1 shl 13
    const val RIGHT = 1 shl 14

    const val LEFT_X = 0
    const val LEFT_Y = 1
    const val RIGHT_X = 2
    const val RIGHT_Y = 3
    const val LEFT_TRIGGER = 4
    const val RIGHT_TRIGGER = 5
    const val AXES = 6
}

/** Turns the events of a controller into its state. */
class PadState(
    /** Without them, triggers are ordinary buttons. */
    private val hasAnalogTriggers: Boolean = true,
    private val rightX: Int = MotionEvent.AXIS_Z,
    private val rightY: Int = MotionEvent.AXIS_RZ,
) {
    private var keys = 0
    private var hat = 0
    val axes = ShortArray(Pad.AXES)

    /** A directional pad is made of keys or of axes, depending on the controller. */
    val buttons: Int get() = keys or hat

    /** Back and Start together open the menu of DirectEC. */
    val asksForMenu: Boolean get() = buttons and MENU == MENU

    /** Returns false if the key does not belong to a controller. */
    fun key(keyCode: Int, isPressed: Boolean): Boolean {
        val trigger = when (keyCode) {
            KeyEvent.KEYCODE_BUTTON_L2 -> Pad.LEFT_TRIGGER
            KeyEvent.KEYCODE_BUTTON_R2 -> Pad.RIGHT_TRIGGER
            else -> null
        }
        if (trigger != null) {
            if (!hasAnalogTriggers) axes[trigger] = if (isPressed) Short.MAX_VALUE else 0
            return true
        }
        val bit = bitOf(keyCode) ?: return false
        keys = if (isPressed) keys or bit else keys and bit.inv()
        return true
    }

    fun motion(axis: (Int) -> Float) {
        axes[Pad.LEFT_X] = toShort(axis(MotionEvent.AXIS_X))
        axes[Pad.LEFT_Y] = toShort(axis(MotionEvent.AXIS_Y))
        axes[Pad.RIGHT_X] = toShort(axis(rightX))
        axes[Pad.RIGHT_Y] = toShort(axis(rightY))
        if (hasAnalogTriggers) {
            // The same trigger has one name or the other, depending on the controller.
            val left = maxOf(axis(MotionEvent.AXIS_LTRIGGER), axis(MotionEvent.AXIS_BRAKE))
            val right = maxOf(axis(MotionEvent.AXIS_RTRIGGER), axis(MotionEvent.AXIS_GAS))
            axes[Pad.LEFT_TRIGGER] = toShort(left.coerceAtLeast(0f))
            axes[Pad.RIGHT_TRIGGER] = toShort(right.coerceAtLeast(0f))
        }
        val x = axis(MotionEvent.AXIS_HAT_X)
        val y = axis(MotionEvent.AXIS_HAT_Y)
        hat = 0
        if (x < -HALF) hat = hat or Pad.LEFT
        if (x > HALF) hat = hat or Pad.RIGHT
        if (y < -HALF) hat = hat or Pad.UP
        if (y > HALF) hat = hat or Pad.DOWN
    }

    /** Nothing pressed any more. */
    fun release() {
        keys = 0
        hat = 0
        axes.fill(0)
    }

    companion object {
        private const val HALF = 0.5f
        private const val MENU = Pad.BACK or Pad.START

        fun toShort(value: Float): Short = (value.coerceIn(-1f, 1f) * Short.MAX_VALUE).roundToInt().toShort()

        private fun bitOf(keyCode: Int): Int? = when (keyCode) {
            KeyEvent.KEYCODE_BUTTON_A -> Pad.A
            KeyEvent.KEYCODE_BUTTON_B -> Pad.B
            KeyEvent.KEYCODE_BUTTON_X -> Pad.X
            KeyEvent.KEYCODE_BUTTON_Y -> Pad.Y
            KeyEvent.KEYCODE_BUTTON_SELECT -> Pad.BACK
            KeyEvent.KEYCODE_BUTTON_MODE -> Pad.GUIDE
            KeyEvent.KEYCODE_BUTTON_START -> Pad.START
            KeyEvent.KEYCODE_BUTTON_THUMBL -> Pad.LEFT_STICK
            KeyEvent.KEYCODE_BUTTON_THUMBR -> Pad.RIGHT_STICK
            KeyEvent.KEYCODE_BUTTON_L1 -> Pad.LEFT_SHOULDER
            KeyEvent.KEYCODE_BUTTON_R1 -> Pad.RIGHT_SHOULDER
            KeyEvent.KEYCODE_DPAD_UP -> Pad.UP
            KeyEvent.KEYCODE_DPAD_DOWN -> Pad.DOWN
            KeyEvent.KEYCODE_DPAD_LEFT -> Pad.LEFT
            KeyEvent.KEYCODE_DPAD_RIGHT -> Pad.RIGHT
            else -> null
        }
    }
}
