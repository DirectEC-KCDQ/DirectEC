// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.
package io.github.spetnaz971.directec.session

import androidx.compose.foundation.gestures.awaitEachGesture
import androidx.compose.foundation.gestures.awaitFirstDown
import androidx.compose.foundation.gestures.calculatePan
import androidx.compose.foundation.gestures.calculateZoom
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.displayCutout
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.windowInsetsPadding
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.setValue
import androidx.compose.ui.BiasAlignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.input.pointer.PointerInputScope
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.layout.onSizeChanged
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.unit.Density
import androidx.compose.ui.unit.IntSize
import androidx.compose.ui.unit.dp
import io.github.spetnaz971.directec.core.Smoothness
import io.github.spetnaz971.directec.data.Corner
import io.github.spetnaz971.directec.data.Hud
import io.github.spetnaz971.directec.data.HudDesign
import io.github.spetnaz971.directec.data.HudPlace
import io.github.spetnaz971.directec.data.Readings
import io.github.spetnaz971.directec.data.hudFigures
import io.github.spetnaz971.directec.data.hudSizes
import io.github.spetnaz971.directec.data.isTurned
import io.github.spetnaz971.directec.data.topOf
import kotlin.math.roundToInt

data class HudState(
    val hud: Hud,
    val smoothness: Smoothness,
    val readings: Readings,
    val rates: List<Float> = emptyList(),
)

@Composable
fun HudView(state: HudState, change: (Hud) -> Unit) {
    val top = topOf(state.rates + state.smoothness.fps.toFloat())
    val figures = hudFigures(state.hud.measures, state.smoothness, state.readings, top)
    if (figures.isEmpty()) return
    val latest by rememberUpdatedState(state.hud)
    val latestChange by rememberUpdatedState(change)
    val count by rememberUpdatedState(figures.size)
    var moving by remember { mutableStateOf<Moving?>(null) }
    var screen by remember { mutableStateOf(IntSize.Zero) }
    var size by remember { mutableStateOf(IntSize.Zero) }
    Box(Modifier.fillMaxSize().windowInsetsPadding(WindowInsets.displayCutout).padding(10.dp).onSizeChanged { screen = it }) {
        val shown = moving ?: Moving(state.hud)
        val modifier = Modifier
            .align(BiasAlignment(shown.place.x * 2 - 1, shown.place.y * 2 - 1))
            .testTag("hud")
            .onSizeChanged { size = it }
            .pointerInput(Unit) {
                handle(
                    touch = { latestChange(latest.copy(isHorizontal = !latest.isTurned(count))) },
                    move = { by, zoom ->
                        val from = moving ?: Moving(latest)
                        val place = HudPlace(
                            shifted(from.place.x, by.x, screen.width - size.width),
                            shifted(from.place.y, by.y, screen.height - size.height),
                        )
                        moving = Moving(place, (from.size * zoom).coerceIn(hudSizes.first.toFloat(), hudSizes.last.toFloat()))
                    },
                    leave = {
                        moving?.let {
                            val isMoved = it.place != Moving(latest).place
                            latestChange(latest.copy(place = if (isMoved) it.place else latest.place, size = it.size.roundToInt()))
                        }
                        moving = null
                    },
                )
            }
        val density = LocalDensity.current
        CompositionLocalProvider(LocalDensity provides Density(density.density * shown.size / 100, density.fontScale)) {
            val opacity = 1 - state.hud.transparency / 100f
            val isHorizontal = state.hud.isTurned(figures.size)
            when (state.hud.design) {
                HudDesign.Table -> TableHud(figures, isHorizontal, opacity, modifier)
                HudDesign.Dial -> DialHud(figures, isHorizontal, opacity, modifier)
                HudDesign.Curve -> CurveHud(figures, state.rates, top, isHorizontal, opacity, modifier)
            }
        }
    }
}

private data class Moving(val place: HudPlace, val size: Float) {
    constructor(hud: Hud) : this(hud.place ?: placeOf(hud.corner), hud.size.toFloat())
}

private suspend fun PointerInputScope.handle(touch: () -> Unit, move: (Offset, Float) -> Unit, leave: () -> Unit) = awaitEachGesture {
    awaitFirstDown()
    var pan = Offset.Zero
    var isMoving = false
    do {
        val event = awaitPointerEvent()
        val by = event.calculatePan()
        val growth = event.calculateZoom()
        if (!isMoving) {
            pan += by
            isMoving = pan.getDistance() > viewConfiguration.touchSlop || event.changes.count { it.pressed } > 1
        }
        if (isMoving) {
            move(by, growth)
            event.changes.forEach { it.consume() }
        }
    } while (event.changes.any { it.pressed })
    if (isMoving) leave() else touch()
}

private fun placeOf(corner: Corner): HudPlace = when (corner) {
    Corner.TopStart -> HudPlace(0f, 0f)
    Corner.TopEnd -> HudPlace(1f, 0f)
    Corner.BottomStart -> HudPlace(0f, 1f)
    Corner.BottomEnd -> HudPlace(1f, 1f)
}

private fun shifted(share: Float, by: Float, room: Int): Float =
    if (room > 0) (share + by / room).coerceIn(0f, 1f) else share
