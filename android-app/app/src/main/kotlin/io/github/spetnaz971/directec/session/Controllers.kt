// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.
package io.github.spetnaz971.directec.session

import android.hardware.input.InputManager
import android.os.CombinedVibration
import android.os.VibrationEffect
import android.view.InputDevice
import android.view.KeyEvent
import android.view.MotionEvent
import io.github.spetnaz971.directec.core.NativeCore

private const val SLOTS = 8
private const val TOUCH = Int.MIN_VALUE

/** Gives the controllers of the phone to the game. Belongs to the main thread. */
class Controllers(
    private val input: InputManager,
    private val actsAsXbox: Boolean,
    private val onCountChange: (Int) -> Unit,
    private val onMenu: () -> Unit,
) : InputManager.InputDeviceListener {
    private class Player(val slot: Int, val vendor: Int, val product: Int, val name: String, val state: PadState)

    private val players = mutableMapOf<Int, Player>()

    private val physicalCount: Int get() = players.keys.count { it != TOUCH }

    /** To be called once the session exists. */
    fun start() {
        input.registerInputDeviceListener(this, null)
        input.inputDeviceIds.forEach(::onInputDeviceAdded)
        onCountChange(physicalCount)
    }

    fun stop() {
        input.unregisterInputDeviceListener(this)
        players.clear()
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
        add(deviceId, device.vendorId, device.productId, device.name, state)
        onCountChange(physicalCount)
    }

    override fun onInputDeviceRemoved(deviceId: Int) {
        remove(deviceId)
        onCountChange(physicalCount)
    }

    override fun onInputDeviceChanged(deviceId: Int) = Unit

    /** Returns false if the event is not from a controller. */
    fun key(event: KeyEvent): Boolean {
        val player = players[event.deviceId] ?: return false
        if (!player.state.key(event.keyCode, event.action == KeyEvent.ACTION_DOWN)) return false
        // Keys repeat while held, buttons do not.
        if (event.repeatCount == 0) send(player)
        return true
    }

    fun motion(event: MotionEvent): Boolean {
        if (!event.isFromSource(InputDevice.SOURCE_JOYSTICK)) return false
        val player = players[event.deviceId] ?: return false
        player.state.motion(event::getAxisValue)
        send(player)
        return true
    }

    /** The controller drawn on the screen is one more player, or the first one. */
    fun touch(buttons: Int, axes: ShortArray) {
        val player = players[TOUCH] ?: add(TOUCH, XBOX_VENDOR, XBOX_PRODUCT, XBOX_NAME, PadState()) ?: return
        NativeCore.gamepad(player.slot, player.vendor, player.product, VERSION, buttons, axes, player.name)
    }

    fun removeTouch() = remove(TOUCH)

    /** Nothing stays pressed while the player is elsewhere. */
    fun release() = players.values.forEach {
        it.state.release()
        send(it)
    }

    /** Strengths go from 0 to 65535. */
    fun rumble(slot: Int, low: Int, high: Int, milliseconds: Long) {
        val id = players.entries.find { it.value.slot == slot }?.key ?: return
        val manager = input.getInputDevice(id)?.vibratorManager ?: return
        // The first motor is the heavy one.
        val motors = manager.vibratorIds.toList()
        val strengths = if (motors.size == 1) listOf(maxOf(low, high)) else listOf(low, high)
        val vibration = CombinedVibration.startParallel()
        var isSilent = true
        for ((motor, strength) in motors.zip(strengths)) {
            val amplitude = strength.coerceIn(0, 0xFFFF) shr 8
            if (amplitude == 0 || milliseconds <= 0) continue
            vibration.addVibrator(motor, VibrationEffect.createOneShot(milliseconds, amplitude))
            isSilent = false
        }
        if (isSilent) manager.cancel() else manager.vibrate(vibration.combine())
    }

    private fun add(id: Int, vendor: Int, product: Int, name: String, state: PadState): Player? {
        val slot = (0 until SLOTS).firstOrNull { free -> players.values.none { it.slot == free } } ?: return null
        val player = if (actsAsXbox) {
            Player(slot, XBOX_VENDOR, XBOX_PRODUCT, XBOX_NAME, state)
        } else {
            Player(slot, vendor, product, name, state)
        }
        players[id] = player
        send(player)
        return player
    }

    private fun remove(id: Int) {
        val player = players.remove(id) ?: return
        NativeCore.gamepadGone(player.slot)
    }

    private fun send(player: Player) {
        if (player.state.asksForMenu) {
            player.state.release()
            onMenu()
        }
        val state = player.state
        NativeCore.gamepad(
            player.slot, player.vendor, player.product, VERSION, state.buttons, state.axes, player.name,
        )
    }

    companion object {
        private const val XBOX_VENDOR = 0x045E
        private const val XBOX_PRODUCT = 0x028E
        private const val XBOX_NAME = "Xbox 360 Controller"
        private const val VERSION = 0x0110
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
