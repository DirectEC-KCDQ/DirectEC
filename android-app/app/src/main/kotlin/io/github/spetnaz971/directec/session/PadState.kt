// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.
package io.github.spetnaz971.directec.session

import android.view.KeyEvent
import android.view.MotionEvent
import io.github.spetnaz971.directec.core.tr
import kotlin.math.abs
import kotlin.math.hypot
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

    /** Triggers are axes: these bits only name them, and never reach the core. */
    const val LEFT_TRIGGER_BIT = 1 shl 16
    const val RIGHT_TRIGGER_BIT = 1 shl 17
    private const val TRIGGER_BITS = LEFT_TRIGGER_BIT or RIGHT_TRIGGER_BIT

    const val LEFT_X = 0
    const val LEFT_Y = 1
    const val RIGHT_X = 2
    const val RIGHT_Y = 3
    const val LEFT_TRIGGER = 4
    const val RIGHT_TRIGGER = 5
    const val AXES = 6

    /** Buttons the player can exchange, by the names written on an Xbox controller. */
    val names get() = listOf(
        A to "A", B to "B", X to "X", Y to "Y", LEFT_SHOULDER to "LB", RIGHT_SHOULDER to "RB",
        LEFT_TRIGGER_BIT to "LT", RIGHT_TRIGGER_BIT to "RT",
        LEFT_STICK to "L3", RIGHT_STICK to "R3", BACK to "Select", START to "Start",
        UP to tr("Haut"), DOWN to tr("Bas"), LEFT to tr("Gauche"), RIGHT to tr("Droite"),
    )

    /** For controllers whose letters are the other way round. */
    val lettersSwapped = mapOf(A to B, B to A, X to Y, Y to X)

    /** Gives the game [button] when the player presses [pressed]. The two are exchanged, so that none is lost. */
    fun exchange(buttons: Map<Int, Int>, button: Int, pressed: Int): Map<Int, Int> {
        val given = { bit: Int -> buttons[bit] ?: bit }
        val former = names.map { it.first }.firstOrNull { given(it) == button } ?: button
        val changed = buttons + (former to given(pressed)) + (pressed to button)
        return changed.filter { (from, to) -> from != to }
    }

    /** What the game receives for the buttons held. The triggers are changed in [axes]. */
    fun translate(held: Int, axes: ShortArray, buttons: Map<Int, Int>): Int {
        if (buttons.isEmpty()) return held
        val left = axes[LEFT_TRIGGER]
        val right = axes[RIGHT_TRIGGER]
        var pressed = held
        if (left > PRESSED) pressed = pressed or LEFT_TRIGGER_BIT
        if (right > PRESSED) pressed = pressed or RIGHT_TRIGGER_BIT
        val given = exchanged(pressed, buttons)
        // A trigger that remains one keeps its whole course.
        val course = { trigger: Int ->
            when {
                buttons[LEFT_TRIGGER_BIT] ?: LEFT_TRIGGER_BIT == trigger -> left
                buttons[RIGHT_TRIGGER_BIT] ?: RIGHT_TRIGGER_BIT == trigger -> right
                else -> 0
            }
        }
        axes[LEFT_TRIGGER] = maxOf(course(LEFT_TRIGGER_BIT), digital(given, LEFT_TRIGGER_BIT, buttons))
        axes[RIGHT_TRIGGER] = maxOf(course(RIGHT_TRIGGER_BIT), digital(given, RIGHT_TRIGGER_BIT, buttons))
        return given and TRIGGER_BITS.inv()
    }

    /** All the way when a button, not a trigger, does what [trigger] does. */
    private fun digital(given: Int, trigger: Int, buttons: Map<Int, Int>): Short {
        val isFromTrigger = listOf(LEFT_TRIGGER_BIT, RIGHT_TRIGGER_BIT).any { (buttons[it] ?: it) == trigger }
        return if (given and trigger != 0 && !isFromTrigger) Short.MAX_VALUE else 0
    }

    private fun exchanged(held: Int, buttons: Map<Int, Int>): Int {
        var given = 0
        var rest = held
        while (rest != 0) {
            val bit = rest and -rest
            given = given or (buttons[bit] ?: bit)
            rest = rest xor bit
        }
        return given
    }

    /** Half of the course of a trigger. */
    const val PRESSED = Short.MAX_VALUE / 2

    /** Applies the choices of the player to both sticks. [speed] and [deadZone] are in hundredths. */
    fun tune(axes: ShortArray, speed: Int, deadZone: Int): ShortArray {
        val tuned = axes.copyOf()
        if (speed == 100 && deadZone == 0) return tuned
        for (axis in listOf(LEFT_X, RIGHT_X)) {
            val x = axes[axis] / Short.MAX_VALUE.toFloat()
            val y = axes[axis + 1] / Short.MAX_VALUE.toFloat()
            val length = hypot(x, y)
            val dead = deadZone / 100f
            // Past the edge, the direction must not change.
            val factor = if (length <= dead) 0f else {
                minOf((length - dead) / (1 - dead) * speed / 100 / length, 1 / maxOf(abs(x), abs(y)))
            }
            tuned[axis] = PadState.toShort(x * factor)
            tuned[axis + 1] = PadState.toShort(y * factor)
        }
        return tuned
    }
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

    /** For a controller that knows its own state. */
    fun set(buttons: Int, values: ShortArray) {
        keys = buttons
        hat = 0
        values.copyInto(axes)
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

        /** The trigger pressed, as a bit of [Pad]. */
        fun triggerOf(axis: (Int) -> Float): Int? = when {
            maxOf(axis(MotionEvent.AXIS_LTRIGGER), axis(MotionEvent.AXIS_BRAKE)) > HALF -> Pad.LEFT_TRIGGER_BIT
            maxOf(axis(MotionEvent.AXIS_RTRIGGER), axis(MotionEvent.AXIS_GAS)) > HALF -> Pad.RIGHT_TRIGGER_BIT
            else -> null
        }

        fun bitOf(keyCode: Int): Int? = when (keyCode) {
            KeyEvent.KEYCODE_BUTTON_L2 -> Pad.LEFT_TRIGGER_BIT
            KeyEvent.KEYCODE_BUTTON_R2 -> Pad.RIGHT_TRIGGER_BIT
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
