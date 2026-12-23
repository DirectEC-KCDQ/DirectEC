// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.
package io.github.spetnaz971.directec.session

import android.annotation.SuppressLint
import android.content.Context
import android.graphics.Canvas
import android.graphics.Color
import android.graphics.Paint
import android.view.HapticFeedbackConstants
import android.view.MotionEvent
import android.view.View
import io.github.spetnaz971.directec.core.tr
import io.github.spetnaz971.directec.data.Command
import io.github.spetnaz971.directec.data.Controls
import io.github.spetnaz971.directec.data.KeyboardLayout
import io.github.spetnaz971.directec.data.StickUse
import kotlin.math.hypot

/** Something to touch. Positions and sizes are in pixels. */
data class Control(
    /** Shared by the arrows, which move together. */
    val id: String,
    val label: String,
    val x: Float,
    val y: Float,
    val radius: Float,
    /** A bit of [Pad]: what it sends unless the player chose something else. */
    val button: Int,
    /** First axis of the stick. */
    val axis: Int? = null,
    /** Unlike the [id], of this control only. */
    val name: String = id,
) {
    val isStick: Boolean get() = axis != null
}

/**
 * Where the controls are, for thumbs holding a phone of this size. Both halves mirror each
 * other: a stick faces the four letters, the arrows face the other stick.
 */
fun touchControls(width: Float, height: Float, density: Float): List<Control> {
    // Small phones get smaller controls instead of overlapping ones.
    val unit = minOf(density, height / 400f, width / 760f)
    val button = 26 * unit
    val arrow = 24 * unit
    val stick = 62 * unit
    val small = 21 * unit
    // Between the middle of a group and its buttons.
    val letters = 54 * unit
    val arrows = 48 * unit
    // Where thumbs rest, then where they reach.
    val outerX = 116 * unit
    val outerY = height - 156 * unit
    val innerX = outerX + 156 * unit
    val innerY = height - 98 * unit
    val top = 62 * unit
    val triggerX = 62 * unit
    val shoulderX = triggerX + 70 * unit
    val faceX = width - outerX
    return listOf(
        Control("A", "A", faceX, outerY + letters, button, Pad.A),
        Control("B", "B", faceX + letters, outerY, button, Pad.B),
        Control("X", "X", faceX - letters, outerY, button, Pad.X),
        Control("Y", "Y", faceX, outerY - letters, button, Pad.Y),
        Control("left-stick", "", outerX, outerY, stick, Pad.LEFT_STICK, Pad.LEFT_X),
        Control("right-stick", "", width - innerX, innerY, stick, Pad.RIGHT_STICK, Pad.RIGHT_X),
        Control("arrows", "▲", innerX, innerY - arrows, arrow, Pad.UP, name = "up"),
        Control("arrows", "▼", innerX, innerY + arrows, arrow, Pad.DOWN, name = "down"),
        Control("arrows", "◀", innerX - arrows, innerY, arrow, Pad.LEFT, name = "left"),
        Control("arrows", "▶", innerX + arrows, innerY, arrow, Pad.RIGHT, name = "right"),
        Control("LT", "LT", triggerX, top, button, Pad.LEFT_TRIGGER_BIT),
        Control("LB", "LB", shoulderX, top, button, Pad.LEFT_SHOULDER),
        Control("RB", "RB", width - shoulderX, top, button, Pad.RIGHT_SHOULDER),
        Control("RT", "RT", width - triggerX, top, button, Pad.RIGHT_TRIGGER_BIT),
        Control("back", "⧉", width / 2 - letters, top, small, Pad.BACK),
        Control("start", "≡", width / 2 + letters, top, small, Pad.START),
    )
}

/** Follows the fingers put on the controls. */
class TouchPadState(
    private val controls: List<Control>,
    private val commands: Map<String, Command> = emptyMap(),
    private val sticks: Map<String, StickUse> = emptyMap(),
) {
    private class Hold(val control: Control, val time: Long, val x: Float, val y: Float) {
        var hasMoved = false
    }

    private val holds = mutableMapOf<Int, Hold>()
    private var clicked = emptySet<Control>()

    /** Where the sticks are, whatever they send. */
    private val tilts = ShortArray(Pad.AXES)

    /** What the player asks for now. */
    private val held: List<Command> get() =
        (holds.values.map { it.control }.filter { !it.isStick } + clicked).mapNotNull {
            // A stick that presses keys must not plug a controller in.
            commands[it.name] ?: Command(Command.Kind.Pad, it.button).takeIf { _ -> useOf(it) == StickUse.Stick }
        }

    private val bits: Int get() = held.filter { it.kind == Command.Kind.Pad }.fold(0) { bits, command -> bits or command.code }

    val buttons: Int get() = bits and (Pad.LEFT_TRIGGER_BIT or Pad.RIGHT_TRIGGER_BIT).inv()

    val axes: ShortArray get() = ShortArray(Pad.AXES).also { axes ->
        for (stick in controls) {
            val axis = stick.axis?.takeIf { useOf(stick) == StickUse.Stick } ?: continue
            tilts.copyInto(axes, axis, axis, axis + 2)
        }
        if (bits and Pad.LEFT_TRIGGER_BIT != 0) axes[Pad.LEFT_TRIGGER] = Short.MAX_VALUE
        if (bits and Pad.RIGHT_TRIGGER_BIT != 0) axes[Pad.RIGHT_TRIGGER] = Short.MAX_VALUE
    }

    /** Keys of the keyboard and buttons of the mouse. */
    val presses: Set<Command> get() = held.filterTo(mutableSetOf()) { it.kind != Command.Kind.Pad }.apply {
        for (stick in controls) {
            val keys = when (useOf(stick)) {
                StickUse.Stick -> continue
                StickUse.Letters -> LETTER_KEYS
                StickUse.Arrows -> ARROW_KEYS
            }
            val (x, y) = tiltOf(stick)
            val isFar = hypot(x, y) > PUSHED
            // Eight directions of the same size.
            val limit = hypot(x, y) * DIAGONAL
            val isPushed = listOf(-y > limit, y > limit, -x > limit, x > limit)
            keys.zip(isPushed).forEach { (key, isOn) -> if (isFar && isOn) add(Command(Command.Kind.Key, key)) }
        }
    }

    private fun useOf(control: Control): StickUse = if (control.isStick) sticks[control.name] ?: StickUse.Stick else StickUse.Stick

    /** From -1 to 1, on both axes. */
    fun tiltOf(stick: Control): Pair<Float, Float> {
        val axis = stick.axis ?: return 0f to 0f
        return tilts[axis] / Short.MAX_VALUE.toFloat() to tilts[axis + 1] / Short.MAX_VALUE.toFloat()
    }

    fun isHeld(control: Control): Boolean = holds.values.any { it.control === control }

    /** Returns false if there is nothing there: the game gets the finger. */
    fun down(finger: Int, x: Float, y: Float, time: Long): Boolean {
        clicked = emptySet()
        // Thumbs are not precise: a control is larger than it looks.
        val control = controls
            .filter { hypot(x - it.x, y - it.y) <= it.radius * REACH }
            .minByOrNull { hypot(x - it.x, y - it.y) / it.radius }
            ?: return false
        if (isHeld(control)) return true
        holds[finger] = Hold(control, time, x, y)
        steer(control, x, y)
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
        if (axis != null) tilts.fill(0, axis, axis + 2)
        val isClick = hold.control.isStick && !hold.hasMoved && time - hold.time < CLICK_MS
        if (isClick) clicked += hold.control
        return isClick
    }

    fun endClick() {
        clicked = emptySet()
    }

    fun release() {
        holds.clear()
        clicked = emptySet()
        tilts.fill(0)
    }

    private fun steer(control: Control, x: Float, y: Float) {
        val axis = control.axis ?: return
        val dx = (x - control.x) / control.radius
        val dy = (y - control.y) / control.radius
        // The edge of the circle is the end of the course, in every direction.
        val length = hypot(dx, dy).coerceAtLeast(1f)
        tilts[axis] = PadState.toShort(dx / length)
        tilts[axis + 1] = PadState.toShort(dy / length)
    }

    private companion object {
        const val REACH = 1.25f
        const val STILL = 0.2f
        const val CLICK_MS = 200L

        /** Part of the course of a stick that presses a key. */
        const val PUSHED = 0.3f

        /** Sine of an eighth of a half turn. */
        const val DIAGONAL = 0.3827f
    }
}

/** Controller drawn over the game. */
@SuppressLint("ViewConstructor")
class TouchPadView(
    context: Context,
    private val settings: Controls,
    private val layout: KeyboardLayout,
    private val onChange: (buttons: Int, axes: ShortArray) -> Unit,
    /** For what is not of a controller. */
    private val onPress: (command: Command, isPressed: Boolean) -> Unit,
    /** The control to place first, by name. */
    private val first: String? = null,
) : View(context) {
    private var controls = emptyList<Control>()
    private var state = TouchPadState(controls)
    private var pressed = emptySet<Command>()
    private val line = Paint(Paint.ANTI_ALIAS_FLAG).apply {
        style = Paint.Style.STROKE
        strokeWidth = 2 * resources.displayMetrics.density
    }
    private val fill = Paint(Paint.ANTI_ALIAS_FLAG)
    private val text = Paint(Paint.ANTI_ALIAS_FLAG).apply { textAlign = Paint.Align.CENTER }

    init {
        contentDescription = tr("Boutons virtuels")
        alpha = settings.padOpacity / 100f
    }

    /** Set while the player moves the controls instead of playing. */
    var arrangement: PadArrangement? = null
        private set

    /** Called with the control being moved, by its name. */
    var onArrange: ((chosen: String?) -> Unit)? = null
        set(value) {
            field = value
            // Faint controls cannot be placed.
            if (value != null) alpha = 1f
        }

    override fun onSizeChanged(width: Int, height: Int, oldWidth: Int, oldHeight: Int) {
        val usual = touchControls(width.toFloat(), height.toFloat(), resources.displayMetrics.density)
        if (onArrange != null) arrangement = PadArrangement(usual, width.toFloat(), height.toFloat(), settings.places, first)
        controls = arrange(usual, settings.places, width.toFloat(), height.toFloat())
        state = TouchPadState(controls, settings.touch, settings.sticks)
        onArrange?.invoke(arrangement?.chosen)
    }

    // A controller has no "click" of its own.
    @SuppressLint("ClickableViewAccessibility")
    override fun onTouchEvent(event: MotionEvent): Boolean {
        arrangement?.let {
            move(it, event)
            return true
        }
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

    /** With one finger: the others are ignored. */
    private fun move(arrangement: PadArrangement, event: MotionEvent) {
        when (event.actionMasked) {
            MotionEvent.ACTION_DOWN -> arrangement.grab(event.x, event.y)
            MotionEvent.ACTION_MOVE -> arrangement.drag(event.x - lastX, event.y - lastY)
            MotionEvent.ACTION_UP, MotionEvent.ACTION_CANCEL -> arrangement.drop()
            else -> return
        }
        lastX = event.x
        lastY = event.y
        redraw()
    }

    private var lastX = 0f
    private var lastY = 0f

    /** To be called after a change of the [arrangement]. */
    fun redraw() {
        controls = arrangement?.controls ?: controls
        onArrange?.invoke(arrangement?.chosen)
        invalidate()
    }

    private fun publish() {
        val now = state.presses
        for (command in pressed - now) onPress(command, false)
        for (command in now - pressed) onPress(command, true)
        pressed = now
        onChange(state.buttons, state.axes)
        invalidate()
    }

    fun release() {
        state.release()
        publish()
    }

    override fun onDraw(canvas: Canvas) {
        for (control in controls) {
            val isHeld = state.isHeld(control) || arrangement?.isChosen(control) == true
            fill.color = if (isHeld) HELD else IDLE
            canvas.drawCircle(control.x, control.y, control.radius, fill)
            line.color = SHADE
            canvas.drawCircle(control.x, control.y, control.radius + line.strokeWidth, line)
            line.color = if (isHeld) ORANGE else LINE
            canvas.drawCircle(control.x, control.y, control.radius, line)
            if (control.isStick) {
                val (tiltX, tiltY) = state.tiltOf(control)
                val x = control.x + tiltX * control.radius * 0.6f
                val y = control.y + tiltY * control.radius * 0.6f
                fill.color = if (isHeld) ORANGE else LINE
                canvas.drawCircle(x, y, control.radius * 0.42f, fill)
            } else {
                val label = settings.touch[control.name]?.let { nameOf(it, layout) } ?: control.label
                write(canvas, label.split(' ', limit = 2), control, if (isHeld) ORANGE else LABEL)
            }
        }
    }

    /** Long names stay inside, on two lines if need be. */
    private fun write(canvas: Canvas, lines: List<String>, control: Control, color: Int) {
        text.textSize = control.radius * if (lines.size > 1) 0.6f else 0.8f
        text.textSize *= minOf(1f, control.radius * (if (lines.size > 1) 1.5f else 1.7f) / lines.maxOf(text::measureText))
        for ((i, line) in lines.withIndex()) {
            val y = control.y + text.textSize * (0.35f + i - (lines.size - 1) / 2f)
            // Readable over any game, from black to white.
            text.style = Paint.Style.STROKE
            text.strokeWidth = text.textSize / 8
            text.color = Color.BLACK
            canvas.drawText(line, control.x, y, text)
            text.style = Paint.Style.FILL
            text.color = color
            canvas.drawText(line, control.x, y, text)
        }
    }

    private companion object {
        const val STICK_CLICK_MS = 60L
        const val ORANGE = 0xFFFF7A1A.toInt()
        const val IDLE = 0x33000000
        const val SHADE = 0x80000000.toInt()
        const val HELD = 0x66FF7A1A
        const val LINE = 0xB3FFFFFF.toInt()
        const val LABEL = Color.WHITE
    }
}
