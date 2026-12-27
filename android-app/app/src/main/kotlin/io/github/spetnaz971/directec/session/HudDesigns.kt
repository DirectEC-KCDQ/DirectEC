// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.
package io.github.spetnaz971.directec.session

import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.IntrinsicSize
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.CutCornerShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.MaterialTheme
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.PathEffect
import androidx.compose.ui.graphics.Shape
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.graphics.StrokeJoin
import androidx.compose.ui.graphics.drawscope.DrawScope
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.graphics.lerp
import androidx.compose.ui.text.ExperimentalTextApi
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.font.Font
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontStyle
import androidx.compose.ui.text.font.FontVariation
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.TextUnit
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import io.github.spetnaz971.directec.R
import io.github.spetnaz971.directec.data.HudFigure
import io.github.spetnaz971.directec.data.Measure
import io.github.spetnaz971.directec.ui.NightColors
import io.github.spetnaz971.directec.ui.OutlinedText
import kotlin.math.cos
import kotlin.math.roundToInt
import kotlin.math.sin

@Composable
internal fun TableHud(figures: List<HudFigure>, isHorizontal: Boolean, opacity: Float, modifier: Modifier) {
    val framed = modifier.background(NightColors.background.copy(alpha = opacity), RoundedCornerShape(12.dp)).padding(horizontal = 10.dp, vertical = 7.dp)
    if (isHorizontal) {
        FlowRow(framed, Arrangement.spacedBy(14.dp)) {
            for (figure in figures) Row(horizontalArrangement = Arrangement.spacedBy(6.dp)) { Line(figure) }
        }
    } else {
        Column(framed.width(IntrinsicSize.Max), Arrangement.spacedBy(1.dp)) {
            for (figure in figures) Row(Modifier.fillMaxWidth(), Arrangement.spacedBy(14.dp)) { Line(figure, Modifier.weight(1f)) }
        }
    }
}

@Composable
private fun Line(figure: HudFigure, modifier: Modifier = Modifier) {
    val style = MaterialTheme.typography.labelMedium.copy(fontSize = 13.sp, lineHeight = 17.sp, letterSpacing = 0.sp, fontFeatureSettings = "tnum")
    OutlinedText(figure.name, style.copy(color = NightColors.onSurfaceVariant), modifier)
    OutlinedText(figure.value ?: UNKNOWN, style.copy(color = NightColors.onSurface, fontWeight = FontWeight.SemiBold))
}

@Composable
private fun Figure(figure: HudFigure, style: TextStyle, modifier: Modifier = Modifier) {
    OutlinedText(figure.name, style.copy(color = NightColors.primary), modifier)
    OutlinedText(figure.value ?: UNKNOWN, style.copy(color = Color.White))
}

@Composable
internal fun DialHud(figures: List<HudFigure>, isHorizontal: Boolean, opacity: Float, modifier: Modifier) {
    val rate = figures.find { it.measure == Measure.Frames }
    val low = figures.find { it.measure == Measure.Lows }
    val others = figures - setOfNotNull(rate)
    val gap = 8.dp
    val rings: @Composable () -> Unit = {
        FlowRow(
            horizontalArrangement = Arrangement.spacedBy(gap, Alignment.CenterHorizontally),
            verticalArrangement = Arrangement.spacedBy(gap),
            maxItemsInEachRow = if (isHorizontal) Int.MAX_VALUE else RINGS_IN_A_ROW,
        ) { for (figure in others) Ring(figure) }
    }
    if (isHorizontal) {
        Row(modifier.glass(opacity, CircleShape).padding(horizontal = 14.dp, vertical = 7.dp), Arrangement.spacedBy(14.dp), Alignment.CenterVertically) {
            if (rate != null) RevCounter(rate, low, 72.dp)
            if (others.isNotEmpty()) rings()
        }
    } else {
        Column(modifier.glass(opacity, RoundedCornerShape(24.dp)).padding(14.dp), Arrangement.spacedBy(gap), Alignment.CenterHorizontally) {
            if (rate != null) RevCounter(rate, low, 108.dp)
            if (others.isNotEmpty()) rings()
        }
    }
}

@Composable
private fun RevCounter(rate: HudFigure, low: HudFigure?, side: Dp) {
    val scale = side / 108.dp
    Box(Modifier.size(side), Alignment.Center) {
        Canvas(Modifier.fillMaxSize()) {
            val width = size.minDimension * 0.075f
            val lit = ((rate.share ?: 0f) * DIAL_LIGHTS).roundToInt()
            arc(DIAL_START, DIAL_SWEEP, width * 1.4f, Color.Black.copy(alpha = 0.5f))
            val step = DIAL_SWEEP / DIAL_LIGHTS
            for (index in 0 until DIAL_LIGHTS) {
                val tone = lerp(NightColors.primary, Color(0xFFFFC48A), index / (DIAL_LIGHTS - 1f))
                arc(DIAL_START + step * (index + 0.15f), step * 0.7f, width, if (index < lit) tone else Color.White.copy(alpha = 0.15f))
            }
            low?.share?.let {
                val angle = Math.toRadians((DIAL_START + DIAL_SWEEP * it).toDouble())
                val middle = size.minDimension * (0.5f - 0.068f)
                drawLine(Color.Black, around(angle, middle - width), around(angle, middle + width), width * 0.75f, StrokeCap.Round)
                drawLine(Color.White, around(angle, middle - width), around(angle, middle + width), width * 0.38f, StrokeCap.Round)
            }
        }
        OutlinedText(rate.value ?: UNKNOWN, racing(36.sp * scale).copy(color = Color.White, lineHeight = 36.sp * scale), outline = LARGE_OUTLINE)
        OutlinedText(rate.name, racing(12.sp).copy(color = NightColors.primary, lineHeight = 12.sp), Modifier.align(Alignment.BottomCenter).padding(bottom = 6.dp * scale))
    }
}

@Composable
private fun Ring(figure: HudFigure) = Column(horizontalAlignment = Alignment.CenterHorizontally) {
    Box(Modifier.size(46.dp), Alignment.Center) {
        Canvas(Modifier.fillMaxSize()) {
            val width = size.minDimension * 0.07f
            arc(0f, 360f, width * 1.7f, Color.Black.copy(alpha = 0.5f))
            arc(0f, 360f, width, Color.White.copy(alpha = 0.15f))
            figure.share?.let { arc(-90f, 360f * it, width, toneOf(it)) }
        }
        val short = shortened(figure.value)
        OutlinedText(short, racing(RING_LETTERS[short.length.coerceIn(3, 6) - 3]).copy(color = Color.White, lineHeight = 16.sp))
    }
    OutlinedText(figure.name, racing(11.sp).copy(color = NightColors.primary, lineHeight = 13.sp))
}

@Composable
internal fun CurveHud(figures: List<HudFigure>, rates: List<Float>, top: Int, isHorizontal: Boolean, opacity: Float, modifier: Modifier) {
    val framed = modifier.glass(opacity, CutCornerShape(topEnd = 14.dp, bottomStart = 14.dp)).padding(horizontal = 14.dp, vertical = 10.dp)
    val rate = figures.find { it.measure == Measure.Frames }
    val others = figures - setOfNotNull(rate)
    if (isHorizontal) {
        Row(framed, Arrangement.spacedBy(16.dp), Alignment.CenterVertically) {
            if (rate != null) {
                Rate(rate)
                Curve(rates, top, Modifier.size(96.dp, 36.dp))
            }
            for (pair in others.chunked(if (others.size > PAIRED) 2 else 1)) {
                Column(Modifier.width(IntrinsicSize.Max), Arrangement.spacedBy(7.dp)) { for (figure in pair) Gauge(figure) }
            }
        }
    } else {
        Column(framed.width(IntrinsicSize.Max).widthIn(min = 124.dp), Arrangement.spacedBy(7.dp)) {
            if (rate != null) {
                Rate(rate)
                Curve(rates, top, Modifier.fillMaxWidth().height(34.dp))
            }
            for (figure in others) Gauge(figure)
        }
    }
}

@Composable
private fun Rate(rate: HudFigure) = Row(horizontalArrangement = Arrangement.spacedBy(6.dp)) {
    OutlinedText(rate.value ?: UNKNOWN, tactical(34.sp).copy(color = Color.White, lineHeight = 34.sp), Modifier.alignByBaseline(), LARGE_OUTLINE)
    OutlinedText(rate.name, tactical(13.sp).copy(color = NightColors.primary), Modifier.alignByBaseline())
}

@Composable
private fun Curve(rates: List<Float>, top: Int, modifier: Modifier) = Canvas(modifier) {
    val dots = PathEffect.dashPathEffect(floatArrayOf(2.dp.toPx(), 3.dp.toPx()))
    drawLine(Color.White.copy(alpha = 0.35f), Offset(0f, center.y), Offset(size.width, center.y), 1.dp.toPx(), pathEffect = dots)
    if (rates.size < 2) return@Canvas
    val step = size.width / (rates.size - 1)
    val line = Path()
    rates.forEachIndexed { index, rate ->
        val height = size.height - (rate / top).coerceIn(0f, 1f) * (size.height - 2.dp.toPx()) - 1.dp.toPx()
        if (index == 0) line.moveTo(0f, height) else line.lineTo(step * index, height)
    }
    val under = Path().apply {
        addPath(line)
        lineTo(size.width, size.height)
        lineTo(0f, size.height)
        close()
    }
    drawPath(under, Brush.verticalGradient(listOf(NightColors.primary.copy(alpha = 0.5f), Color.Transparent)))
    drawPath(line, NightColors.primary, style = Stroke(1.6.dp.toPx(), join = StrokeJoin.Round))
}

@Composable
private fun Gauge(figure: HudFigure) = Column(verticalArrangement = Arrangement.spacedBy(2.dp)) {
    val style = tactical(13.sp).copy(lineHeight = 15.sp)
    Row(Modifier.fillMaxWidth(), Arrangement.spacedBy(12.dp)) { Figure(figure, style, Modifier.weight(1f)) }
    Canvas(Modifier.fillMaxWidth().height(3.dp)) {
        drawRect(Color.Black.copy(alpha = 0.5f))
        drawRect(Color.White.copy(alpha = 0.18f))
        figure.share?.let { drawRect(toneOf(it), size = Size(size.width * it, size.height)) }
    }
}

private fun Modifier.glass(opacity: Float, shape: Shape): Modifier = this
    .background(Brush.verticalGradient(listOf(Color(0xFF1F1E21), Color.Black).map { it.copy(alpha = opacity) }), shape)
    .border(1.dp, Brush.verticalGradient(listOf(NightColors.primary.copy(alpha = 0.55f * opacity), Color.White.copy(alpha = 0.08f * opacity))), shape)

private fun DrawScope.around(angle: Double, distance: Float) =
    Offset(center.x + (cos(angle) * distance).toFloat(), center.y + (sin(angle) * distance).toFloat())

private fun DrawScope.arc(start: Float, sweep: Float, width: Float, color: Color) {
    val edge = size.minDimension * 0.068f
    val side = size.minDimension - edge * 2
    drawArc(color, start, sweep, false, Offset(edge, edge), Size(side, side), style = Stroke(width))
}

private fun toneOf(share: Float): Color = lerp(NightColors.primary, Color(0xFFFF3B30), ((share - 0.8f) / 0.15f).coerceIn(0f, 1f))

@Composable
private fun lettered(family: FontFamily, size: TextUnit, style: FontStyle = FontStyle.Normal): TextStyle =
    MaterialTheme.typography.labelMedium.copy(fontFamily = family, fontWeight = FontWeight.Bold, fontStyle = style, fontSize = size, letterSpacing = 0.sp)

@Composable
private fun racing(size: TextUnit) = lettered(ChakraPetch, size, FontStyle.Italic)

@Composable
private fun tactical(size: TextUnit) = lettered(Oxanium, size)

private val ChakraPetch = FontFamily(Font(R.font.chakra_petch, FontWeight.Bold, FontStyle.Italic))

@OptIn(ExperimentalTextApi::class)
private val Oxanium =
    FontFamily(Font(R.font.oxanium, FontWeight.Bold, variationSettings = FontVariation.Settings(FontVariation.weight(FontWeight.Bold.weight))))

private fun shortened(value: String?): String = value?.let {
    if (it.endsWith(" °C")) it.removeSuffix(" °C").substringBefore(',').substringBefore('.') + "°" else it.replace(" %", "%").replace(" W", "W")
} ?: UNKNOWN

private const val UNKNOWN = "—"
private const val DIAL_START = 135f
private const val DIAL_SWEEP = 270f
private const val DIAL_LIGHTS = 27
private const val RINGS_IN_A_ROW = 3
private val RING_LETTERS = listOf(14.sp, 12.5.sp, 11.sp, 9.5.sp)
private const val PAIRED = 3
private const val LARGE_OUTLINE = 0.07f
