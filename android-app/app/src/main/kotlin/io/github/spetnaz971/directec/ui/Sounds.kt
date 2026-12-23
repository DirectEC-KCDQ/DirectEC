// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.
package io.github.spetnaz971.directec.ui

import android.content.Context
import android.media.AudioAttributes
import android.media.SoundPool
import android.view.InputDevice
import android.view.KeyEvent
import io.github.spetnaz971.directec.R
import io.github.spetnaz971.directec.data.Options

/** Sounds of the menus, made by `tools/brand/interface_sounds.py`. */
enum class Sound(val resource: Int) {
    Move(R.raw.sound_move),
    Press(R.raw.sound_press),
    Alert(R.raw.sound_alert),
    Done(R.raw.sound_done),
}

private val directions = setOf(
    KeyEvent.KEYCODE_DPAD_UP, KeyEvent.KEYCODE_DPAD_DOWN, KeyEvent.KEYCODE_DPAD_LEFT, KeyEvent.KEYCODE_DPAD_RIGHT,
)

/** Only plays what the player left on. Nothing is loaded before the first sound. */
class Sounds(private val context: Context, private val options: () -> Options) {
    private val loaded = mutableSetOf<Int>()

    /** Those asked before they were loaded. */
    private val waiting = mutableSetOf<Int>()
    private val made = lazy {
        val attributes = AudioAttributes.Builder()
            .setUsage(AudioAttributes.USAGE_ASSISTANCE_SONIFICATION)
            .setContentType(AudioAttributes.CONTENT_TYPE_SONIFICATION)
            .build()
        SoundPool.Builder().setMaxStreams(3).setAudioAttributes(attributes).build().apply {
            setOnLoadCompleteListener { pool, id, status ->
                if (status == 0) loaded += id
                if (waiting.remove(id) && status == 0) pool.play(id, 1f, 1f, 1, 0, 1f)
            }
        }
    }
    private val pool by made
    private val identifiers by lazy { Sound.entries.associateWith { pool.load(context, it.resource, 1) } }

    fun play(sound: Sound) {
        val isOn = options().run {
            when (sound) {
                Sound.Move, Sound.Alert -> playsSounds
                Sound.Press -> playsPadSounds
                Sound.Done -> playsDownloadSound
            }
        }
        if (!isOn) return
        val id = identifiers.getValue(sound)
        if (id in loaded) pool.play(id, 1f, 1f, 1, 0, 1f) else waiting += id
    }

    /** The sound of a key of a controller, null for the others. */
    fun soundOf(event: KeyEvent): Sound? {
        val isPad = event.isFromSource(InputDevice.SOURCE_GAMEPAD) || event.isFromSource(InputDevice.SOURCE_JOYSTICK)
        return when {
            event.action != KeyEvent.ACTION_DOWN || event.repeatCount > 0 -> null
            KeyEvent.isGamepadButton(event.keyCode) -> Sound.Press
            isPad && event.keyCode in directions -> Sound.Move
            else -> null
        }
    }

    fun release() {
        if (made.isInitialized()) pool.release()
    }
}
