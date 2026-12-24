// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.
package io.github.spetnaz971.directec.ui

import android.content.Context
import android.media.AudioAttributes
import android.media.SoundPool
import android.os.Handler
import android.os.Looper
import android.os.SystemClock
import android.view.KeyEvent
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.selection.toggleable
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.remember
import androidx.compose.runtime.staticCompositionLocalOf
import androidx.compose.ui.Modifier
import androidx.compose.ui.focus.onFocusChanged
import androidx.compose.ui.input.key.onPreviewKeyEvent
import androidx.compose.ui.input.pointer.PointerEventPass
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.platform.LocalSoundEffect
import androidx.compose.ui.platform.SoundEffect
import androidx.compose.ui.semantics.Role
import io.github.spetnaz971.directec.R
import io.github.spetnaz971.directec.data.Options
import io.github.spetnaz971.directec.data.Timbre

enum class Sound(
    private val prism: List<Int>,
    private val velvet: List<Int>,
    val isKey: Boolean = true,
) {
    Move(
        listOf(R.raw.sound_prism_move1, R.raw.sound_prism_move2, R.raw.sound_prism_move3, R.raw.sound_prism_move4),
        listOf(R.raw.sound_velvet_move1, R.raw.sound_velvet_move2, R.raw.sound_velvet_move3, R.raw.sound_velvet_move4),
    ),
    Touch(R.raw.sound_prism_touch, R.raw.sound_velvet_touch),
    Press(R.raw.sound_prism_press, R.raw.sound_velvet_press),
    Back(R.raw.sound_prism_back, R.raw.sound_velvet_back),
    TabLeft(R.raw.sound_prism_tab_left, R.raw.sound_velvet_tab_left),
    TabRight(R.raw.sound_prism_tab_right, R.raw.sound_velvet_tab_right),
    Open(R.raw.sound_prism_open, R.raw.sound_velvet_open, isKey = false),
    Close(R.raw.sound_prism_close, R.raw.sound_velvet_close),
    On(R.raw.sound_prism_on, R.raw.sound_velvet_on),
    Off(R.raw.sound_prism_off, R.raw.sound_velvet_off),
    Alert(R.raw.sound_prism_alert, R.raw.sound_velvet_alert, isKey = false),
    Done(R.raw.sound_prism_done, R.raw.sound_velvet_done, isKey = false),
    ;

    constructor(prism: Int, velvet: Int, isKey: Boolean = true) : this(listOf(prism), listOf(velvet), isKey)

    fun resources(timbre: Timbre): List<Int> = when (timbre) {
        Timbre.Prism -> prism
        Timbre.Velvet -> velvet
    }
}

private val moves = setOf(
    KeyEvent.KEYCODE_DPAD_UP, KeyEvent.KEYCODE_DPAD_DOWN, KeyEvent.KEYCODE_DPAD_LEFT, KeyEvent.KEYCODE_DPAD_RIGHT, KeyEvent.KEYCODE_TAB,
)

internal val soundAttributes: AudioAttributes = AudioAttributes.Builder()
    .setUsage(AudioAttributes.USAGE_GAME)
    .setContentType(AudioAttributes.CONTENT_TYPE_SONIFICATION)
    .build()

class Sounds(private val context: Context, private val place: Float = 0f, private val options: () -> Options) : SoundEffect {
    private val loaded = mutableSetOf<Int>()

    var isByPad = false

    private val waiting = mutableSetOf<Int>()
    private val made = lazy {
        SoundPool.Builder().setMaxStreams(STREAMS).setAudioAttributes(soundAttributes).build().apply {
            setOnLoadCompleteListener { pool, id, status ->
                if (status == 0) loaded += id
                if (waiting.remove(id) && status == 0) pool.play(id, 1f, 1f, 1, 0, 1f)
            }
        }
    }
    private val pool by made
    private val identifiers = mutableMapOf<Timbre, Map<Sound, List<Int>>>()

    private val last = mutableMapOf<Sound, Int>()
    private var movedAt = 0L
    private var hasAnswer = false
    private val after = Handler(Looper.getMainLooper())

    private var answering: Any? = null

    private fun identifiersOf(timbre: Timbre) = identifiers.getOrPut(timbre) {
        Sound.entries.associateWith { sound -> sound.resources(timbre).map { pool.load(context, it, 1) } }
    }

    fun prepare(timbre: Timbre = options().timbre) {
        identifiersOf(timbre)
    }

    fun sample() = sound(Sound.Press, isAwaited = true)

    override fun playClickSound() {
        if (isByPad) return
        hasAnswer = false
        after.post { if (!hasAnswer) play(Sound.Touch) }
    }

    fun answer(sound: Sound) {
        hasAnswer = true
        play(sound)
    }

    fun follow(who: Any, isFocused: Boolean) {
        if (isFocused) answering = who else if (answering == who) answering = null
    }

    fun play(sound: Sound, side: Float = 0f) {
        val isOn = options().run {
            when (sound) {
                Sound.Move, Sound.Touch, Sound.Alert -> playsSounds
                Sound.Press -> playsPadSounds
                Sound.Done -> playsDownloadSound
                else -> if (isByPad) playsPadSounds else playsSounds
            }
        }
        if (isOn) sound(sound, isAwaited = !sound.isKey, side)
    }

    private fun sound(sound: Sound, isAwaited: Boolean, side: Float = 0f) {
        val variants = identifiersOf(options().timbre).getValue(sound)
        val index = variants.indices.filter { variants.size == 1 || it != last[sound] }.random()
        last[sound] = index
        val id = variants[index]
        if (id !in loaded) {
            if (isAwaited) waiting += id
            return
        }
        val now = SystemClock.uptimeMillis()
        val level = if (sound == Sound.Move && now - movedAt < GESTURE_MS) LOWER else 1f
        if (sound == Sound.Move) movedAt = now
        val at = (place + side).coerceIn(-1f, 1f)
        pool.play(id, level * (1 - at).coerceAtMost(1f), level * (1 + at).coerceAtMost(1f), 1, 0, 1f)
    }

    fun touched() {
        isByPad = false
    }

    fun hear(event: KeyEvent): Sound? {
        isByPad = isOfPad(event)
        val sound = soundOf(event) ?: return null
        val side = when (event.keyCode) {
            KeyEvent.KEYCODE_DPAD_LEFT -> -ASIDE
            KeyEvent.KEYCODE_DPAD_RIGHT -> ASIDE
            else -> 0f
        }
        val isAnswered = answering != null && (event.keyCode == KeyEvent.KEYCODE_BUTTON_A || event.keyCode == KeyEvent.KEYCODE_DPAD_CENTER)
        if (!isAnswered) play(sound, side)
        return sound
    }

    fun soundOf(event: KeyEvent): Sound? = when {
        event.action != KeyEvent.ACTION_DOWN || event.repeatCount > 0 -> null
        event.keyCode == KeyEvent.KEYCODE_BUTTON_B || event.keyCode == KeyEvent.KEYCODE_ESCAPE -> Sound.Back
        event.keyCode == KeyEvent.KEYCODE_BUTTON_L1 || event.keyCode == KeyEvent.KEYCODE_BUTTON_R1 -> null
        KeyEvent.isGamepadButton(event.keyCode) -> Sound.Press
        event.keyCode == KeyEvent.KEYCODE_DPAD_CENTER && isOfPad(event) && event.flags and KeyEvent.FLAG_FALLBACK == 0 -> Sound.Press
        event.keyCode in moves -> Sound.Move
        else -> null
    }

    fun release() {
        if (made.isInitialized()) pool.release()
    }

    private companion object {
        const val STREAMS = 8

        const val GESTURE_MS = 130L
        const val LOWER = 0.68f
        const val ASIDE = 0.18f
    }
}

val LocalSounds = staticCompositionLocalOf<Sounds?> { null }

@Composable
fun Heard(sounds: Sounds?, content: @Composable () -> Unit) {
    if (sounds == null) return content()
    CompositionLocalProvider(LocalSounds provides sounds, LocalSoundEffect provides sounds, content = content)
}

@Composable
fun Modifier.answering(): Modifier {
    val sounds = LocalSounds.current ?: return this
    val who = remember { Any() }
    DisposableEffect(sounds) { onDispose { sounds.follow(who, false) } }
    return onFocusChanged { sounds.follow(who, it.isFocused) }
}

@Composable
fun Modifier.switched(
    isOn: Boolean,
    source: MutableInteractionSource,
    role: Role,
    isEnabled: Boolean = true,
    onChange: (Boolean) -> Unit,
): Modifier {
    val sounds = LocalSounds.current
    return answering().toggleable(isOn, source, null, isEnabled, role) {
        sounds?.answer(if (it) Sound.On else Sound.Off)
        onChange(it)
    }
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
