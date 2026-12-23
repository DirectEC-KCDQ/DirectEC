// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.
package io.github.spetnaz971.directec.session

import android.view.KeyEvent

private const val SHIFT = 42

/** Position of the letters on a keyboard, from A to Z, in `linux/input-event-codes.h`. */
private val LETTERS = intArrayOf(
    30, 48, 46, 32, 18, 33, 34, 35, 23, 36, 37, 38, 50,
    49, 24, 25, 16, 19, 31, 20, 22, 47, 17, 45, 21, 44,
)

/**
 * Key to press for events without a physical key: those of the on-screen
 * keyboard. Null if there is none.
 */
fun codeOf(keyCode: Int): Int? = when (keyCode) {
    in KeyEvent.KEYCODE_A..KeyEvent.KEYCODE_Z -> LETTERS[keyCode - KeyEvent.KEYCODE_A]
    KeyEvent.KEYCODE_0 -> 11
    in KeyEvent.KEYCODE_1..KeyEvent.KEYCODE_9 -> keyCode - KeyEvent.KEYCODE_1 + 2
    in KeyEvent.KEYCODE_F1..KeyEvent.KEYCODE_F10 -> keyCode - KeyEvent.KEYCODE_F1 + 59
    KeyEvent.KEYCODE_F11 -> 87
    KeyEvent.KEYCODE_F12 -> 88
    KeyEvent.KEYCODE_ESCAPE -> 1
    KeyEvent.KEYCODE_MINUS -> 12
    KeyEvent.KEYCODE_EQUALS -> 13
    KeyEvent.KEYCODE_DEL -> 14
    KeyEvent.KEYCODE_TAB -> 15
    KeyEvent.KEYCODE_LEFT_BRACKET -> 26
    KeyEvent.KEYCODE_RIGHT_BRACKET -> 27
    KeyEvent.KEYCODE_ENTER, KeyEvent.KEYCODE_DPAD_CENTER -> 28
    KeyEvent.KEYCODE_CTRL_LEFT -> 29
    KeyEvent.KEYCODE_SEMICOLON -> 39
    KeyEvent.KEYCODE_APOSTROPHE -> 40
    KeyEvent.KEYCODE_GRAVE -> 41
    KeyEvent.KEYCODE_SHIFT_LEFT -> SHIFT
    KeyEvent.KEYCODE_BACKSLASH -> 43
    KeyEvent.KEYCODE_COMMA -> 51
    KeyEvent.KEYCODE_PERIOD -> 52
    KeyEvent.KEYCODE_SLASH -> 53
    KeyEvent.KEYCODE_SHIFT_RIGHT -> 54
    KeyEvent.KEYCODE_ALT_LEFT -> 56
    KeyEvent.KEYCODE_SPACE -> 57
    KeyEvent.KEYCODE_CTRL_RIGHT -> 97
    KeyEvent.KEYCODE_ALT_RIGHT -> 100
    KeyEvent.KEYCODE_MOVE_HOME -> 102
    KeyEvent.KEYCODE_DPAD_UP -> 103
    KeyEvent.KEYCODE_PAGE_UP -> 104
    KeyEvent.KEYCODE_DPAD_LEFT -> 105
    KeyEvent.KEYCODE_DPAD_RIGHT -> 106
    KeyEvent.KEYCODE_MOVE_END -> 107
    KeyEvent.KEYCODE_DPAD_DOWN -> 108
    KeyEvent.KEYCODE_PAGE_DOWN -> 109
    KeyEvent.KEYCODE_INSERT -> 110
    KeyEvent.KEYCODE_FORWARD_DEL -> 111
    else -> null
}

/** Keys Android keeps for itself. */
fun belongsToPhone(keyCode: Int): Boolean = when (keyCode) {
    KeyEvent.KEYCODE_BACK,
    KeyEvent.KEYCODE_HOME,
    KeyEvent.KEYCODE_APP_SWITCH,
    KeyEvent.KEYCODE_VOLUME_UP,
    KeyEvent.KEYCODE_VOLUME_DOWN,
    KeyEvent.KEYCODE_VOLUME_MUTE,
    KeyEvent.KEYCODE_POWER,
    KeyEvent.KEYCODE_CAMERA,
    -> true
    else -> false
}
