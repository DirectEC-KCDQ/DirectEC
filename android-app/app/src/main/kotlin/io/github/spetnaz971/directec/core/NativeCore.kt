// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.
package io.github.spetnaz971.directec.core

import android.view.Surface

/** The Rust library. Its functions are documented in `jni_exports.rs`. */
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

    /** Highest frame rate of the running game, 0 for none. */
    external fun limitFrameRate(limit: Int, refresh: Int)

    /**
     * [images] are displayed for each one of the running game, and [sharpness] is that of
     * those enlarged to the screen, in percent, or -1 to leave their size.
     */
    external fun finishImages(images: Int, sharpness: Int)

    /** DirectEC Cores let the phone rest while the side bar is open. */
    external fun showMenu(isShown: Boolean)

    /** Starts the game without waiting for its shaders. */
    external fun skipShaders()

    /** The one of Windows, over the game. Empty, or what went wrong. */
    external fun openTaskManager(): String

    external fun attachWindow(surface: Surface, width: Int, height: Int): String

    external fun resizeWindow(width: Int, height: Int)

    external fun detachWindow()

    external fun smoothness(): String

    external fun log(after: Long, limit: Int): String

    external fun pointerMotion(x: Float, y: Float, time: Long)

    /** Movement of a mouse held by the game. */
    external fun pointerDelta(dx: Float, dy: Float, time: Long)

    external fun pointerButton(button: Int, isPressed: Boolean, time: Long)

    external fun pointerScroll(dx: Float, dy: Float, time: Long)

    external fun key(code: Int, isPressed: Boolean, time: Long)

    /** Text of the on-screen keyboard. */
    external fun commitText(text: String)

    /** What programs paste from now on. */
    external fun setClipboard(text: String)

    external fun releaseKeys(time: Long)

    external fun touch(action: Int, finger: Int, x: Float, y: Float, time: Long)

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
