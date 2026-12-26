// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.
package io.github.spetnaz971.directec.session

import android.hardware.input.InputManager
import android.view.InputDevice
import android.view.KeyEvent
import android.view.MotionEvent
import io.github.spetnaz971.directec.core.NativeCore
import io.github.spetnaz971.directec.core.tr
import io.github.spetnaz971.directec.data.Controls
import kotlin.math.hypot
import kotlin.math.roundToInt

private const val SLOTS = 8
private const val TOUCH = Int.MIN_VALUE

data class Peripheral(
    val id: Int,
    val name: String,
    val kind: Kind,
    val player: Int? = null,
    val battery: Int? = null,
    val vibrates: Boolean = false,
) {
    enum class Kind(private val french: String) {
        Controller("Manette"), Mouse("Souris"), Keyboard("Clavier"),
        ;

        val label: String get() = tr(french)
    }
}

interface PadSink {
    fun send(slot: Int, vendor: Int, product: Int, version: Int, buttons: Int, axes: ShortArray, name: String)

    fun gone(slot: Int)
}

object CorePads : PadSink {
    override fun send(slot: Int, vendor: Int, product: Int, version: Int, buttons: Int, axes: ShortArray, name: String) =
        NativeCore.gamepad(slot, vendor, product, version, buttons, axes, name)

    override fun gone(slot: Int) = NativeCore.gamepadGone(slot)
}

class Controllers(
    private val input: InputManager,
    private val actsAsXbox: Boolean,
    private val onCountChange: (Int) -> Unit,
    private val onMenu: () -> Unit,
    private val onLeave: (slot: Int) -> Unit,
    private val sink: PadSink = CorePads,
) : InputManager.InputDeviceListener {
    private class Player(
        val slot: Int, val vendor: Int, val product: Int, val name: String, val state: PadState, val motor: Motor?,
        val model: Pair<Int, Int>, val label: String,
    )

    private class Heir(val id: Int, val model: Pair<Int, Int>, val label: String, val motor: Motor)

    private val players = mutableMapOf<Int, Player>()
    private val heirs = mutableListOf<Heir>()
    private var aimX = 0f
    private var aimY = 0f

    var settings = Controls()
        set(value) {
            field = value
            players.values.forEach(::send)
        }

    val isUsed: Boolean get() = players.isNotEmpty()

    fun seatOf(slot: Int): Seat? = players.values.find { it.slot == slot }?.let { Seat(it.motor) }

    val seats: List<Seat> get() = players.filterKeys { it != TOUCH }.values.map { Seat(it.motor) }

    private val physicalCount: Int get() = players.keys.count { it != TOUCH }

    fun start() {
        input.registerInputDeviceListener(this, null)
        input.inputDeviceIds.forEach(::onInputDeviceAdded)
        onCountChange(physicalCount)
    }

    fun stop() {
        input.unregisterInputDeviceListener(this)
        players.clear()
        heirs.clear()
    }

    override fun onInputDeviceAdded(deviceId: Int) {
        val device = input.getInputDevice(deviceId) ?: return
        if (deviceId in players || !isController(device)) return
        val has = { axis: Int -> device.getMotionRange(axis, InputDevice.SOURCE_JOYSTICK) != null }
        val usesZ = has(MotionEvent.AXIS_Z) && has(MotionEvent.AXIS_RZ)
        val state = PadState(
            hasAnalogTriggers = TRIGGERS.any(has),
            rightX = if (usesZ) MotionEvent.AXIS_Z else MotionEvent.AXIS_RX,
            rightY = if (usesZ) MotionEvent.AXIS_RZ else MotionEvent.AXIS_RY,
        )
        plug(deviceId, device.vendorId, device.productId, device.name, state, AndroidMotor.of(device.vibratorManager))
    }

    internal fun plug(id: Int, vendor: Int, product: Int, name: String, state: PadState, motor: Motor?) {
        if (physicalCount == 0) {
            if (actsAsXbox) players -= TOUCH else remove(TOUCH)
        }
        add(id, vendor, product, name, state, motor)
        onCountChange(physicalCount)
    }

    override fun onInputDeviceRemoved(deviceId: Int) {
        val player = players[deviceId]
        val heir = heirs.find { it.model == player?.model }
        if (player != null && heir != null) {
            heirs -= heir
            players -= deviceId
            players[heir.id] = Player(player.slot, player.vendor, player.product, player.name, PadState(), heir.motor, heir.model, heir.label)
            send(players.getValue(heir.id))
        } else {
            remove(deviceId)
        }
        onCountChange(physicalCount)
    }

    fun replace(id: Int, vendor: Int, product: Int, label: String, motor: Motor) {
        val model = vendor to product
        val waiting = players.values.count { it.model == model && it.motor == null } - heirs.count { it.model == model }
        if (waiting > 0) heirs += Heir(id, model, label, motor) else plug(id, vendor, product, label, PadState(), motor)
    }

    fun report(id: Int, buttons: Int, axes: ShortArray) {
        val player = players[id] ?: return
        player.state.set(buttons, axes)
        send(player)
    }

    fun leave(id: Int) {
        heirs.removeAll { it.id == id }
        remove(id)
        onCountChange(physicalCount)
    }

    fun vibrates(vendor: Int, product: Int): Boolean =
        players.any { (id, player) -> id >= 0 && player.model == vendor to product && player.motor != null }

    override fun onInputDeviceChanged(deviceId: Int) = Unit

    fun key(event: KeyEvent): Boolean {
        val player = players[event.deviceId] ?: return false
        if (event.repeatCount > 0) return PadState.bitOf(event.keyCode) != null
        if (!player.state.key(event.keyCode, event.action == KeyEvent.ACTION_DOWN)) return false
        send(player)
        return true
    }

    fun motion(event: MotionEvent): Boolean {
        if (!event.isFromSource(InputDevice.SOURCE_JOYSTICK)) return false
        val player = players[event.deviceId] ?: return false
        player.state.motion(event::getAxisValue)
        send(player)
        return true
    }

    fun touch(buttons: Int, axes: ShortArray) {
        val isIdle = buttons == 0 && axes.all { it == 0.toShort() }
        if (isIdle && TOUCH !in players) return
        val player = players[TOUCH] ?: add(TOUCH, XBOX_VENDOR, XBOX_PRODUCT, XBOX_NAME, PadState(), null) ?: return
        player.state.set(buttons, axes)
        send(player)
    }

    fun aim(x: Float, y: Float) {
        val length = hypot(x, y)
        val factor = if (length == 0f) 0f else (IGNORED + (1 - IGNORED) * minOf(length, 1f)) / length
        if (aimX == x * factor && aimY == y * factor) return
        aimX = x * factor
        aimY = y * factor
        players.values.minByOrNull { it.slot }?.let(::send)
    }

    fun peripherals(): List<Peripheral> = input.inputDeviceIds.toList().mapNotNull { id ->
        val device = input.getInputDevice(id) ?: return@mapNotNull null
        val kind = when {
            isController(device) -> Peripheral.Kind.Controller
            device.isVirtual || !device.isExternal -> null
            device.supportsSource(InputDevice.SOURCE_MOUSE) -> Peripheral.Kind.Mouse
            device.keyboardType == InputDevice.KEYBOARD_TYPE_ALPHABETIC -> Peripheral.Kind.Keyboard
            else -> null
        } ?: return@mapNotNull null
        val battery = device.batteryState.takeIf { it.isPresent }?.capacity?.takeIf { it in 0f..1f }
        val player = players[id]
        Peripheral(id, device.name, kind, player?.slot?.plus(1), battery?.let { (it * 100).roundToInt() }, player?.motor != null)
    }.plus(
        players.filterKeys { it < 0 && it != TOUCH }.map { (id, player) ->
            Peripheral(id, player.label, Peripheral.Kind.Controller, player.slot + 1, null, player.motor != null)
        },
    ).sortedWith(compareBy({ it.kind }, { it.player }))

    fun removeTouch() = remove(TOUCH)

    fun release() = players.values.forEach {
        it.state.release()
        send(it)
    }

    private fun add(id: Int, vendor: Int, product: Int, name: String, state: PadState, motor: Motor?): Player? {
        val slot = (0 until SLOTS).firstOrNull { free -> players.values.none { it.slot == free } } ?: return null
        val player = if (actsAsXbox) {
            Player(slot, XBOX_VENDOR, XBOX_PRODUCT, XBOX_NAME, state, motor, vendor to product, name)
        } else {
            Player(slot, vendor, product, name, state, motor, vendor to product, name)
        }
        players[id] = player
        send(player)
        return player
    }

    private fun remove(id: Int) {
        val player = players.remove(id) ?: return
        sink.gone(player.slot)
        onLeave(player.slot)
    }

    private fun send(player: Player) {
        if (player.state.asksForMenu) {
            player.state.release()
            onMenu()
        }
        val state = player.state
        val axes = Pad.tune(state.axes, settings.stickSpeed, settings.deadZone)
        val isDrawn = players[TOUCH] === player
        val buttons = if (isDrawn) state.buttons else Pad.translate(state.buttons, axes, settings.buttons)
        if (players.values.minOf { it.slot } == player.slot) {
            axes[Pad.RIGHT_X] = PadState.toShort(axes[Pad.RIGHT_X] / FULL + aimX)
            axes[Pad.RIGHT_Y] = PadState.toShort(axes[Pad.RIGHT_Y] / FULL + aimY)
        }
        sink.send(player.slot, player.vendor, player.product, VERSION, buttons, axes, player.name)
    }

    companion object {
        private const val XBOX_VENDOR = 0x045E
        private const val XBOX_PRODUCT = 0x028E
        private const val XBOX_NAME = "Xbox 360 Controller"
        private const val VERSION = 0x0110
        private const val FULL = Short.MAX_VALUE.toFloat()
        private const val IGNORED = 0.12f
        private val TRIGGERS = listOf(
            MotionEvent.AXIS_LTRIGGER,
            MotionEvent.AXIS_RTRIGGER,
            MotionEvent.AXIS_BRAKE,
            MotionEvent.AXIS_GAS,
        )

        fun isController(device: InputDevice): Boolean = !device.isVirtual &&
            (device.supportsSource(InputDevice.SOURCE_GAMEPAD) || device.supportsSource(InputDevice.SOURCE_JOYSTICK))
    }
}
