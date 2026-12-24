// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.
package io.github.spetnaz971.directec.session

import android.hardware.usb.UsbConstants
import android.hardware.usb.UsbDevice
import android.hardware.usb.UsbEndpoint
import android.hardware.usb.UsbInterface

class PadReport(val buttons: Int, val axes: ShortArray) {
    fun isSameAs(other: PadReport?): Boolean = other != null && buttons == other.buttons && axes.contentEquals(other.axes)
}

class XboxLink private constructor(val place: UsbInterface, val input: UsbEndpoint, val output: UsbEndpoint) {
    companion object {
        private const val SUBCLASS = 0x5D
        private const val PROTOCOL = 0x01

        fun of(device: UsbDevice): XboxLink? {
            val places = (0 until device.interfaceCount).map(device::getInterface)
            val place = places.find {
                it.interfaceClass == UsbConstants.USB_CLASS_VENDOR_SPEC && it.interfaceSubclass == SUBCLASS && it.interfaceProtocol == PROTOCOL
            } ?: return null
            val ends = (0 until place.endpointCount).map(place::getEndpoint).filter { it.type == UsbConstants.USB_ENDPOINT_XFER_INT }
            val input = ends.find { it.direction == UsbConstants.USB_DIR_IN } ?: return null
            val output = ends.find { it.direction == UsbConstants.USB_DIR_OUT } ?: return null
            return XboxLink(place, input, output)
        }
    }
}

object XboxPad {
    private const val SHORTEST = 14
    private const val BUTTONS = 2
    private const val TRIGGERS = 4
    private const val STICKS = 6
    private const val FULL_TRIGGER = 255

    private val order = listOf(
        Pad.UP, Pad.DOWN, Pad.LEFT, Pad.RIGHT, Pad.START, Pad.BACK, Pad.LEFT_STICK, Pad.RIGHT_STICK,
        Pad.LEFT_SHOULDER, Pad.RIGHT_SHOULDER, Pad.GUIDE, 0, Pad.A, Pad.B, Pad.X, Pad.Y,
    )

    fun read(bytes: ByteArray, length: Int): PadReport? {
        if (length < SHORTEST || bytes[0].toInt() != 0) return null
        val at = { index: Int -> bytes[index].toInt() and 0xFF }
        val word = { index: Int -> at(index) or (at(index + 1) shl 8) }
        val held = word(BUTTONS)
        val buttons = order.foldIndexed(0) { bit, all, button -> if (held shr bit and 1 != 0) all or button else all }
        val axes = ShortArray(Pad.AXES)
        axes[Pad.LEFT_X] = word(STICKS).toShort()
        axes[Pad.RIGHT_X] = word(STICKS + 4).toShort()
        axes[Pad.LEFT_Y] = word(STICKS + 2).inv().toShort()
        axes[Pad.RIGHT_Y] = word(STICKS + 6).inv().toShort()
        axes[Pad.LEFT_TRIGGER] = (at(TRIGGERS) * Short.MAX_VALUE / FULL_TRIGGER).toShort()
        axes[Pad.RIGHT_TRIGGER] = (at(TRIGGERS + 1) * Short.MAX_VALUE / FULL_TRIGGER).toShort()
        return PadReport(buttons, axes)
    }

    fun rumble(rumble: Rumble): ByteArray = byteArrayOf(0, 8, 0, rumble.low.toByte(), rumble.high.toByte(), 0, 0, 0)
}

class Reports {
    private val waiting = ArrayDeque<PadReport>()

    @Synchronized
    fun add(report: PadReport): Boolean {
        val wasEmpty = waiting.isEmpty()
        if (waiting.lastOrNull()?.buttons == report.buttons) waiting.removeLast()
        waiting.addLast(report)
        return wasEmpty
    }

    @Synchronized
    fun take(): List<PadReport> = waiting.toList().also { waiting.clear() }
}
