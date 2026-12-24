// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.
package io.github.spetnaz971.directec.session

import android.graphics.ComposeShader
import android.graphics.PorterDuff
import androidx.compose.animation.core.LinearEasing
import androidx.compose.animation.core.animateFloat
import androidx.compose.animation.core.animateFloatAsState
import androidx.compose.animation.core.infiniteRepeatable
import androidx.compose.animation.core.rememberInfiniteTransition
import androidx.compose.animation.core.tween
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.BoxWithConstraintsScope
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.LinearGradientShader
import androidx.compose.ui.graphics.RadialGradientShader
import androidx.compose.ui.graphics.ShaderBrush
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.graphics.drawscope.DrawScope
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.graphics.drawscope.scale
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import kotlin.math.asin
import kotlin.math.cos
import kotlin.math.min
import kotlin.math.sin

internal sealed interface Dawn {
    data object Travelling : Dawn

    data class Reaching(val share: Float) : Dawn

    data object Risen : Dawn
}

@Composable
internal fun Horizon(dawn: Dawn, sky: Color, content: @Composable BoxWithConstraintsScope.(Dp) -> Unit) = BoxWithConstraints(Modifier.fillMaxSize()) {
    val top = maxHeight * if (maxWidth > maxHeight) LYING_TOP else UPRIGHT_TOP
    val reached by animateFloatAsState((dawn as? Dawn.Reaching)?.share?.coerceIn(0f, 1f) ?: 1f, tween(STEP_MS), label = "reached")
    val travelled = if (dawn == Dawn.Travelling) {
        rememberInfiniteTransition(label = "travel").animateFloat(0f, 1f, infiniteRepeatable(tween(TRAVEL_MS, easing = LinearEasing)), label = "place")
    } else {
        null
    }
    Canvas(Modifier.fillMaxSize()) {
        drawRect(sky)
        val arc = Arc(size, top.toPx())
        when (dawn) {
            Dawn.Travelling -> lit(arc, ((travelled?.value ?: 0f) + ALREADY_UP) % 1f, isWhole = false, isAlone = true)
            is Dawn.Reaching -> lit(arc, reached, isWhole = false)
            Dawn.Risen -> lit(arc, 1f, isWhole = true)
        }
    }
    content(top)
}

private class Arc(screen: Size, val top: Float) {
    val radius = screen.width * 1.25f
    val center = Offset(screen.width / 2, top + radius)

    val half = asin(min(1f, (screen.width / 2 + 24) / radius))
    val corner = center - Offset(radius, radius)
    val size = Size(radius * 2, radius * 2)

    fun at(share: Float): Offset {
        val angle = half * (2 * share - 1)
        return Offset(center.x + radius * sin(angle), center.y - radius * cos(angle))
    }
}

private fun DrawScope.lit(arc: Arc, share: Float, isWhole: Boolean, isAlone: Boolean = false) {
    val tip = if (isWhole) arc.at(0.5f) else arc.at(share)
    val strength = if (isAlone) sin(share * Math.PI).toFloat() else 1f
    glow(tip, strength)
    val start = if (isAlone) tip.x - size.width * TAIL else 0f
    halo(arc, if (isWhole) null else start..tip.x, strength)
    val line = if (isWhole) {
        Brush.horizontalGradient(0f to Ember, 0.28f to Flame, 0.5f to Heart, 0.72f to Flame, 1f to Ember)
    } else {
        Brush.horizontalGradient(listOf(Ember, Flame, Heart), start, tip.x.coerceAtLeast(start + 1))
    }
    val full = Math.toDegrees(arc.half * 2.0).toFloat()
    fun stroke(brush: Brush, width: Float, sweep: Float, alpha: Float) =
        drawArc(brush, -90f - full / 2, sweep, false, arc.corner, arc.size, alpha, Stroke(width, cap = StrokeCap.Butt))
    drawCircle(Ground, arc.radius, arc.center)
    stroke(SolidColor(Edge), 1.dp.toPx(), full, 1f)
    stroke(line, 2.5.dp.toPx(), if (isWhole) full else full * share, strength)
    if (!isWhole) {
        val spark = 14.dp.toPx()
        drawCircle(Brush.radialGradient(listOf(Heart.copy(alpha = 0.55f), Color.Transparent), tip, spark), spark, tip, strength)
        drawCircle(Heart, 3.dp.toPx(), tip, strength)
    }
}

private fun DrawScope.halo(arc: Arc, lit: ClosedFloatingPointRange<Float>?, strength: Float) {
    val radius = arc.radius + HALO.toPx()
    fun share(height: Float) = (arc.radius + (radius - arc.radius) * height) / radius
    val fall = listOf(0f to 0.72f, 0.07f to 0.44f, 0.2f to 0.2f, 0.42f to 0.075f, 0.7f to 0.018f, 1f to 0f)
    val height = RadialGradientShader(arc.center, radius, fall.map { Color.Black.copy(alpha = it.second) }, fall.map { share(it.first) })
    val along = if (lit == null) {
        LinearGradientShader(Offset.Zero, Offset(size.width, 0f), listOf(Ember, Flame, Glare, Flame, Ember), listOf(0f, 0.25f, 0.5f, 0.75f, 1f))
    } else {
        val fade = 34.dp.toPx()
        val end = lit.endInclusive.coerceAtLeast(lit.start + 1)
        val tip = (end - lit.start) / (end + fade - lit.start)
        LinearGradientShader(Offset(lit.start, 0f), Offset(end + fade, 0f), listOf(Ember, Flame, Glare, Ember), listOf(0f, tip * 0.7f, tip, 1f))
    }
    drawCircle(ShaderBrush(ComposeShader(along, height, PorterDuff.Mode.DST_IN)), radius, arc.center, strength)
}

private fun DrawScope.glow(tip: Offset, strength: Float) {
    val wide = size.maxDimension * 0.55f
    val colors = arrayOf(0f to Flame.copy(alpha = 0.32f), 0.25f to Flame.copy(alpha = 0.17f), 0.55f to Flame.copy(alpha = 0.05f), 1f to Color.Transparent)
    scale(1f, 0.4f * size.height / size.minDimension.coerceAtLeast(1f), tip) {
        drawCircle(Brush.radialGradient(*colors, center = tip, radius = wide), wide, tip, strength)
    }
}

private val Ember = Color(0x00FF6B0A)
private val Flame = Color(0xFFFF7A1A)
private val Glare = Color(0xFFFFB278)
private val Heart = Color(0xFFFFF0E4)
private val Edge = Color(0x1FFFFFFF)
private val Ground = Color(0xFF070708)

private const val LYING_TOP = 0.645f
private const val UPRIGHT_TOP = 0.625f
private val HALO = 58.dp
private const val TAIL = 0.45f
private const val STEP_MS = 700
private const val TRAVEL_MS = 3600
private const val ALREADY_UP = 0.32f
