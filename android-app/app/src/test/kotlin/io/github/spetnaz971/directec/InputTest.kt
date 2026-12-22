// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.
package io.github.spetnaz971.directec

import android.view.KeyEvent
import android.view.MotionEvent
import io.github.spetnaz971.directec.session.BUTTON_LEFT
import io.github.spetnaz971.directec.session.BUTTON_RIGHT
import io.github.spetnaz971.directec.session.MouseSink
import io.github.spetnaz971.directec.session.Pad
import io.github.spetnaz971.directec.session.PadState
import io.github.spetnaz971.directec.session.TouchMouse
import io.github.spetnaz971.directec.session.TouchPadState
import io.github.spetnaz971.directec.session.codeOf
import io.github.spetnaz971.directec.session.touchControls
import kotlin.math.hypot
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

class PadStateTest {
    @Test
    fun `buttons are held until released`() {
        val pad = PadState()
        assertTrue(pad.key(KeyEvent.KEYCODE_BUTTON_A, true))
        assertTrue(pad.key(KeyEvent.KEYCODE_BUTTON_R1, true))
        assertEquals(Pad.A or Pad.RIGHT_SHOULDER, pad.buttons)
        pad.key(KeyEvent.KEYCODE_BUTTON_A, false)
        assertEquals(Pad.RIGHT_SHOULDER, pad.buttons)
        assertFalse(pad.key(KeyEvent.KEYCODE_VOLUME_UP, true))
    }

    @Test
    fun `sticks and triggers use the whole range`() {
        val pad = PadState()
        pad.motion(axes(MotionEvent.AXIS_X to 1f, MotionEvent.AXIS_RZ to -1f, MotionEvent.AXIS_GAS to 1f))
        assertEquals(Short.MAX_VALUE, pad.axes[Pad.LEFT_X])
        assertEquals((-Short.MAX_VALUE).toShort(), pad.axes[Pad.RIGHT_Y])
        assertEquals(Short.MAX_VALUE, pad.axes[Pad.RIGHT_TRIGGER])
        assertEquals(0.toShort(), pad.axes[Pad.LEFT_TRIGGER])
    }

    @Test
    fun `a hat does not release the keys`() {
        val pad = PadState()
        pad.key(KeyEvent.KEYCODE_BUTTON_X, true)
        pad.motion(axes(MotionEvent.AXIS_HAT_X to -1f, MotionEvent.AXIS_HAT_Y to 1f))
        assertEquals(Pad.X or Pad.LEFT or Pad.DOWN, pad.buttons)
        pad.motion(axes())
        assertEquals(Pad.X, pad.buttons)
    }

    @Test
    fun `digital triggers go all the way`() {
        val pad = PadState(hasAnalogTriggers = false)
        assertTrue(pad.key(KeyEvent.KEYCODE_BUTTON_L2, true))
        assertEquals(Short.MAX_VALUE, pad.axes[Pad.LEFT_TRIGGER])
        // The key that comes with an analog trigger is redundant.
        val analog = PadState()
        assertTrue(analog.key(KeyEvent.KEYCODE_BUTTON_L2, true))
        assertEquals(0.toShort(), analog.axes[Pad.LEFT_TRIGGER])
    }

    @Test
    fun `back and start open the menu together only`() {
        val pad = PadState()
        pad.key(KeyEvent.KEYCODE_BUTTON_START, true)
        assertFalse(pad.asksForMenu)
        pad.key(KeyEvent.KEYCODE_BUTTON_SELECT, true)
        assertTrue(pad.asksForMenu)
        pad.release()
        assertEquals(0, pad.buttons)
    }

    private fun axes(vararg values: Pair<Int, Float>): (Int) -> Float = { axis -> values.toMap()[axis] ?: 0f }
}

class TouchMouseTest {
    private val events = mutableListOf<String>()
    private val mouse = TouchMouse(
        object : MouseSink {
            override fun move(x: Float, y: Float, time: Long) {
                events += "move ${x.toInt()},${y.toInt()}"
            }

            override fun look(dx: Float, dy: Float, time: Long) {
                events += "look ${dx.toInt()},${dy.toInt()}"
            }

            override fun button(button: Int, isPressed: Boolean, time: Long) {
                val name = when (button) {
                    BUTTON_LEFT -> "left"
                    BUTTON_RIGHT -> "right"
                    else -> "other"
                }
                events += "$name ${if (isPressed) "down" else "up"}"
            }

            override fun scroll(dx: Float, dy: Float, time: Long) {
                events += "scroll ${dx.toInt()},${dy.toInt()}"
            }
        },
        slop = 10f,
    )

    @Test
    fun `a tap clicks where it lands`() {
        mouse.down(50f, 60f, 0)
        mouse.move(53f, 60f, 5)
        mouse.up(isLast = true, 10)
        assertEquals(listOf("move 50,60", "left down", "left up"), events)
    }

    @Test
    fun `a drag holds the button from the start`() {
        mouse.down(0f, 0f, 0)
        mouse.move(30f, 0f, 5)
        mouse.move(40f, 0f, 6)
        mouse.up(isLast = true, 10)
        assertEquals(listOf("move 0,0", "left down", "move 30,0", "move 40,0", "left up"), events)
    }

    @Test
    fun `a drag looks around while the game holds the mouse`() {
        mouse.isLocked = true
        mouse.down(100f, 100f, 0)
        mouse.move(120f, 100f, 5)
        mouse.move(125f, 90f, 6)
        mouse.up(isLast = true, 10)
        // Landing elsewhere is not a movement.
        mouse.down(500f, 500f, 20)
        mouse.up(isLast = true, 25)
        assertEquals(listOf("look 20,0", "look 5,-10", "left down", "left up"), events)
    }

    @Test
    fun `a long press is a right click and nothing else`() {
        mouse.down(5f, 5f, 0)
        mouse.longPress(500)
        mouse.move(90f, 5f, 510)
        mouse.up(isLast = true, 520)
        assertEquals(listOf("move 5,5", "right down", "right up"), events)
    }

    @Test
    fun `two fingers scroll or click on the right`() {
        mouse.down(0f, 0f, 0)
        mouse.secondDown(100f, 100f, 5)
        mouse.move(100f, 80f, 10)
        mouse.up(isLast = false, 15)
        mouse.up(isLast = true, 20)
        assertEquals(listOf("move 0,0", "scroll 0,20"), events)
        events.clear()
        mouse.down(0f, 0f, 30)
        mouse.secondDown(100f, 100f, 35)
        mouse.up(isLast = false, 40)
        mouse.up(isLast = true, 45)
        assertEquals(listOf("move 0,0", "right down", "right up"), events)
    }

    @Test
    fun `a gesture taken by Android clicks nothing`() {
        mouse.down(0f, 0f, 0)
        mouse.cancel(5)
        assertFalse(mouse.isPressing)
        assertEquals(listOf("move 0,0"), events)
    }
}

class TouchPadTest {
    private val controls = touchControls(2688f, 1216f, 3f)
    private val pad = TouchPadState(controls)

    private fun control(label: String) = controls.first { it.label == label }

    @Test
    fun `controls neither overlap nor leave the screen`() {
        for ((width, height, density) in listOf(Triple(2688f, 1216f, 3f), Triple(1280f, 720f, 2f), Triple(2400f, 1080f, 2.6f))) {
            val all = touchControls(width, height, density)
            for ((i, a) in all.withIndex()) {
                assertTrue("$a", a.x - a.radius >= 0 && a.x + a.radius <= width)
                assertTrue("$a", a.y - a.radius >= 0 && a.y + a.radius <= height)
                for (b in all.drop(i + 1)) {
                    assertTrue("$a / $b on $width", hypot(a.x - b.x, a.y - b.y) >= (a.radius + b.radius) * 0.98f)
                }
            }
        }
    }

    @Test
    fun `several fingers play together`() {
        val a = control("A")
        val trigger = control("RT")
        assertTrue(pad.down(1, a.x, a.y, 0))
        assertTrue(pad.down(2, trigger.x, trigger.y, 0))
        assertEquals(Pad.A, pad.buttons)
        assertEquals(Short.MAX_VALUE, pad.axes[Pad.RIGHT_TRIGGER])
        pad.up(1, 50)
        pad.up(2, 50)
        assertEquals(0, pad.buttons)
        assertEquals(0.toShort(), pad.axes[Pad.RIGHT_TRIGGER])
    }

    @Test
    fun `a stick stops at its edge and comes back`() {
        val stick = controls.first { it.isStick && it.axis == Pad.LEFT_X }
        pad.down(1, stick.x, stick.y, 0)
        pad.move(1, stick.x + stick.radius * 5, stick.y)
        assertEquals(Short.MAX_VALUE, pad.axes[Pad.LEFT_X])
        assertEquals(0.toShort(), pad.axes[Pad.LEFT_Y])
        assertFalse(pad.up(1, 100))
        assertEquals(0.toShort(), pad.axes[Pad.LEFT_X])
        assertEquals(0, pad.buttons)
    }

    @Test
    fun `a short tap clicks the stick`() {
        val stick = controls.first { it.isStick && it.axis == Pad.RIGHT_X }
        pad.down(1, stick.x, stick.y, 0)
        assertEquals(0, pad.buttons)
        assertTrue(pad.up(1, 100))
        assertEquals(Pad.RIGHT_STICK, pad.buttons)
        pad.endClick()
        assertEquals(0, pad.buttons)
    }

    @Test
    fun `the middle of the screen belongs to the game`() {
        assertFalse(pad.down(1, 1344f, 500f, 0))
    }
}

class KeysTest {
    @Test
    fun `letters have the position of an American keyboard`() {
        assertEquals(16, codeOf(KeyEvent.KEYCODE_Q))
        assertEquals(30, codeOf(KeyEvent.KEYCODE_A))
        assertEquals(44, codeOf(KeyEvent.KEYCODE_Z))
        assertEquals(11, codeOf(KeyEvent.KEYCODE_0))
        assertEquals(10, codeOf(KeyEvent.KEYCODE_9))
        assertNull(codeOf(KeyEvent.KEYCODE_BUTTON_A))
    }
}
