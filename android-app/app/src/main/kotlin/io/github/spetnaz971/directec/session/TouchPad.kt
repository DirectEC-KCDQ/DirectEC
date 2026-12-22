// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.
package io.github.spetnaz971.directec.session

import android.annotation.SuppressLint
import android.content.Context
import android.graphics.Canvas
import android.graphics.Paint
import android.view.HapticFeedbackConstants
import android.view.MotionEvent
import android.view.View
import kotlin.math.hypot

/** Something to touch. Positions and sizes are in pixels. */
data class Control(
    val label: String,
    val x: Float,
    val y: Float,
    val radius: Float,
    /** Bits of [Pad], 0 for a stick or a trigger. */
    val button: Int = 0,
    /** First axis of the stick, or axis of the trigger. */
    val axis: Int? = null,
    val isStick: Boolean = false,
)

/** Where the controls are, for thumbs holding a phone of this size. */
fun touchControls(width: Float, height: Float, density: Float): List<Control> {
    // Small phones get smaller controls instead of overlapping ones.
    val unit = minOf(density, height / 400f, width / 760f)
    val button = 26 * unit
    val gap = 54 * unit
    val margin = 36 * unit
    val faceX = width - margin - button - gap
    val faceY = height - margin - button - gap - 40 * unit
    val padX = margin + button + gap
    val stick = 62 * unit
    val top = margin + button
    return listOf(
        Control("A", faceX, faceY + gap, button, Pad.A),
        Control("B", faceX + gap, faceY, button, Pad.B),
        Control("X", faceX - gap, faceY, button, Pad.X),
        Control("Y", faceX, faceY - gap, button, Pad.Y),
        Control("", padX, faceY, stick, Pad.LEFT_STICK, Pad.LEFT_X, isStick = true),
        Control("", faceX - 3.6f * gap, height - margin - stick, stick, Pad.RIGHT_STICK, Pad.RIGHT_X, isStick = true),
        Control("▲", padX + 3.6f * gap, height - margin - button - 1.5f * gap, button * 0.85f, Pad.UP),
        Control("▼", padX + 3.6f * gap, height - margin - button, button * 0.85f, Pad.DOWN),
        Control("◀", padX + 2.85f * gap, height - margin - button - 0.75f * gap, button * 0.85f, Pad.LEFT),
        Control("▶", padX + 4.35f * gap, height - margin - button - 0.75f * gap, button * 0.85f, Pad.RIGHT),
        Control("LT", margin + button, top, button, axis = Pad.LEFT_TRIGGER),
        Control("LB", margin + button + 1.3f * gap, top, button, Pad.LEFT_SHOULDER),
        Control("RB", width - margin - button - 1.3f * gap, top, button, Pad.RIGHT_SHOULDER),
        Control("RT", width - margin - button, top, button, axis = Pad.RIGHT_TRIGGER),
        Control("⧉", width / 2 - gap, top, button * 0.8f, Pad.BACK),
        Control("≡", width / 2 + gap, top, button * 0.8f, Pad.START),
    )
}

/** Follows the fingers put on the controls. */
class TouchPadState(private val controls: List<Control>) {
    private class Hold(val control: Control, val time: Long, val x: Float, val y: Float) {
        var hasMoved = false
    }

    private val holds = mutableMapOf<Int, Hold>()
    private var clicked = 0
    val axes = ShortArray(Pad.AXES)

    val buttons: Int get() = holds.values.fold(clicked) { bits, hold ->
        if (hold.control.isStick) bits else bits or hold.control.button
    }

    fun isHeld(control: Control): Boolean = holds.values.any { it.control === control }

    /** Returns false if there is nothing there: the game gets the finger. */
    fun down(finger: Int, x: Float, y: Float, time: Long): Boolean {
        clicked = 0
        // Thumbs are not precise: a control is larger than it looks.
        val control = controls
            .filter { hypot(x - it.x, y - it.y) <= it.radius * REACH }
            .minByOrNull { hypot(x - it.x, y - it.y) / it.radius }
            ?: return false
        if (isHeld(control)) return true
        holds[finger] = Hold(control, time, x, y)
        if (control.isStick) steer(control, x, y) else control.axis?.let { axes[it] = Short.MAX_VALUE }
        return true
    }

    fun move(finger: Int, x: Float, y: Float) {
        val hold = holds[finger] ?: return
        if (!hold.control.isStick) return
        if (hypot(x - hold.x, y - hold.y) > hold.control.radius * STILL) hold.hasMoved = true
        steer(hold.control, x, y)
    }

    /** Returns true if a stick was clicked by a short tap: call [endClick] a little later. */
    fun up(finger: Int, time: Long): Boolean {
        val hold = holds.remove(finger) ?: return false
        val axis = hold.control.axis
        if (axis != null) {
            axes[axis] = 0
            if (hold.control.isStick) axes[axis + 1] = 0
        }
        val isClick = hold.control.isStick && !hold.hasMoved && time - hold.time < CLICK_MS
        if (isClick) clicked = clicked or hold.control.button
        return isClick
    }

    fun endClick() {
        clicked = 0
    }

    fun release() {
        holds.clear()
        clicked = 0
        axes.fill(0)
    }

    private fun steer(control: Control, x: Float, y: Float) {
        val axis = control.axis ?: return
        val dx = (x - control.x) / control.radius
        val dy = (y - control.y) / control.radius
        // The edge of the circle is the end of the course, in every direction.
        val length = hypot(dx, dy).coerceAtLeast(1f)
        axes[axis] = PadState.toShort(dx / length)
        axes[axis + 1] = PadState.toShort(dy / length)
    }

    private companion object {
        const val REACH = 1.25f
        const val STILL = 0.2f
        const val CLICK_MS = 200L
    }
}

/** Controller drawn over the game. */
@SuppressLint("ViewConstructor")
class TouchPadView(context: Context, private val onChange: (buttons: Int, axes: ShortArray) -> Unit) : View(context) {
    private var controls = emptyList<Control>()
    private var state = TouchPadState(controls)
    private val line = Paint(Paint.ANTI_ALIAS_FLAG).apply {
        style = Paint.Style.STROKE
        strokeWidth = 2 * resources.displayMetrics.density
    }
    private val fill = Paint(Paint.ANTI_ALIAS_FLAG)
    private val text = Paint(Paint.ANTI_ALIAS_FLAG).apply { textAlign = Paint.Align.CENTER }

    init {
        contentDescription = "Manette tactile"
    }

    override fun onSizeChanged(width: Int, height: Int, oldWidth: Int, oldHeight: Int) {
        controls = touchControls(width.toFloat(), height.toFloat(), resources.displayMetrics.density)
        state = TouchPadState(controls)
    }

    // A controller has no "click" of its own.
    @SuppressLint("ClickableViewAccessibility")
    override fun onTouchEvent(event: MotionEvent): Boolean {
        val index = event.actionIndex
        val finger = event.getPointerId(index)
        when (event.actionMasked) {
            MotionEvent.ACTION_DOWN, MotionEvent.ACTION_POINTER_DOWN -> {
                val isTaken = state.down(finger, event.getX(index), event.getY(index), event.eventTime)
                // The first finger decides who gets the gesture.
                if (!isTaken) return event.actionMasked != MotionEvent.ACTION_DOWN
                performHapticFeedback(HapticFeedbackConstants.VIRTUAL_KEY)
            }
            MotionEvent.ACTION_MOVE -> for (i in 0 until event.pointerCount) {
                state.move(event.getPointerId(i), event.getX(i), event.getY(i))
            }
            MotionEvent.ACTION_UP, MotionEvent.ACTION_POINTER_UP -> if (state.up(finger, event.eventTime)) {
                postDelayed({
                    state.endClick()
                    publish()
                }, STICK_CLICK_MS)
            }
            MotionEvent.ACTION_CANCEL -> state.release()
        }
        publish()
        return true
    }

    private fun publish() {
        onChange(state.buttons, state.axes)
        invalidate()
    }

    fun release() {
        state.release()
        publish()
    }

    override fun onDraw(canvas: Canvas) {
        for (control in controls) {
            val isHeld = state.isHeld(control)
            fill.color = if (isHeld) HELD else IDLE
            line.color = if (isHeld) ORANGE else LINE
            canvas.drawCircle(control.x, control.y, control.radius, fill)
            canvas.drawCircle(control.x, control.y, control.radius, line)
            if (control.isStick) {
                val axis = control.axis ?: continue
                val x = control.x + state.axes[axis] / 32767f * control.radius * 0.6f
                val y = control.y + state.axes[axis + 1] / 32767f * control.radius * 0.6f
                fill.color = if (isHeld) ORANGE else LINE
                canvas.drawCircle(x, y, control.radius * 0.42f, fill)
            } else {
                text.color = if (isHeld) ORANGE else LABEL
                text.textSize = control.radius * 0.8f
                canvas.drawText(control.label, control.x, control.y + text.textSize * 0.35f, text)
            }
        }
    }

    private companion object {
        const val STICK_CLICK_MS = 60L
        const val ORANGE = 0xFFFF7A1A.toInt()
        const val IDLE = 0x33000000
        const val HELD = 0x66FF7A1A
        const val LINE = 0x80FFFFFF.toInt()
        const val LABEL = 0xCCFFFFFF.toInt()
    }
}
