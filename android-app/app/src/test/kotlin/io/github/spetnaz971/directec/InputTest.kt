// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.
package io.github.spetnaz971.directec

import android.app.Activity
import android.content.Context
import android.hardware.input.InputManager
import android.os.Handler
import android.os.Looper
import android.text.InputType
import android.view.InputDevice
import android.view.KeyEvent
import android.view.MotionEvent
import android.view.PointerIcon
import android.view.Surface
import android.view.View
import android.view.inputmethod.EditorInfo
import android.widget.FrameLayout
import androidx.core.graphics.Insets
import androidx.core.view.WindowInsetsCompat
import androidx.test.core.app.ApplicationProvider
import io.github.spetnaz971.directec.data.Command
import io.github.spetnaz971.directec.data.Controls
import io.github.spetnaz971.directec.data.ControlsStore
import io.github.spetnaz971.directec.data.KeyboardLayout
import io.github.spetnaz971.directec.data.Place
import io.github.spetnaz971.directec.data.RumbleTarget
import io.github.spetnaz971.directec.data.StickUse
import io.github.spetnaz971.directec.session.BUTTON_LEFT
import io.github.spetnaz971.directec.session.BUTTON_RIGHT
import io.github.spetnaz971.directec.session.Composer
import io.github.spetnaz971.directec.session.Control
import io.github.spetnaz971.directec.session.Controllers
import io.github.spetnaz971.directec.session.GameView
import io.github.spetnaz971.directec.session.LETTER_KEYS
import io.github.spetnaz971.directec.session.Motor
import io.github.spetnaz971.directec.session.MouseSink
import io.github.spetnaz971.directec.session.PATIENCE_FOR_POINTER_MS
import io.github.spetnaz971.directec.session.Pad
import io.github.spetnaz971.directec.session.PadArrangement
import io.github.spetnaz971.directec.session.PadKeys
import io.github.spetnaz971.directec.session.PadListener
import io.github.spetnaz971.directec.session.PadReport
import io.github.spetnaz971.directec.session.PadSink
import io.github.spetnaz971.directec.session.PadState
import io.github.spetnaz971.directec.session.Pointer
import io.github.spetnaz971.directec.session.Reports
import io.github.spetnaz971.directec.session.Rumble
import io.github.spetnaz971.directec.session.SETTLE_MS
import io.github.spetnaz971.directec.session.Seat
import io.github.spetnaz971.directec.session.TouchMouse
import io.github.spetnaz971.directec.session.TouchPadState
import io.github.spetnaz971.directec.session.Turn
import io.github.spetnaz971.directec.session.Vibrations
import io.github.spetnaz971.directec.session.WritingKeyboard
import io.github.spetnaz971.directec.session.XboxMotor
import io.github.spetnaz971.directec.session.XboxPad
import io.github.spetnaz971.directec.session.arrange
import io.github.spetnaz971.directec.session.codeOf
import io.github.spetnaz971.directec.session.followKeyboard
import io.github.spetnaz971.directec.session.keyNames
import io.github.spetnaz971.directec.session.nameOf
import io.github.spetnaz971.directec.session.touchButtons
import io.github.spetnaz971.directec.session.touchControls
import io.github.spetnaz971.directec.session.turnOf
import java.time.Duration
import java.util.concurrent.LinkedBlockingQueue
import java.util.concurrent.TimeUnit
import kotlin.math.hypot
import kotlin.math.roundToInt
import org.junit.Assert.assertArrayEquals
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.Robolectric
import org.robolectric.RobolectricTestRunner
import org.robolectric.Shadows.shadowOf
import org.robolectric.annotation.Config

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
        val analog = PadState()
        assertTrue(analog.key(KeyEvent.KEYCODE_BUTTON_L2, true))
        assertEquals(0.toShort(), analog.axes[Pad.LEFT_TRIGGER])
    }

    @Test
    fun `only the Xbox button opens the side bar`() {
        val pad = PadState()
        pad.key(KeyEvent.KEYCODE_BUTTON_START, true)
        pad.key(KeyEvent.KEYCODE_BUTTON_SELECT, true)
        assertFalse(pad.asksForMenu)
        pad.key(KeyEvent.KEYCODE_BUTTON_MODE, true)
        assertTrue(pad.asksForMenu)
        pad.release()
        assertEquals(0, pad.buttons)
    }

    private fun axes(vararg values: Pair<Int, Float>): (Int) -> Float = { axis -> values.toMap()[axis] ?: 0f }
}

class PadChoicesTest {
    @Test
    fun `an exchange loses no button`() {
        var buttons = Pad.exchange(emptyMap(), Pad.A, Pad.B)
        assertEquals(mapOf(Pad.A to Pad.B, Pad.B to Pad.A), buttons)
        buttons = Pad.exchange(buttons, Pad.X, Pad.B)
        assertEquals(Pad.names.map { it.first }.toSet(), Pad.names.map { buttons[it.first] ?: it.first }.toSet())
        assertEquals(Pad.X, buttons[Pad.B])
        assertEquals(emptyMap<Int, Int>(), Pad.exchange(Pad.exchange(emptyMap(), Pad.A, Pad.B), Pad.A, Pad.A))
    }

    @Test
    fun `the game receives the buttons chosen`() {
        assertEquals(Pad.B or Pad.UP or Pad.GUIDE, Pad.translate(Pad.A or Pad.UP or Pad.GUIDE, ShortArray(Pad.AXES), Pad.lettersSwapped))
        assertEquals(Pad.A or Pad.B, Pad.translate(Pad.A or Pad.B, ShortArray(Pad.AXES), Pad.lettersSwapped))
    }

    @Test
    fun `triggers are exchanged too`() {
        val swapped = Pad.exchange(emptyMap(), Pad.LEFT_TRIGGER_BIT, Pad.RIGHT_TRIGGER_BIT)
        val axes = shortArrayOf(0, 0, 0, 0, 9000, 0)
        assertEquals(Pad.A, Pad.translate(Pad.A, axes, swapped))
        assertArrayEquals(shortArrayOf(0, 0, 0, 0, 0, 9000), axes)
        val onShoulder = Pad.exchange(emptyMap(), Pad.LEFT_TRIGGER_BIT, Pad.LEFT_SHOULDER)
        val pressed = shortArrayOf(0, 0, 0, 0, 30000, 0)
        assertEquals(Pad.LEFT_SHOULDER, Pad.translate(0, pressed, onShoulder))
        assertEquals(0.toShort(), pressed[Pad.LEFT_TRIGGER])
        val idle = ShortArray(Pad.AXES)
        assertEquals(0, Pad.translate(Pad.LEFT_SHOULDER, idle, onShoulder))
        assertEquals(Short.MAX_VALUE, idle[Pad.LEFT_TRIGGER])
    }

    @Test
    fun `sticks follow the speed and the dead zone`() {
        val axes = shortArrayOf(3276, 0, 16384, -16384, 9000, 0)
        assertArrayEquals(axes, Pad.tune(axes, 100, 0))
        val still = Pad.tune(axes, 100, 20)
        assertEquals(0.toShort(), still[Pad.LEFT_X])
        assertEquals(9000.toShort(), still[Pad.LEFT_TRIGGER])
        val fast = Pad.tune(axes, 300, 0)
        assertEquals(Short.MAX_VALUE, fast[Pad.RIGHT_X])
        assertEquals((-Short.MAX_VALUE).toShort(), fast[Pad.RIGHT_Y])
        assertEquals(Short.MAX_VALUE, Pad.tune(shortArrayOf(Short.MAX_VALUE, 0, 0, 0, 0, 0), 100, 30)[Pad.LEFT_X])
    }
}

class PadArrangementTest {
    private val usual = touchControls(2688f, 1216f, 3f)
    private val arrangement = PadArrangement(usual, 2688f, 1216f, emptyMap())

    private fun of(id: String) = arrangement.controls.filter { it.id == id }

    @Test
    fun `the arrows move together and nothing else does`() {
        val before = of("arrows")
        arrangement.grab(before[0].x, before[0].y)
        arrangement.drag(100f, -50f)
        arrangement.drop()
        assertEquals("arrows", arrangement.chosen)
        for ((old, new) in before.zip(of("arrows"))) {
            assertEquals(old.x + 100, new.x, 0.5f)
            assertEquals(old.y - 50, new.y, 0.5f)
        }
        assertEquals(usual.filter { it.id != "arrows" }, arrangement.controls.filter { it.id != "arrows" })
        assertEquals(arrangement.controls, arrange(usual, arrangement.places, 2688f, 1216f))
    }

    @Test
    fun `the arrows can be placed one by one`() {
        val before = of("arrows")
        fun move(control: Control, dx: Float) {
            arrangement.grab(control.x, control.y)
            arrangement.drag(dx, 0f)
            arrangement.drop()
        }
        move(before[0], 100f)
        assertTrue(arrangement.hasParts)
        arrangement.split()
        val up = of("arrows")[0]
        move(up, 200f)
        assertEquals("up", arrangement.chosen)
        assertEquals(listOf(300f, 100f, 100f, 100f), of("arrows").zip(before).map { (new, old) -> (new.x - old.x).roundToInt() + 0f })
        val again = PadArrangement(usual, 2688f, 1216f, arrangement.places)
        assertTrue(again.isSplit)
        assertEquals(arrangement.controls, again.controls)
        arrangement.split()
        assertEquals(listOf(100f, 100f, 100f, 100f), of("arrows").zip(before).map { (new, old) -> (new.x - old.x).roundToInt() + 0f })
        assertFalse(PadArrangement(usual, 2688f, 1216f, arrangement.places).isSplit)
        arrangement.grab(of("A")[0].x, of("A")[0].y)
        assertFalse(arrangement.hasParts)
    }

    @Test
    fun `what the player wants to place is chosen first`() {
        val left = PadArrangement(usual, 2688f, 1216f, emptyMap(), "left")
        assertTrue(left.isSplit)
        assertEquals(listOf("left"), left.controls.filter(left::isChosen).map { it.name })
        assertFalse(PadArrangement(usual, 2688f, 1216f, emptyMap(), "A").isSplit)
    }

    @Test
    fun `a control stays on the screen and comes back at once`() {
        val a = of("A").single()
        arrangement.grab(a.x, a.y)
        arrangement.drag(9000f, 9000f)
        arrangement.drop()
        val edge = of("A").single()
        assertEquals(2688f, edge.x + edge.radius, 0.5f)
        arrangement.grab(edge.x, edge.y)
        arrangement.drag(-100f, 0f)
        assertEquals(edge.x - 100, of("A").single().x, 0.5f)
        repeat(30) { arrangement.resize(1.1f) }
        val big = of("A").single()
        assertEquals(a.radius * 1.8f, big.radius, 0.5f)
        assertTrue(big.x + big.radius <= 2688.5f)
        arrangement.reset()
        assertEquals(usual, arrangement.controls)
    }

    @Test
    fun `a finger far from everything moves nothing`() {
        arrangement.grab(1344f, 500f)
        arrangement.drag(100f, 100f)
        assertNull(arrangement.chosen)
        assertEquals(usual, arrangement.controls)
    }
}

class GyroscopeTest {
    private val still = Turn(0f, 0f)

    @Test
    fun `turning the phone looks the same way in both landscapes`() {
        val left = turnOf(floatArrayOf(-1f, 0f, 0f), floatArrayOf(9.8f, 0f, 0f), Surface.ROTATION_90)
        val right = turnOf(floatArrayOf(1f, 0f, 0f), floatArrayOf(-9.8f, 0f, 0f), Surface.ROTATION_270)
        assertEquals(Turn(1f, 0f), left.rounded())
        assertEquals(left.rounded(), right.rounded())
        assertEquals(Turn(0f, 1f), turnOf(floatArrayOf(0f, 1f, 0f), null, Surface.ROTATION_90).rounded())
        assertEquals(Turn(0f, 1f), turnOf(floatArrayOf(0f, -1f, 0f), null, Surface.ROTATION_270).rounded())
    }

    @Test
    fun `a phone laid flat still looks aside`() {
        val flat = turnOf(floatArrayOf(0f, 0f, -1f), floatArrayOf(0f, 0f, 9.8f), Surface.ROTATION_90)
        assertEquals(Turn(1f, 0f), flat.rounded())
    }

    @Test
    fun `a hand that holds still does not aim`() {
        assertEquals(still, turnOf(floatArrayOf(0.008f, -0.006f, 0.002f), null, Surface.ROTATION_90))
    }

    private fun Turn.rounded() = Turn(yaw.roundToInt() + 0f, pitch.roundToInt() + 0f)
}

@RunWith(RobolectricTestRunner::class)
@Config(sdk = [36])
class ControllersTest {
    private val log = mutableListOf<String>()
    private var last = ShortArray(Pad.AXES)
    private val motor = object : Motor {
        override fun vibrate(rumble: Rumble, milliseconds: Long) = Unit

        override fun stop() = Unit
    }

    private fun controllers(actsAsXbox: Boolean = true, onMenu: () -> Unit = {}) = Controllers(
        ApplicationProvider.getApplicationContext<Context>().getSystemService(InputManager::class.java),
        actsAsXbox, {}, onMenu, { log += "leaves $it" },
        object : PadSink {
            override fun send(slot: Int, vendor: Int, product: Int, version: Int, buttons: Int, axes: ShortArray, name: String) {
                log += "$slot $name $buttons"
                last = axes
            }

            override fun gone(slot: Int) {
                log += "gone $slot"
            }
        },
    )

    @Test
    fun `a controller takes the place of the buttons of the screen`() {
        val all = controllers()
        all.touch(Pad.A, ShortArray(Pad.AXES))
        assertNull(all.seatOf(0)?.motor)
        all.plug(7, 1, 2, "Pad", PadState(), motor)
        assertEquals(motor, all.seatOf(0)?.motor)
        assertNull(all.seatOf(1))
        assertFalse(log.any { it.startsWith("gone") })
        all.onInputDeviceRemoved(7)
        assertEquals(listOf("gone 0", "leaves 0"), log.takeLast(2))
        assertFalse(all.isUsed)
    }

    @Test
    fun `the game does not notice that DirectEC takes a controller over`() {
        val all = controllers()
        all.plug(7, 1, 2, "Pad", PadState(), null)
        all.plug(8, 1, 2, "Pad", PadState(), null)
        assertFalse(all.vibrates(1, 2))
        log.clear()
        all.replace(-1002, 1, 2, "Mine", motor)
        all.report(-1002, Pad.A, ShortArray(Pad.AXES))
        assertEquals(emptyList<String>(), log)
        all.onInputDeviceRemoved(8)
        assertEquals(motor, all.seatOf(1)?.motor)
        assertNull(all.seatOf(0)?.motor)
        all.report(-1002, Pad.A, ShortArray(Pad.AXES))
        assertTrue(log.last().startsWith("1 ") && log.last().endsWith(" ${Pad.A}"))
        assertFalse(log.any { it.startsWith("gone") || it.startsWith("leaves") })
        assertEquals(listOf("Mine"), all.peripherals().map { it.name })
        assertFalse(all.vibrates(1, 2))
        all.leave(-1002)
        assertEquals(listOf("gone 1", "leaves 1"), log.takeLast(2))
        all.replace(-1003, 3, 4, "Mine", motor)
        assertEquals(motor, all.seatOf(1)?.motor)
    }

    @Test
    fun `a controller with its own name replaces the one of the screen`() {
        val all = controllers(actsAsXbox = false)
        all.touch(Pad.A, ShortArray(Pad.AXES))
        all.plug(7, 1, 2, "Pad", PadState(), null)
        assertTrue("gone 0" in log)
        assertEquals("0 Pad 0", log.last())
    }

    @Test
    fun `the button that opens the side bar does not reach the game`() {
        var opened = 0
        val all = controllers(onMenu = { opened++ })
        all.plug(7, 1, 2, "Pad", PadState(), null)
        log.clear()
        all.report(7, Pad.GUIDE or Pad.A, ShortArray(Pad.AXES))
        assertEquals(1, opened)
        assertTrue(log.isNotEmpty() && log.all { it.endsWith(" 0") })
        all.report(7, Pad.BACK or Pad.START, ShortArray(Pad.AXES))
        assertEquals(1, opened)
        assertTrue(log.last().endsWith(" ${Pad.BACK or Pad.START}"))
    }

    @Test
    fun `the button that closed the side bar does not open it again while it is held`() {
        var opened = 0
        val all = controllers(onMenu = { opened++ })
        all.plug(7, 1, 2, "Pad", PadState(), null)
        fun hold(repeat: Int) = all.key(
            KeyEvent(0, 0, KeyEvent.ACTION_DOWN, KeyEvent.KEYCODE_BUTTON_MODE, repeat, 0, 7, 0, 0, InputDevice.SOURCE_GAMEPAD),
        )
        assertTrue(hold(repeat = 0))
        assertEquals(1, opened)
        assertTrue(hold(repeat = 1))
        all.aim(0.5f, 0f)
        assertEquals(1, opened)
    }

    @Test
    fun `the gyroscope moves the right stick on top of the thumb`() {
        val all = controllers()
        all.aim(1f, 0f)
        assertEquals(emptyList<String>(), log)
        val state = PadState()
        all.plug(7, 1, 2, "Pad", state, null)
        assertEquals(Short.MAX_VALUE, last[Pad.RIGHT_X])
        all.aim(0f, 0.01f)
        assertTrue(last[Pad.RIGHT_Y] > Short.MAX_VALUE / 10)
        all.aim(0f, 0f)
        assertEquals(0.toShort(), last[Pad.RIGHT_Y])
        assertEquals(0.toShort(), state.axes[Pad.RIGHT_X])
    }

    @Test
    fun `buttons exchanged on a controller do not change those of the screen`() {
        val all = controllers()
        all.settings = Controls(buttons = Pad.lettersSwapped)
        all.touch(Pad.A, ShortArray(Pad.AXES))
        assertTrue(log.last().endsWith(" ${Pad.A}"))
        val state = PadState().apply { key(KeyEvent.KEYCODE_BUTTON_A, true) }
        all.plug(7, 1, 2, "Pad", state, null)
        assertTrue(log.last().endsWith(" ${Pad.B}"))
    }
}

class XboxPadTest {
    private fun report(vararg bytes: Int) = ByteArray(20) { (bytes.getOrNull(it) ?: 0).toByte() }

    @Test
    fun `a report tells buttons, triggers and sticks`() {
        val held = XboxPad.read(report(0, 20, 0x11, 0x14, 0, 255, 0x00, 0x80, 0xFF, 0x7F), 20)!!
        assertEquals(Pad.A or Pad.GUIDE or Pad.UP or Pad.START, held.buttons)
        assertEquals(listOf<Short>(-32768, -32768, 0, -1, 0, 32767), held.axes.toList())
        val all = XboxPad.read(report(0, 20, 0xFF, 0xFF), 20)!!.buttons
        assertEquals((1 shl 15) - 1, all)
    }

    @Test
    fun `other messages are not reports`() {
        assertNull(XboxPad.read(byteArrayOf(1, 3, 14), 3))
        assertNull(XboxPad.read(report(8, 128), 20))
        assertNull(XboxPad.read(ByteArray(32), 0))
    }

    @Test
    fun `the motors get their strengths`() {
        assertEquals(listOf<Byte>(0, 8, 0, -1, 128.toByte(), 0, 0, 0), XboxPad.rumble(Rumble(255, 128)).toList())
    }

    @Test
    fun `a short press is never lost`() {
        val reports = Reports()
        val still = ShortArray(Pad.AXES)
        assertTrue(reports.add(PadReport(0, still)))
        assertFalse(reports.add(PadReport(0, ShortArray(Pad.AXES) { 5 })))
        reports.add(PadReport(Pad.A, still))
        reports.add(PadReport(0, still))
        assertEquals(listOf(0 to 5, Pad.A to 0, 0 to 0), reports.take().map { it.buttons to it.axes[0].toInt() })
        assertTrue(reports.add(PadReport(0, still)))
    }

    @Test
    fun `motors stop by themselves`() {
        val sent = LinkedBlockingQueue<List<Byte>>()
        val motor = XboxMotor { sent += it.toList() }
        val next = { sent.poll(5, TimeUnit.SECONDS)?.subList(3, 5) }
        motor.vibrate(Rumble(10, 20), 60_000)
        motor.vibrate(Rumble(30, 40), 20)
        assertEquals(listOf<Byte>(10, 20), next())
        assertEquals(listOf<Byte>(30, 40), next())
        assertEquals(listOf<Byte>(0, 0), next())
        motor.vibrate(Rumble(50, 60), 60_000)
        motor.close()
        assertEquals(listOf(listOf<Byte>(50, 60), listOf<Byte>(0, 0)), listOf(next(), next()))
        assertTrue(sent.isEmpty())
    }
}

@RunWith(RobolectricTestRunner::class)
@Config(sdk = [36])
class PadKeysTest {
    private val log = mutableListOf<String>()

    private val names = mapOf(KeyEvent.KEYCODE_DPAD_CENTER to "DPAD_CENTER", KeyEvent.KEYCODE_DPAD_DOWN to "DPAD_DOWN", KeyEvent.KEYCODE_BACK to "BACK")
    private var use: PadListener.Use? = PadListener.Use.Game
    private val listener = object : PadListener {
        override val use get() = this@PadKeysTest.use

        override fun answer(button: Int) {
            log += "answer $button"
        }

        override fun key(keyCode: Int, isDown: Boolean, repeat: Int) {
            log += "${names.getValue(keyCode)} ${if (isDown) "down" else "up"}${if (repeat > 0) " again" else ""}"
        }
    }
    private val keys = PadKeys(listener, Handler(Looper.getMainLooper())) { buttons, _ -> log += "game $buttons" }

    private fun after(buttons: Int = 0, vararg axes: Pair<Int, Int>): List<String> {
        log.clear()
        keys.follow(PadReport(buttons, ShortArray(Pad.AXES).also { for ((axis, value) in axes) it[axis] = value.toShort() }))
        return log.toList()
    }

    @Test
    fun `the game gets everything while it is played`() {
        assertEquals(listOf("game ${Pad.A or Pad.GUIDE}"), after(Pad.A or Pad.GUIDE))
        use = null
        assertEquals(emptyList<String>(), after(Pad.B))
    }

    @Test
    fun `the menus get arrows and the two main keys`() {
        use = PadListener.Use.Menu
        assertEquals(listOf("DPAD_CENTER down"), after(Pad.A))
        assertEquals(listOf("DPAD_CENTER up", "BACK down"), after(Pad.B))
        assertEquals(listOf("BACK up", "DPAD_DOWN down"), after(0, Pad.LEFT_Y to 30_000, Pad.LEFT_X to 9_000))
        assertEquals(emptyList<String>(), after(Pad.DOWN, Pad.LEFT_Y to 32_000))
        assertEquals(listOf("DPAD_DOWN up"), after(0, Pad.LEFT_Y to 5_000))
    }

    @Test
    fun `an arrow held goes on`() {
        use = PadListener.Use.Menu
        after(Pad.DOWN)
        log.clear()
        shadowOf(Looper.getMainLooper()).idleFor(Duration.ofMillis(480))
        assertEquals(setOf("DPAD_DOWN down again"), log.toSet())
        after()
        log.clear()
        shadowOf(Looper.getMainLooper()).idleFor(Duration.ofSeconds(1))
        assertEquals(emptyList<String>(), log)
    }

    @Test
    fun `what opened a menu does nothing in it, nor what closed it in the game`() {
        after(Pad.BACK or Pad.A)
        use = PadListener.Use.Menu
        assertEquals(emptyList<String>(), after(Pad.BACK or Pad.A))
        assertEquals(emptyList<String>(), after())
        assertEquals(listOf("DPAD_CENTER down"), after(Pad.A))
        use = PadListener.Use.Game
        assertEquals(listOf("game 0"), after(Pad.A))
        assertEquals(listOf("game 0"), after())
        assertEquals(listOf("game ${Pad.A}"), after(Pad.A))
    }

    @Test
    fun `a trigger can be the answer`() {
        use = PadListener.Use.Question
        assertEquals(listOf("answer ${Pad.LEFT_TRIGGER_BIT}"), after(0, Pad.LEFT_TRIGGER to 32_000))
        assertEquals(emptyList<String>(), after(0, Pad.LEFT_TRIGGER to 32_100))
    }
}

@RunWith(RobolectricTestRunner::class)
@Config(sdk = [36])
class ControlsStoreTest {
    private val context = ApplicationProvider.getApplicationContext<Context>()

    @Test
    fun `each game keeps its controls and a new one starts with the last`() {
        assertEquals(Controls(), ControlsStore(context, "a").read())
        val mine = Controls(
            showsPad = false, padOpacity = 40, places = mapOf("A" to Place(0.1f, 0f, 1.2f)),
            aimsByGyro = true, buttons = Pad.lettersSwapped,
            touch = mapOf("A" to Command(Command.Kind.Key, 57)), sticks = mapOf("left-stick" to StickUse.Letters), rumble = RumbleTarget.Both,
        )
        ControlsStore(context, "a").write(mine)
        assertEquals(mine, ControlsStore(context, "a").read())
        assertEquals(mine.copy(showsPad = null), ControlsStore(context, "b").read())
        ControlsStore(context, "b").write(Controls(mouseSpeed = 200))
        assertEquals(mine, ControlsStore(context, "a").read())
    }

    @Test
    fun `controls that cannot be read start over`() {
        context.getSharedPreferences("controls", Context.MODE_PRIVATE).edit().putString("last", """{"rumble":"Table"}""").commit()
        assertEquals(Controls(), ControlsStore(context, "a").read())
    }
}

class VibrationsTest {
    private class FakeMotor(private val name: String, private val log: MutableList<String>) : Motor {
        override fun vibrate(rumble: Rumble, milliseconds: Long) {
            log += "$name ${rumble.low}/${rumble.high}"
        }

        override fun stop() {
            log += "$name stops"
        }
    }

    private val log = mutableListOf<String>()
    private val phone = FakeMotor("phone", log)
    private val pad = FakeMotor("pad", log)
    private val seats = mutableMapOf(0 to Seat(null))
    private val vibrations = Vibrations(phone, seats::get)

    private fun after(change: Vibrations.() -> Unit = {}, now: Long = 0): List<String> {
        log.clear()
        vibrations.change()
        vibrations.update(now)
        return log.toList()
    }

    @Test
    fun `vibrations follow the controller that is plugged in`() {
        assertEquals(listOf("phone 255/128"), after({ orders = mapOf(0 to Rumble(0xFFFF, 0x8000)) }))
        seats[0] = Seat(pad)
        assertEquals(listOf("phone stops", "pad 255/128"), after(now = 1000))
        seats[0] = Seat(null)
        assertEquals(listOf("pad stops", "phone 255/128"), after(now = 2000))
    }

    @Test
    fun `a vibration lasts until the game stops it`() {
        after({ orders = mapOf(0 to Rumble(0xFFFF, 0)) })
        assertEquals(emptyList<String>(), after(now = 5_000))
        assertEquals(listOf("phone 255/0"), after(now = 9_000))
        assertEquals(emptyList<String>(), after(now = 10_000))
        assertEquals(listOf("phone stops"), after({ orders = mapOf(0 to Rumble(0, 0)) }, 10_001))
        assertEquals(emptyList<String>(), after(now = 30_000))
    }

    @Test
    fun `the player decides where and how strong`() {
        seats[0] = Seat(pad)
        val order = mapOf(0 to Rumble(0xFFFF, 300))
        assertEquals(listOf("pad 128/1", "phone 128/1"), after({
            orders = order
            target = RumbleTarget.Both
            strength = 50
        }))
        assertEquals(listOf("pad stops"), after({ target = RumbleTarget.Phone }))
        assertEquals(listOf("phone stops"), after({ target = RumbleTarget.Off }))
        seats[0] = Seat(null)
        assertEquals(emptyList<String>(), after({ target = RumbleTarget.Controller }))
    }

    @Test
    fun `the test vibrates where the game would`() {
        fun tested(target: RumbleTarget, vararg seats: Seat): List<String> {
            log.clear()
            vibrations.target = target
            vibrations.test(seats.toList())
            return log.toList()
        }
        val second = FakeMotor("second", log)
        val (onPad, onPhone) = "pad 255/255" to "phone 255/255"
        assertEquals(listOf(onPad), tested(RumbleTarget.Auto, Seat(pad)))
        assertEquals(listOf(onPhone), tested(RumbleTarget.Auto, Seat(null)))
        assertEquals(listOf(onPhone), tested(RumbleTarget.Auto))
        assertEquals(listOf(onPad, "second 255/255"), tested(RumbleTarget.Controller, Seat(pad), Seat(second)))
        assertEquals(emptyList<String>(), tested(RumbleTarget.Controller, Seat(null)))
        assertEquals(listOf(onPhone), tested(RumbleTarget.Phone, Seat(pad)))
        assertEquals(listOf(onPad, onPhone, "second 255/255"), tested(RumbleTarget.Both, Seat(pad), Seat(second)))
        assertEquals(emptyList<String>(), tested(RumbleTarget.Off, Seat(pad)))
    }

    @Test
    fun `players who share the phone do not cut each other off`() {
        seats[1] = Seat(null)
        assertEquals(listOf("phone 255/255"), after({ orders = mapOf(0 to Rumble(0xFFFF, 0), 1 to Rumble(0, 0xFFFF)) }))
        assertEquals(listOf("phone 0/255"), after({ orders = orders + (0 to Rumble(0, 0)) }))
        seats -= 1
        assertEquals(listOf("phone stops"), after())
    }

    @Test
    fun `nothing vibrates behind a menu`() {
        after({ orders = mapOf(0 to Rumble(0xFFFF, 0)) })
        assertEquals(listOf("phone stops"), after({ isPaused = true }))
        assertEquals(listOf("phone 255/0"), after({ isPaused = false }))
    }
}

@RunWith(RobolectricTestRunner::class)
@Config(sdk = [36])
class TextTest {
    @Test
    fun `an external screen shows the game while the player types`() {
        val editor = EditorInfo()
        GameView(ApplicationProvider.getApplicationContext()).onCreateInputConnection(editor)
        assertEquals(InputType.TYPE_CLASS_TEXT, editor.inputType and InputType.TYPE_MASK_CLASS)
        assertEquals(InputType.TYPE_TEXT_VARIATION_NORMAL, editor.inputType and InputType.TYPE_MASK_VARIATION)
    }

    @Test
    fun `what is over the game gets the keys and the mouse`() {
        val screen = Robolectric.buildActivity(Activity::class.java).setup().get()
        val game = GameView(screen)
        val menu = View(screen).apply { isFocusableInTouchMode = true }
        screen.setContentView(FrameLayout(screen).apply { addView(game); addView(menu) })
        shadowOf(Looper.getMainLooper()).idle()
        game.requestFocus()
        game.setPointer(Pointer(isLocked = true, cursor = "none"))
        game.isPlayed = false
        assertFalse(game.isFocused)
        assertFalse(game.requestFocusFromTouch())
        assertTrue(menu.requestFocus())
        val mouse = MotionEvent.obtain(0, 0, MotionEvent.ACTION_HOVER_MOVE, 10f, 10f, 0)
        val arrow = PointerIcon.getSystemIcon(screen, PointerIcon.TYPE_ARROW)
        assertEquals(arrow, game.onResolvePointerIcon(mouse, 0))
        game.isPlayed = true
        assertTrue(game.isFocused)
        assertEquals(PointerIcon.getSystemIcon(screen, PointerIcon.TYPE_NULL), game.onResolvePointerIcon(mouse, 0))
        mouse.recycle()
    }

    private class Clock {
        private val waiting = mutableListOf<Pair<Long, () -> Unit>>()
        private var now = 0L

        fun later(time: Long, action: () -> Unit) {
            waiting += now + time to action
        }

        fun advance(time: Long) {
            now += time
            while (true) {
                val next = waiting.filter { it.first <= now }.minByOrNull { it.first } ?: return
                waiting -= next
                next.second()
            }
        }
    }

    @Test
    fun `the keyboard comes where the player writes`() {
        val clock = Clock()
        val shown = mutableListOf<Boolean>()
        val writing = WritingKeyboard(clock::later) { shown += it }
        writing.point(true)
        clock.advance(5_000)
        writing.point(false)
        assertEquals(emptyList<Boolean>(), shown)

        writing.click()
        writing.point(true)
        assertEquals(emptyList<Boolean>(), shown)
        clock.advance(SETTLE_MS)
        assertEquals(listOf(true), shown)
        writing.click()
        clock.advance(SETTLE_MS)
        assertEquals(listOf(true, true), shown)

        shown.clear()
        writing.click()
        clock.advance(SETTLE_MS / 2)
        writing.point(false)
        clock.advance(SETTLE_MS)
        assertEquals(listOf(false), shown)
        writing.click()
        clock.advance(SETTLE_MS)
        assertEquals(listOf(false), shown)
    }

    @Test
    fun `a busy program opens the keyboard late, a game never does`() {
        val clock = Clock()
        val shown = mutableListOf<Boolean>()
        val writing = WritingKeyboard(clock::later) { shown += it }
        writing.click()
        clock.advance(PATIENCE_FOR_POINTER_MS - 1)
        writing.point(true)
        assertEquals(listOf(true), shown)
        shown.clear()
        clock.advance(PATIENCE_FOR_POINTER_MS)
        writing.point(false)
        writing.point(true)
        assertEquals(emptyList<Boolean>(), shown)
    }

    @Test
    fun `the buttons of the screen may leave when the keyboard arrives`() {
        val screen = Robolectric.buildActivity(Activity::class.java).setup().get()
        val root = FrameLayout(screen)
        val game = View(screen)
        val buttons = View(screen)
        listOf(game, buttons, View(screen)).forEach(root::addView)
        screen.setContentView(root)
        shadowOf(Looper.getMainLooper()).idle()
        val heights = mutableListOf<Int>()
        followKeyboard(game) {
            heights += it
            if (it > 0) root.removeView(buttons) else if (buttons.parent == null) root.addView(buttons, 1)
        }
        fun arrive(height: Int) {
            val keyboard = Insets.of(0, 0, 0, height)
            val insets = WindowInsetsCompat.Builder().setInsets(WindowInsetsCompat.Type.ime(), keyboard).build()
            root.dispatchApplyWindowInsets(insets.toWindowInsets()!!)
            shadowOf(Looper.getMainLooper()).idle()
        }
        arrive(600)
        assertNull(buttons.parent)
        arrive(0)
        assertEquals(root, buttons.parent)
        assertEquals(listOf(600, 0), heights.takeLast(2))
    }

    @Test
    fun `the image rises above the keyboard, as little as needed`() {
        val screen = Robolectric.buildActivity(Activity::class.java).setup().get()
        val game = GameView(screen)
        screen.setContentView(game)
        shadowOf(Looper.getMainLooper()).idle()
        game.layout(0, 0, 2000, 1000)
        game.setPointer(Pointer(isLocked = true, cursor = "none"))
        fun touch(y: Float) {
            for (action in listOf(MotionEvent.ACTION_DOWN, MotionEvent.ACTION_CANCEL)) {
                MotionEvent.obtain(0, 0, action, 10f, y, 0).let {
                    game.onTouchEvent(it)
                    it.recycle()
                }
            }
        }
        fun riseWith(keyboard: Int): Float {
            game.makeRoom(keyboard)
            shadowOf(Looper.getMainLooper()).idleFor(Duration.ofSeconds(1))
            return -game.translationY
        }
        touch(100f)
        assertEquals(0f, riseWith(600), 0f)
        assertEquals(0f, riseWith(0), 0f)
        touch(900f)
        val rise = riseWith(600)
        assertTrue("$rise", 1000 - 600 > 900 - rise && rise <= 600)
        assertEquals(0f, riseWith(0), 0f)
    }

    @Test
    fun `each letter is typed at once`() {
        val typed = mutableListOf<String>()
        val composer = Composer({ typed += "erase $it" }, { typed += it })
        for (word in listOf("h", "he", "het", "hey")) composer.compose(word)
        assertEquals(listOf("h", "e", "t", "erase 1", "y"), typed)
        typed.clear()
        composer.compose("hey ")
        composer.finish()
        composer.compose("a")
        assertEquals(listOf(" ", "a"), typed)
        typed.clear()
        composer.compose("a\uD83D\uDE80")
        composer.compose("a")
        assertEquals(listOf("\uD83D\uDE80", "erase 1"), typed)
    }

    @Test
    fun `letters taken back are not erased twice`() {
        val typed = mutableListOf<String>()
        val composer = Composer({ typed += "erase $it" }, { typed += it })
        composer.compose("hey")
        composer.shorten(1)
        composer.compose("hex")
        composer.shorten(5)
        composer.compose("a")
        assertEquals(listOf("hey", "erase 1", "x", "erase 5", "a"), typed)
    }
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
        mouse.down(500f, 500f, 20)
        mouse.up(isLast = true, 25)
        assertEquals(listOf("look 20,0", "look 5,-10", "left down", "left up"), events)
    }

    @Test
    fun `the speed changes how the game looks around, not the pointer`() {
        mouse.speed = 2f
        mouse.down(0f, 0f, 0)
        mouse.move(30f, 0f, 5)
        mouse.up(isLast = true, 10)
        assertEquals(listOf("move 0,0", "left down", "move 30,0", "left up"), events)
        events.clear()
        mouse.isLocked = true
        mouse.down(0f, 0f, 20)
        mouse.move(30f, 0f, 25)
        assertEquals(listOf("look 60,0"), events)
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
    fun `both thumbs find the same places, with room between the controls`() {
        for ((width, height, density) in listOf(Triple(2688f, 1216f, 3.25f), Triple(2400f, 1080f, 2.6f), Triple(1280f, 720f, 2f))) {
            val all = touchControls(width, height, density)
            fun middle(vararg labels: String) = all.filter { it.label in labels }.let { group ->
                group.map { it.x }.average().toFloat() to group.map { it.y }.average().toFloat()
            }
            fun stick(axis: Int) = all.single { it.isStick && it.axis == axis }.let { it.x to it.y }
            for ((left, right) in listOf(
                stick(Pad.LEFT_X) to middle("A", "B", "X", "Y"),
                middle("▲", "▼", "◀", "▶") to stick(Pad.RIGHT_X),
                middle("LT") to middle("RT"), middle("LB") to middle("RB"), middle("⧉") to middle("≡"),
            )) {
                assertEquals("on $width", width - left.first, right.first, 0.5f)
                assertEquals("on $width", left.second, right.second, 0.5f)
            }
            val room = all.flatMapIndexed { i, a -> all.drop(i + 1).map { b -> hypot(a.x - b.x, a.y - b.y) - a.radius - b.radius } }.min()
            assertTrue("$room on $width", room >= all.minOf { it.radius } * 0.6f)
        }
    }

    @Test
    fun `controls have the size of a thumb and stay within its reach on the Redmagic`() {
        val millimetre = 430 / 25.4f
        for (control in touchControls(2688f, 1216f, 3.25f)) {
            val size = control.radius * 2 / millimetre
            assertTrue("$control: $size mm", size >= 7.4f)
            val side = minOf(control.x, 2688f - control.x) / millimetre
            if (control.button != Pad.BACK && control.button != Pad.START) assertTrue("$control: $side mm", side <= 60)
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
    fun `each control can send something else`() {
        val space = Command(Command.Kind.Key, 57)
        val click = Command(Command.Kind.Mouse, BUTTON_LEFT)
        val pad = TouchPadState(
            controls, mapOf("A" to space, "RT" to click, "up" to Command(Command.Kind.Pad, Pad.LEFT_TRIGGER_BIT), "right-stick" to space),
        )
        for ((finger, label) in listOf("A", "RT", "▲", "B").withIndex()) control(label).let { pad.down(finger, it.x, it.y, 0) }
        assertEquals(setOf(space, click), pad.presses)
        assertEquals(Pad.B, pad.buttons)
        assertEquals(Short.MAX_VALUE, pad.axes[Pad.LEFT_TRIGGER])
        assertEquals(0.toShort(), pad.axes[Pad.RIGHT_TRIGGER])
        for (finger in 0..3) pad.up(finger, 500)
        assertEquals(emptySet<Command>(), pad.presses)
        val stick = controls.first { it.name == "right-stick" }
        pad.down(1, stick.x, stick.y, 0)
        pad.up(1, 100)
        assertEquals(setOf(space), pad.presses)
        pad.endClick()
        assertEquals(emptySet<Command>(), pad.presses)
    }

    @Test
    fun `a stick can press the keys that walk`() {
        val pad = TouchPadState(controls, sticks = mapOf("left-stick" to StickUse.Letters))
        val stick = controls.first { it.name == "left-stick" }
        fun keysAt(x: Float, y: Float): List<Int> {
            pad.move(1, stick.x + x * stick.radius, stick.y + y * stick.radius)
            return pad.presses.map { it.code }
        }
        pad.down(1, stick.x, stick.y, 0)
        assertEquals(emptyList<Int>(), keysAt(0.1f, 0.1f))
        assertEquals(listOf(17), keysAt(0f, -1f))
        assertEquals(listOf(17), keysAt(0.3f, -1f))
        assertEquals(listOf(17, 32), keysAt(0.7f, -0.7f))
        assertEquals(listOf(31, 30), keysAt(-0.7f, 0.7f))
        assertTrue(pad.axes.all { it == 0.toShort() })
        pad.up(1, 500)
        assertEquals(emptySet<Command>(), pad.presses)
        pad.down(1, stick.x, stick.y, 600)
        pad.up(1, 650)
        assertEquals(0, pad.buttons)
    }

    @Test
    fun `the side bar knows every control of the screen`() {
        assertEquals(controls.associate { it.name to it.button }, touchButtons.toMap())
        assertEquals(controls.size, touchButtons.size)
    }

    @Test
    fun `keys have the names written on the keyboard of the player`() {
        fun names(layout: KeyboardLayout) = LETTER_KEYS.joinToString("") { nameOf(Command(Command.Kind.Key, it), layout) }
        assertEquals("ZSQD", names(KeyboardLayout.French))
        assertEquals("WSAD", names(KeyboardLayout.American))
        for (layout in KeyboardLayout.entries) {
            val keys = keyNames(layout)
            assertEquals(26, keys.count { it.second.length == 1 && it.second[0] in 'A'..'Z' })
            assertEquals(keys.size, keys.distinctBy { it.first }.size)
            assertEquals(keys.size, keys.distinctBy { it.second }.size)
        }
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
