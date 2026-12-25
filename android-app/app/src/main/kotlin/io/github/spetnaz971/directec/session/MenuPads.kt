// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.
package io.github.spetnaz971.directec.session

import android.hardware.input.InputManager
import android.os.SystemClock
import android.view.InputDevice
import android.view.KeyEvent
import android.view.View
import androidx.activity.ComponentActivity

fun ComponentActivity.press(view: View, keyCode: Int, isDown: Boolean, repeat: Int) {
    if (keyCode == KeyEvent.KEYCODE_BACK) {
        if (!isDown) onBackPressedDispatcher.onBackPressed()
        return
    }
    if (isDown && view.isInTouchMode) {
        view.requestFocusFromTouch()
        return
    }
    val now = SystemClock.uptimeMillis()
    val action = if (isDown) KeyEvent.ACTION_DOWN else KeyEvent.ACTION_UP
    window.decorView.dispatchKeyEvent(KeyEvent(now, now, action, keyCode, repeat, 0, 0, 0, 0, InputDevice.SOURCE_GAMEPAD))
}

class MenuPads(private val activity: ComponentActivity, private val lean: (Float) -> Unit) {
    private object Nobody : PadSink {
        override fun send(slot: Int, vendor: Int, product: Int, version: Int, buttons: Int, axes: ShortArray, name: String) = Unit

        override fun gone(slot: Int) = Unit
    }

    private val listener = object : PadListener {
        override val use: PadListener.Use? get() = if (activity.hasWindowFocus()) PadListener.Use.Menu else null

        override fun answer(button: Int) = Unit

        override fun key(keyCode: Int, isDown: Boolean, repeat: Int) = activity.press(activity.window.decorView, keyCode, isDown, repeat)

        override fun lean(value: Float) = this@MenuPads.lean(value)
    }
    private val controllers =
        Controllers(activity.getSystemService(InputManager::class.java), actsAsXbox = false, {}, {}, {}, Nobody)
    private val usbPads = UsbPads(activity, controllers, listener, asks = false)

    fun start() {
        controllers.start()
        usbPads.start()
    }

    fun stop() {
        usbPads.stop(isKept = SessionService.isRunning(activity))
        controllers.stop()
    }
}
