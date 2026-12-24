// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.
package io.github.spetnaz971.directec.ui

import android.animation.ValueAnimator
import android.content.res.AssetManager
import android.content.res.Configuration
import android.graphics.BitmapFactory
import android.graphics.RuntimeShader
import android.hardware.Sensor
import android.hardware.SensorEvent
import android.hardware.SensorEventListener
import android.hardware.SensorManager
import android.os.Build
import android.os.PowerManager
import android.view.Surface
import androidx.annotation.ChecksSdkIntAtLeast
import androidx.annotation.RequiresApi
import androidx.compose.animation.Crossfade
import androidx.compose.animation.core.CubicBezierEasing
import androidx.compose.animation.core.animateFloatAsState
import androidx.compose.animation.core.tween
import androidx.compose.animation.core.withInfiniteAnimationFrameNanos
import androidx.compose.foundation.Image
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.material3.MaterialTheme
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.derivedStateOf
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.BlurEffect
import androidx.compose.ui.graphics.CompositingStrategy
import androidx.compose.ui.graphics.ImageBitmap
import androidx.compose.ui.graphics.ShaderBrush
import androidx.compose.ui.graphics.TileMode
import androidx.compose.ui.graphics.TransformOrigin
import androidx.compose.ui.graphics.asImageBitmap
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.input.pointer.PointerEventPass
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.layout.layout
import androidx.compose.ui.platform.LocalConfiguration
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalView
import androidx.compose.ui.unit.Constraints
import androidx.compose.ui.unit.IntSize
import androidx.compose.ui.unit.dp
import androidx.lifecycle.compose.LifecycleResumeEffect
import io.github.spetnaz971.directec.data.Wallpaper
import kotlin.math.exp
import kotlinx.coroutines.delay

@get:ChecksSdkIntAtLeast(api = Build.VERSION_CODES.TIRAMISU)
val canMoveWallpapers: Boolean get() = Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU

private const val PAUSE_MS = 25L

private const val ZOOM = 0.10f

private val BLUR = 45.dp

private val menuEasing = CubicBezierEasing(0.2f, 0f, 0f, 1f)

fun isMenuInFront(screen: Screen) = screen != Screen.Main(Tab.Games)

class WallpaperMotion {
    var clock by mutableFloatStateOf(12f)
        private set
    var tilt = Offset.Zero
        private set

    var finger = Offset.Zero
        private set

    var force = 0f
        private set
    private var aim = Offset.Zero
    private var rest: Offset? = null
    private var posture = Offset.Zero
    private var isPressed = false

    fun advance(seconds: Float) {
        tilt += (aim - tilt) * (1 - exp(-seconds * 4))
        rest = rest?.let { it + (posture - it) * (1 - exp(-seconds / 3)) }
        force += ((if (isPressed) 1f else 0f) - force) * (1 - exp(-seconds * if (isPressed) 9f else 2.2f))
        clock += seconds
    }

    fun lean(x: Float, y: Float, rotation: Int) {
        posture = when (rotation) {
            Surface.ROTATION_90 -> Offset(-y, x)
            Surface.ROTATION_180 -> Offset(-x, -y)
            Surface.ROTATION_270 -> Offset(y, -x)
            else -> Offset(x, y)
        }
        val from = rest ?: posture.also { rest = it }
        aim = Offset(((from.x - posture.x) / 3.5f).coerceIn(-1f, 1f), ((posture.y - from.y) / 3.5f).coerceIn(-1f, 1f))
    }

    fun press(at: Offset, size: IntSize) {
        val height = size.height.coerceAtLeast(1).toFloat()
        val tall = ((1.2f - size.width / height) / 0.7f).coerceIn(0f, 1f)
        val grown = 1 + 0.95f * tall
        finger = Offset((at.x - size.width / 2f) / height * grown + 0.60f * tall, (size.height / 2f - at.y) / height * grown + 0.30f * tall)
        isPressed = true
    }

    fun lift() {
        isPressed = false
    }
}

fun Modifier.followed(motion: WallpaperMotion) = pointerInput(motion) {
    awaitPointerEventScope {
        while (true) {
            val finger = awaitPointerEvent(PointerEventPass.Initial).changes.firstOrNull { it.pressed }
            if (finger == null) motion.lift() else motion.press(finger.position, size)
        }
    }
}

private data class Look(val wallpaper: Wallpaper, val isDay: Boolean)

private val Wallpaper.folder get() = "wallpapers/${name.lowercase()}"

private fun Look.picture(assets: AssetManager, suffix: String): ImageBitmap =
    assets.open("${wallpaper.folder}/${if (isDay) "day" else "night"}$suffix.webp").use(BitmapFactory::decodeStream).asImageBitmap()

@Composable
fun rememberTile(wallpaper: Wallpaper): ImageBitmap {
    val assets = LocalContext.current.assets
    val look = Look(wallpaper, LocalLight.current.isDay)
    return remember(look) { look.picture(assets, "-tile") }
}

@RequiresApi(Build.VERSION_CODES.TIRAMISU)
fun programOf(assets: AssetManager, wallpaper: Wallpaper): RuntimeShader {
    fun read(path: String) = assets.open(path).bufferedReader().use { it.readText() }
    return RuntimeShader(read("wallpapers/common.agsl") + read("${wallpaper.folder}/program.agsl"))
}

@Composable
fun WallpaperView(wallpaper: Wallpaper, isBehindMenu: Boolean, moves: Boolean, motion: WallpaperMotion) {
    val depth = animateFloatAsState(if (isBehindMenu) 1f else 0f, tween(320, easing = menuEasing), label = "menu")
    val isHidden by remember { derivedStateOf { depth.value == 1f } }
    Moving(motion, moves && !isHidden)
    val isDay = LocalLight.current.isDay
    val background = MaterialTheme.colorScheme.background
    Box(
        Modifier.fillMaxSize().halved().graphicsLayer {
            val zoom = 1 + ZOOM * depth.value
            scaleX = 2 * zoom
            scaleY = 2 * zoom
            transformOrigin = TransformOrigin(0f, 0f)
            translationX = (1 - zoom) * size.width
            translationY = (1 - zoom) * size.height
            compositingStrategy = CompositingStrategy.Offscreen
            val radius = BLUR.toPx() / 2 * depth.value
            renderEffect = if (radius > 0.5f) BlurEffect(radius, radius, TileMode.Clamp) else null
        },
    ) {
        Crossfade(Look(wallpaper, isDay), animationSpec = tween(240), label = "wallpaper") { Drawn(it, motion) }
    }
    Box(Modifier.fillMaxSize().drawBehind { drawRect(background, alpha = depth.value * if (isDay) 0.30f else 0.38f) })
}

private fun Modifier.halved() = layout { measurable, constraints ->
    val width = constraints.maxWidth
    val height = constraints.maxHeight
    val placeable = measurable.measure(Constraints.fixed((width + 1) / 2, (height + 1) / 2))
    layout(width, height) { placeable.place(0, 0) }
}

@Composable
private fun Drawn(look: Look, motion: WallpaperMotion) {
    val assets = LocalContext.current.assets
    if (canMoveWallpapers) {
        val program = remember(look.wallpaper) { programOf(assets, look.wallpaper) }
        val brush = remember(program) { ShaderBrush(program) }
        Box(
            Modifier.fillMaxSize().drawBehind {
                program.setFloatUniform("R", size.width, size.height)
                program.setFloatUniform("M", motion.tilt.x, motion.tilt.y)
                program.setFloatUniform("P", motion.finger.x, motion.finger.y, motion.force)
                program.setFloatUniform("T", motion.clock)
                program.setFloatUniform("D", if (look.isDay) 1f else 0f)
                drawRect(brush)
            },
        )
    } else {
        Picture(look)
    }
}

@Composable
private fun Picture(look: Look) {
    val assets = LocalContext.current.assets
    val isTall = LocalConfiguration.current.orientation == Configuration.ORIENTATION_PORTRAIT
    val picture = remember(look, isTall) { look.picture(assets, if (isTall) "-tall" else "") }
    Image(picture, null, Modifier.fillMaxSize(), contentScale = ContentScale.Crop)
}

@Composable
private fun Moving(motion: WallpaperMotion, isWanted: Boolean) {
    val context = LocalContext.current
    val view = LocalView.current
    var isAllowed by remember { mutableStateOf(false) }
    LifecycleResumeEffect(Unit) {
        val isSaving = context.getSystemService(PowerManager::class.java)?.isPowerSaveMode == true
        isAllowed = canMoveWallpapers && ValueAnimator.areAnimatorsEnabled() && !isSaving
        onPauseOrDispose { isAllowed = false }
    }
    if (!isWanted || !isAllowed) return
    LaunchedEffect(motion) {
        var last = 0L
        while (true) {
            delay(PAUSE_MS)
            withInfiniteAnimationFrameNanos { now ->
                if (last != 0L) motion.advance(((now - last) / 1e9f).coerceIn(0f, 0.1f))
                last = now
            }
        }
    }
    DisposableEffect(motion) {
        val sensors = context.getSystemService(SensorManager::class.java)
        val listener = object : SensorEventListener {
            override fun onSensorChanged(event: SensorEvent) =
                motion.lean(event.values[0], event.values[1], view.display?.rotation ?: Surface.ROTATION_0)

            override fun onAccuracyChanged(sensor: Sensor, accuracy: Int) = Unit
        }
        sensors?.getDefaultSensor(Sensor.TYPE_GRAVITY)?.let { sensors.registerListener(listener, it, SensorManager.SENSOR_DELAY_UI) }
        onDispose { sensors?.unregisterListener(listener) }
    }
}
