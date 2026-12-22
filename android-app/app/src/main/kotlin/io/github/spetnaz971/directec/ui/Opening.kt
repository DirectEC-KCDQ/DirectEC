// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.
package io.github.spetnaz971.directec.ui

import android.content.Context
import android.media.AudioAttributes
import android.media.AudioManager
import android.media.MediaPlayer
import android.view.Surface
import androidx.activity.compose.BackHandler
import androidx.activity.compose.LocalActivity
import androidx.compose.animation.core.Animatable
import androidx.compose.animation.core.tween
import androidx.compose.foundation.AndroidEmbeddedExternalSurface
import androidx.compose.foundation.background
import androidx.compose.foundation.focusable
import androidx.compose.foundation.gestures.detectTapGestures
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.requiredSize
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clipToBounds
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.input.key.onPreviewKeyEvent
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.res.colorResource
import androidx.core.view.WindowCompat
import io.github.spetnaz971.directec.R
import java.io.IOException
import kotlinx.coroutines.awaitCancellation
import kotlinx.coroutines.delay

/** A video that says when it starts to show something, and when it is over. */
typealias OpeningVideo = @Composable (isPortrait: Boolean, modifier: Modifier, onStart: () -> Unit, onEnd: () -> Unit) -> Unit

/** Both videos, whatever the way the phone is held. */
private const val LONG_SIDE = 2400f
private const val SHORT_SIDE = 1080f

/** A video that takes longer to start is not waited for. */
private const val PATIENCE_MS = 1_500L

/** The videos last 2.25 s. */
private const val LONGEST_MS = 3_500L
private const val LEAVING_MS = 280

/**
 * The official animation, over the application that gets ready behind it. It starts from the plain
 * wall the splash screen of Android already shows. A touch or a button skips it.
 */
@Composable
fun Opening(onEnd: () -> Unit, video: OpeningVideo = { isPortrait, modifier, onStart, onOver -> Film(isPortrait, modifier, onStart, onOver) }) {
    var hasStarted by remember { mutableStateOf(false) }
    var isLeaving by remember { mutableStateOf(false) }
    val end by rememberUpdatedState(onEnd)
    val shown = remember { Animatable(1f) }
    val focus = remember { FocusRequester() }
    val leave = { isLeaving = true }

    LaunchedEffect(Unit) { focus.requestFocus() }
    LaunchedEffect(hasStarted) {
        delay(if (hasStarted) LONGEST_MS else PATIENCE_MS)
        leave()
    }
    LaunchedEffect(isLeaving) {
        if (isLeaving) {
            shown.animateTo(0f, tween(LEAVING_MS))
            end()
        }
    }
    BackHandler(onBack = leave)
    DarkBarIcons()
    BoxWithConstraints(
        Modifier
            .fillMaxSize()
            .testTag("opening")
            .graphicsLayer {
                alpha = shown.value
                scaleX = 1.08f - 0.08f * shown.value
                scaleY = scaleX
            }
            .background(colorResource(R.color.opening_wall))
            .clipToBounds()
            .onPreviewKeyEvent {
                leave()
                true
            }
            .focusRequester(focus)
            .focusable()
            .pointerInput(Unit) { detectTapGestures(onPress = { leave() }) },
        Alignment.Center,
    ) {
        // Fills the screen: what is too much is left out on both sides.
        val isPortrait = maxHeight > maxWidth
        val ratio = if (isPortrait) SHORT_SIDE / LONG_SIDE else LONG_SIDE / SHORT_SIDE
        val width = maxOf(maxWidth, maxHeight * ratio)
        video(isPortrait, Modifier.requiredSize(width, width / ratio), { hasStarted = true }, leave)
    }
}

/** The wall is light, also at night. */
@Composable
private fun DarkBarIcons() {
    val window = LocalActivity.current?.window ?: return
    DisposableEffect(window) {
        val bars = WindowCompat.getInsetsController(window, window.decorView)
        val before = bars.isAppearanceLightStatusBars to bars.isAppearanceLightNavigationBars
        bars.isAppearanceLightStatusBars = true
        bars.isAppearanceLightNavigationBars = true
        onDispose {
            bars.isAppearanceLightStatusBars = before.first
            bars.isAppearanceLightNavigationBars = before.second
        }
    }
}

@Composable
private fun Film(isPortrait: Boolean, modifier: Modifier, onStart: () -> Unit, onEnd: () -> Unit) {
    val context = LocalContext.current
    AndroidEmbeddedExternalSurface(modifier, isOpaque = false) {
        onSurface { surface, _, _ ->
            val player = MediaPlayer()
            try {
                player.play(context, if (isPortrait) R.raw.opening_portrait else R.raw.opening_landscape, surface, onStart, onEnd)
                awaitCancellation()
            } catch (_: IOException) {
                onEnd()
            } finally {
                player.release()
            }
        }
    }
}

private fun MediaPlayer.play(context: Context, video: Int, surface: Surface, onStart: () -> Unit, onEnd: () -> Unit) {
    setAudioAttributes(
        AudioAttributes.Builder()
            .setUsage(AudioAttributes.USAGE_GAME)
            .setContentType(AudioAttributes.CONTENT_TYPE_SONIFICATION)
            .build(),
    )
    context.resources.openRawResourceFd(video).use { setDataSource(it) }
    setSurface(surface)
    if (!mayBeHeard(context)) setVolume(0f, 0f)
    setOnPreparedListener { it.start() }
    setOnInfoListener { _, what, _ ->
        if (what == MediaPlayer.MEDIA_INFO_VIDEO_RENDERING_START) onStart()
        false
    }
    setOnCompletionListener { onEnd() }
    setOnErrorListener { _, _, _ ->
        onEnd()
        true
    }
    prepareAsync()
}

/** Neither on a silent phone, nor over the music of the player. */
fun mayBeHeard(context: Context): Boolean {
    val audio = context.getSystemService(AudioManager::class.java)
    return audio.ringerMode == AudioManager.RINGER_MODE_NORMAL && !audio.isMusicActive
}
