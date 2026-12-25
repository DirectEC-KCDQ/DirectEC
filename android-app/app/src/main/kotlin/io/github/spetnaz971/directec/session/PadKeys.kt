// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.
package io.github.spetnaz971.directec.session

import android.os.Handler
import android.view.KeyEvent
import android.view.ViewConfiguration
import kotlin.math.abs

interface PadListener {
    val use: Use?

    fun answer(button: Int)

    fun key(keyCode: Int, isDown: Boolean, repeat: Int)

    fun lean(value: Float) = Unit

    enum class Use { Game, Menu, Question }
}

class PadKeys(
    private val listener: PadListener,
    private val handler: Handler,
    private val play: (buttons: Int, axes: ShortArray) -> Unit,
) {
    private var use: PadListener.Use? = null
    private var held = 0
    private var ignored = 0

    private var pressed = 0
    private var repeated = 0
    private val repeat = object : Runnable {
        override fun run() {
            repeated++
            for (bit in bitsOf(pressed and ARROWS)) listener.key(keys.getValue(bit), true, repeated)
            handler.postDelayed(this, ViewConfiguration.getKeyRepeatDelay().toLong())
        }
    }

    fun follow(report: PadReport) {
        val before = held
        held = report.buttons or movesOf(report.axes)
        if (use != listener.use) {
            stop()
            use = listener.use
            ignored = before
        }
        ignored = ignored and held
        when (use) {
            PadListener.Use.Game -> play(report.buttons and ignored.inv(), report.axes)
            PadListener.Use.Menu -> {
                press(held and ignored.inv())
                listener.lean(report.axes[Pad.RIGHT_Y] / Short.MAX_VALUE.toFloat())
            }
            PadListener.Use.Question -> {
                val fresh = held and before.inv()
                Pad.names.find { (bit) -> fresh and bit != 0 }?.let { (bit) -> listener.answer(bit) }
            }
            null -> Unit
        }
    }

    fun stop() {
        handler.removeCallbacks(repeat)
        pressed = 0
        listener.lean(0f)
    }

    private fun press(all: Int) {
        val now = all or (all shr STICK_SHIFT and ARROWS)
        val changed = (now xor pressed) and KEYS
        if (changed == 0) return
        pressed = now
        for (bit in bitsOf(changed)) listener.key(keys.getValue(bit), now and bit != 0, 0)
        handler.removeCallbacks(repeat)
        repeated = 0
        if (pressed and ARROWS != 0) handler.postDelayed(repeat, ViewConfiguration.getKeyRepeatTimeout().toLong())
    }

    private fun movesOf(axes: ShortArray): Int {
        var moves = 0
        if (axes[Pad.LEFT_TRIGGER] > Pad.PRESSED) moves = moves or Pad.LEFT_TRIGGER_BIT
        if (axes[Pad.RIGHT_TRIGGER] > Pad.PRESSED) moves = moves or Pad.RIGHT_TRIGGER_BIT
        val (x, y) = axes[Pad.LEFT_X].toInt() to axes[Pad.LEFT_Y].toInt()
        val arrow = when {
            maxOf(abs(x), abs(y)) <= Pad.PRESSED -> 0
            abs(x) > abs(y) -> if (x < 0) Pad.LEFT else Pad.RIGHT
            else -> if (y < 0) Pad.UP else Pad.DOWN
        }
        return moves or (arrow shl STICK_SHIFT)
    }

    private companion object {
        const val ARROWS = Pad.UP or Pad.DOWN or Pad.LEFT or Pad.RIGHT

        const val STICK_SHIFT = 8

        val keys = mapOf(
            Pad.A to KeyEvent.KEYCODE_DPAD_CENTER,
            Pad.B to KeyEvent.KEYCODE_BACK,
            Pad.GUIDE to KeyEvent.KEYCODE_BUTTON_MODE,
            Pad.X to KeyEvent.KEYCODE_BUTTON_X,
            Pad.Y to KeyEvent.KEYCODE_BUTTON_Y,
            Pad.LEFT_SHOULDER to KeyEvent.KEYCODE_BUTTON_L1,
            Pad.RIGHT_SHOULDER to KeyEvent.KEYCODE_BUTTON_R1,
            Pad.UP to KeyEvent.KEYCODE_DPAD_UP,
            Pad.DOWN to KeyEvent.KEYCODE_DPAD_DOWN,
            Pad.LEFT to KeyEvent.KEYCODE_DPAD_LEFT,
            Pad.RIGHT to KeyEvent.KEYCODE_DPAD_RIGHT,
        )
        val KEYS = keys.keys.fold(0, Int::or)

        fun bitsOf(bits: Int): List<Int> = keys.keys.filter { bits and it != 0 }
    }
}
