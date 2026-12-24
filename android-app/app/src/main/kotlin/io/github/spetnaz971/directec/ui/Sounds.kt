// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.
package io.github.spetnaz971.directec.ui

import android.content.Context
import android.media.AudioAttributes
import android.media.SoundPool
import android.view.KeyEvent
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.staticCompositionLocalOf
import androidx.compose.ui.Modifier
import androidx.compose.ui.input.key.onPreviewKeyEvent
import androidx.compose.ui.input.pointer.PointerEventPass
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.platform.LocalSoundEffect
import androidx.compose.ui.platform.SoundEffect
import io.github.spetnaz971.directec.R
import io.github.spetnaz971.directec.data.Options
import io.github.spetnaz971.directec.data.Timbre

enum class Sound(private val crystal: Int, private val crossed: Int, val isKey: Boolean = false) {
    Move(R.raw.sound_crystal_move, R.raw.sound_crossed_move, isKey = true),
    Touch(R.raw.sound_crystal_touch, R.raw.sound_crossed_touch, isKey = true),
    Press(R.raw.sound_crystal_press, R.raw.sound_crossed_press, isKey = true),
    Back(R.raw.sound_crystal_back, R.raw.sound_crossed_back, isKey = true),
    Alert(R.raw.sound_crystal_alert, R.raw.sound_crossed_alert),
    Done(R.raw.sound_crystal_done, R.raw.sound_crossed_done),
    ;

    fun resource(timbre: Timbre): Int = when (timbre) {
        Timbre.Crystal -> crystal
        Timbre.Crossed -> crossed
    }
}

private val moves = setOf(
    KeyEvent.KEYCODE_DPAD_UP, KeyEvent.KEYCODE_DPAD_DOWN, KeyEvent.KEYCODE_DPAD_LEFT, KeyEvent.KEYCODE_DPAD_RIGHT, KeyEvent.KEYCODE_TAB,
)

internal val soundAttributes: AudioAttributes = AudioAttributes.Builder()
    .setUsage(AudioAttributes.USAGE_GAME)
    .setContentType(AudioAttributes.CONTENT_TYPE_SONIFICATION)
    .build()

class Sounds(private val context: Context, private val options: () -> Options) : SoundEffect {
    private val loaded = mutableSetOf<Int>()

    private var isByPad = false

    private val waiting = mutableSetOf<Int>()
    private val made = lazy {
        SoundPool.Builder().setMaxStreams(3).setAudioAttributes(soundAttributes).build().apply {
            setOnLoadCompleteListener { pool, id, status ->
                if (status == 0) loaded += id
                if (waiting.remove(id) && status == 0) pool.play(id, 1f, 1f, 1, 0, 1f)
            }
        }
    }
    private val pool by made
    private val identifiers = mutableMapOf<Timbre, Map<Sound, Int>>()

    private fun identifiersOf(timbre: Timbre) =
        identifiers.getOrPut(timbre) { Sound.entries.associateWith { pool.load(context, it.resource(timbre), 1) } }

    fun prepare(timbre: Timbre = options().timbre) {
        identifiersOf(timbre)
    }

    fun sample() = sound(Sound.Press, isAwaited = true)

    override fun playClickSound() {
        if (!isByPad) play(Sound.Touch)
    }

    fun play(sound: Sound) {
        val isOn = options().run {
            when (sound) {
                Sound.Move, Sound.Touch, Sound.Alert -> playsSounds
                Sound.Press -> playsPadSounds
                Sound.Back -> if (isByPad) playsPadSounds else playsSounds
                Sound.Done -> playsDownloadSound
            }
        }
        if (isOn) sound(sound, isAwaited = !sound.isKey)
    }

    private fun sound(sound: Sound, isAwaited: Boolean) {
        val id = identifiersOf(options().timbre).getValue(sound)
        when {
            id in loaded -> pool.play(id, 1f, 1f, 1, 0, 1f)
            isAwaited -> waiting += id
        }
    }

    fun touched() {
        isByPad = false
    }

    fun hear(event: KeyEvent): Sound? {
        isByPad = isOfPad(event)
        return soundOf(event)?.also(::play)
    }

    fun soundOf(event: KeyEvent): Sound? = when {
        event.action != KeyEvent.ACTION_DOWN || event.repeatCount > 0 -> null
        event.keyCode == KeyEvent.KEYCODE_BUTTON_B || event.keyCode == KeyEvent.KEYCODE_ESCAPE -> Sound.Back
        KeyEvent.isGamepadButton(event.keyCode) -> Sound.Press
        event.keyCode in moves -> Sound.Move
        else -> null
    }

    fun release() {
        if (made.isInitialized()) pool.release()
    }
}

val LocalSounds = staticCompositionLocalOf<Sounds?> { null }

@Composable
fun Heard(sounds: Sounds?, content: @Composable () -> Unit) {
    if (sounds == null) return content()
    CompositionLocalProvider(LocalSounds provides sounds, LocalSoundEffect provides sounds, content = content)
}

fun Modifier.listened(sounds: Sounds?): Modifier {
    if (sounds == null) return this
    return onPreviewKeyEvent {
        sounds.hear(it.nativeKeyEvent)
        false
    }.pointerInput(sounds) {
        awaitPointerEventScope {
            while (true) {
                awaitPointerEvent(PointerEventPass.Initial)
                sounds.touched()
            }
        }
    }
}
