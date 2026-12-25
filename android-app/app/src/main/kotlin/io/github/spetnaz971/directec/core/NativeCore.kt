// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.
package io.github.spetnaz971.directec.core

import android.view.Surface

object NativeCore {
    init {
        System.loadLibrary("directec")
    }

    external fun init(files: String, nativeLibs: String): String

    external fun call(method: String, request: String): String

    external fun startSession(
        request: String,
        surface: Surface,
        width: Int,
        height: Int,
        refreshMilliHertz: Int,
        phone: String,
    ): String

    external fun nextEvent(timeoutMs: Int): String

    external fun cancelSession()

    external fun closeSession()

    external fun limitFrameRate(limit: Int, refresh: Int)

    external fun finishImages(images: Int, flow: Int)

    external fun chooseUpscaler(model: String)

    external fun upscaler(): String

    external fun hasNpu(): Boolean

    external fun showMenu(isShown: Boolean)

    external fun prepareGame(request: String, phone: String): String

    external fun preparation(): String

    external fun stopPreparing()

    external fun skipShaders()

    external fun keepSaves(ofCloud: Boolean)

    external fun openTaskManager(): String

    external fun attachWindow(surface: Surface, width: Int, height: Int): String

    external fun resizeWindow(width: Int, height: Int)

    external fun detachWindow()

    external fun smoothness(): String

    external fun log(after: Long, limit: Int): String

    external fun pointerMotion(x: Float, y: Float, time: Long)

    external fun pointerDelta(dx: Float, dy: Float, time: Long)

    external fun pointerButton(button: Int, isPressed: Boolean, time: Long)

    external fun pointerScroll(dx: Float, dy: Float, time: Long)

    external fun key(code: Int, isPressed: Boolean, time: Long)

    external fun commitText(text: String)

    external fun setClipboard(text: String)

    external fun releaseKeys(time: Long)

    external fun touch(action: Int, finger: Int, x: Float, y: Float, time: Long)

    external fun tellTouch(action: Int, finger: Int, x: Int, y: Int, time: Long)

    external fun tellKey(code: Int, isPressed: Boolean, time: Long)

    external fun gamepad(
        slot: Int,
        vendor: Int,
        product: Int,
        version: Int,
        buttons: Int,
        axes: ShortArray,
        name: String,
    )

    external fun gamepadGone(slot: Int)
}
