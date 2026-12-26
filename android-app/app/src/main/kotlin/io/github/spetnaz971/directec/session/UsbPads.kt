// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.
package io.github.spetnaz971.directec.session

import android.app.PendingIntent
import android.content.BroadcastReceiver
import android.content.ComponentName
import android.content.Context
import android.content.Intent
import android.content.IntentFilter
import android.content.pm.PackageManager
import android.hardware.usb.UsbDevice
import android.hardware.usb.UsbDeviceConnection
import android.hardware.usb.UsbManager
import android.os.Handler
import android.os.Looper
import android.os.SystemClock
import android.view.InputDevice
import androidx.activity.ComponentActivity
import androidx.core.content.ContextCompat
import androidx.lifecycle.Lifecycle
import androidx.lifecycle.lifecycleScope
import java.util.concurrent.Executors
import java.util.concurrent.ScheduledFuture
import java.util.concurrent.TimeUnit
import kotlin.concurrent.thread
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext

private const val PATIENCE_MS = 100

private const val GRACE_MS = 1_000L

internal class XboxMotor(private val write: (ByteArray) -> Unit) : Motor {
    private val hand = Executors.newSingleThreadScheduledExecutor()
    private var end: ScheduledFuture<*>? = null

    override fun vibrate(rumble: Rumble, milliseconds: Long) {
        end?.cancel(false)
        hand.execute { write(XboxPad.rumble(rumble)) }
        end = hand.schedule({ write(XboxPad.rumble(SILENCE)) }, milliseconds, TimeUnit.MILLISECONDS)
    }

    override fun stop() {
        end?.cancel(false)
        hand.execute { write(XboxPad.rumble(SILENCE)) }
    }

    fun close() {
        stop()
        hand.shutdown()
        hand.awaitTermination(1, TimeUnit.SECONDS)
    }

    private companion object {
        val SILENCE = Rumble(0, 0)
    }
}

class UsbPads(
    private val context: Context,
    private val controllers: Controllers,
    private val listener: PadListener,
) {
    private inner class Held(val device: UsbDevice, private val connection: UsbDeviceConnection, private val link: XboxLink) {
        val id = -device.deviceId
        val motor = XboxMotor { connection.bulkTransfer(link.output, it, it.size, PATIENCE_MS) }
        val keys = PadKeys(listener, main) { buttons, axes -> controllers.report(id, buttons, axes) }

        @Volatile
        private var isOpen = true
        private val reports = Reports()
        private val reader = thread(name = "controller") { read() }

        private fun read() {
            val bytes = ByteArray(link.input.maxPacketSize)
            var last: PadReport? = null
            while (isOpen) {
                val start = SystemClock.elapsedRealtime()
                val length = connection.bulkTransfer(link.input, bytes, bytes.size, PATIENCE_MS)
                if (length < 0) {
                    if (SystemClock.elapsedRealtime() - start < PATIENCE_MS / 2) SystemClock.sleep(PATIENCE_MS.toLong())
                    continue
                }
                val report = XboxPad.read(bytes, length) ?: continue
                if (report.isSameAs(last)) continue
                last = report
                if (reports.add(report)) main.post { if (isOpen) reports.take().forEach(keys::follow) }
            }
        }

        fun close() {
            isOpen = false
            keys.stop()
            thread {
                motor.close()
                reader.join()
                connection.releaseInterface(link.place)
                connection.close()
            }
        }
    }

    private val usb = context.getSystemService(UsbManager::class.java)
    private val main = Handler(Looper.getMainLooper())
    private val held = mutableMapOf<String, Held>()

    private val asked = mutableSetOf<String>()

    private var pending: UsbDevice? = null
    private var isActive = false

    var isWanted = false
        set(value) {
            field = value
            if (value) look() else letGo()
        }

    private val receiver = object : BroadcastReceiver() {
        override fun onReceive(context: Context, intent: Intent) {
            for ((name, pad) in held.filterKeys { it !in usb.deviceList }) {
                held -= name
                pad.close()
                controllers.leave(pad.id)
            }
            if (intent.action == ANSWER) pending?.let { device ->
                pending = null
                if (device.deviceName in usb.deviceList) offer(usb.hasPermission(device))
            }
            asked.retainAll(usb.deviceList.keys)
            look()
        }
    }

    fun start() {
        if (isActive) return
        isActive = true
        val filter = IntentFilter(ANSWER).apply { addAction(UsbManager.ACTION_USB_DEVICE_DETACHED) }
        ContextCompat.registerReceiver(context, receiver, filter, ContextCompat.RECEIVER_NOT_EXPORTED)
        look()
    }

    fun stop() {
        if (!isActive) return
        isActive = false
        context.unregisterReceiver(receiver)
        letGo()
    }

    private fun letGo() {
        for (pad in held.values) {
            pad.close()
            controllers.leave(pad.id)
        }
        held.clear()
    }

    fun look() {
        if (!isActive || !isWanted) return
        for ((device, link) in silent()) {
            if (usb.hasPermission(device)) take(device, link) else if (asked.add(device.deviceName)) main.postDelayed({ ask(device) }, GRACE_MS)
        }
    }

    val canAsk: Boolean get() = isActive && silent().any { (device) -> !usb.hasPermission(device) }

    fun askAgain() {
        for ((device) in silent()) ask(device)
    }

    private fun silent(): List<Pair<UsbDevice, XboxLink>> = usb.deviceList.values
        .filter { it.deviceName !in held && !controllers.vibrates(it.vendorId, it.productId) }
        .mapNotNull { device -> XboxLink.of(device)?.let { device to it } }

    private fun ask(device: UsbDevice) {
        if (!isActive || !isWanted || device.deviceName !in usb.deviceList) return
        if (usb.hasPermission(device)) return look()
        asked += device.deviceName
        pending = device
        offer(true)
        usb.requestPermission(device, PendingIntent.getBroadcast(context, 0, answer(context), PendingIntent.FLAG_IMMUTABLE))
    }

    private fun offer(isOffered: Boolean) {
        val state = if (isOffered) PackageManager.COMPONENT_ENABLED_STATE_ENABLED else PackageManager.COMPONENT_ENABLED_STATE_DEFAULT
        context.packageManager.setComponentEnabledSetting(ComponentName(context, PadActivity::class.java), state, PackageManager.DONT_KILL_APP)
    }

    private fun take(device: UsbDevice, link: XboxLink) {
        val connection = usb.openDevice(device) ?: return
        if (!connection.claimInterface(link.place, true)) {
            connection.close()
            return
        }
        val pad = Held(device, connection, link)
        held[device.deviceName] = pad
        controllers.replace(pad.id, device.vendorId, device.productId, device.productName ?: device.deviceName, pad.motor)
    }

    companion object {
        private const val GIVEN_BACK_MS = 1_500L

        private const val ANSWER = "io.github.spetnaz971.directec.CONTROLLER"

        fun answer(context: Context): Intent = Intent(ANSWER).setPackage(context.packageName)

        fun ComponentActivity.giveControllersBack() = lifecycleScope.launch {
            delay(GIVEN_BACK_MS)
            if (!lifecycle.currentState.isAtLeast(Lifecycle.State.STARTED)) return@launch
            withContext(Dispatchers.IO) { if (!SessionService.isRunning(applicationContext)) revive(applicationContext) }
        }.let {}

        fun revive(context: Context) {
            val usb = context.getSystemService(UsbManager::class.java) ?: return
            val known = InputDevice.getDeviceIds().toList().mapNotNull(InputDevice::getDevice).map { it.vendorId to it.productId }
            for (device in usb.deviceList.values) {
                val link = XboxLink.of(device) ?: continue
                if (device.vendorId to device.productId in known || !usb.hasPermission(device)) continue
                val connection = usb.openDevice(device) ?: continue
                if (connection.claimInterface(link.place, true)) connection.releaseInterface(link.place)
                connection.close()
            }
        }
    }
}
