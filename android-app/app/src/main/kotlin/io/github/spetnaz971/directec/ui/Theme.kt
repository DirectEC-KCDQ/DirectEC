// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.
package io.github.spetnaz971.directec.ui

import androidx.compose.foundation.isSystemInDarkTheme
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.ColorScheme
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Shapes
import androidx.compose.material3.Typography
import androidx.compose.material3.darkColorScheme
import androidx.compose.material3.lightColorScheme
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.Immutable
import androidx.compose.runtime.staticCompositionLocalOf
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.text.ExperimentalTextApi
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.font.Font
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontVariation
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import io.github.spetnaz971.directec.R
import io.github.spetnaz971.directec.core.Language
import io.github.spetnaz971.directec.core.Texts
import io.github.spetnaz971.directec.data.Theme

val NightColors: ColorScheme = darkColorScheme(
    primary = Color(0xFFFF7A1A),
    onPrimary = Color(0xFF1C0B00),
    primaryContainer = Color(0xFF4A2000),
    onPrimaryContainer = Color(0xFFFFD9BF),
    secondary = Color(0xFFFFB37A),
    onSecondary = Color(0xFF2B1400),
    secondaryContainer = Color(0xFF331D0E),
    onSecondaryContainer = Color(0xFFFF9A4D),
    background = Color(0xFF0A0A0B),
    onBackground = Color(0xFFF6F3F0),
    surface = Color(0xFF0A0A0B),
    onSurface = Color(0xFFF6F3F0),
    surfaceVariant = Color(0xFF26262A),
    onSurfaceVariant = Color(0xFFB9B2AB),
    surfaceContainerLow = Color(0xFF141416),
    surfaceContainer = Color(0xFF141416),
    surfaceContainerHigh = Color(0xFF1F1F23),
    surfaceContainerHighest = Color(0xFF2C2C31),
    outline = Color(0xFF7A726B),
    outlineVariant = Color(0xFF34302D),
    error = Color(0xFFFF7B6E),
    onError = Color(0xFF2A0400),
    errorContainer = Color(0xFF54180F),
    onErrorContainer = Color(0xFFFFDAD5),
)

val DayColors: ColorScheme = lightColorScheme(
    primary = Color(0xFFC24A00),
    onPrimary = Color(0xFFFFFFFF),
    primaryContainer = Color(0xFFFFDCC4),
    onPrimaryContainer = Color(0xFF4A1D00),
    secondary = Color(0xFF8A4A1C),
    onSecondary = Color(0xFFFFFFFF),
    secondaryContainer = Color(0xFFFFE6D4),
    onSecondaryContainer = Color(0xFFA03C00),
    background = Color(0xFFFFFBF8),
    onBackground = Color(0xFF1D1712),
    surface = Color(0xFFFFFBF8),
    onSurface = Color(0xFF1D1712),
    surfaceVariant = Color(0xFFFFE9DA),
    onSurfaceVariant = Color(0xFF5F5148),
    surfaceContainerLow = Color(0xFFFFF8F3),
    surfaceContainer = Color(0xFFFFFFFF),
    surfaceContainerHigh = Color(0xFFFBEDE2),
    surfaceContainerHighest = Color(0xFFF7DDCB),
    outline = Color(0xFF8C7A6E),
    outlineVariant = Color(0xFFE6D5C8),
    error = Color(0xFFB3261E),
    onError = Color(0xFFFFFFFF),
    errorContainer = Color(0xFFF9DEDC),
    onErrorContainer = Color(0xFF410E0B),
)

@Immutable
data class Light(
    val glow: Color,
    val shade: Color,
    val chosen: Color,
    val cover: Float = 1f,
) {
    val isDay: Boolean get() = shade.alpha > 0f
}

val NightLight = Light(glow = Color(0x33FF6B0A), shade = Color.Transparent, chosen = Color(0xFF3A2212))

val DayLight = Light(glow = Color(0x33FF9340), shade = Color(0xFF8A3A08), chosen = Color(0xFFFFFFFF))

val LocalLight = staticCompositionLocalOf { NightLight }

@OptIn(ExperimentalTextApi::class)
private fun drawn(font: Int, weight: FontWeight) =
    Font(font, weight, variationSettings = FontVariation.Settings(FontVariation.weight(weight.weight)))

private fun family(font: Int) =
    FontFamily(listOf(FontWeight.Normal, FontWeight.Medium, FontWeight.SemiBold, FontWeight.Bold, FontWeight.Black).map { drawn(font, it) })

val Outfit = family(R.font.outfit)

val Montserrat = family(R.font.montserrat)

private fun typography(family: FontFamily) = Typography().run {
    fun TextStyle.titled(size: Int, weight: FontWeight, spacing: Double = 0.0) =
        copy(fontFamily = family, fontWeight = weight, fontSize = size.sp, letterSpacing = spacing.sp)
    copy(
        headlineLarge = headlineLarge.titled(40, FontWeight.SemiBold, -1.0).copy(lineHeight = 44.sp),
        headlineMedium = headlineMedium.titled(25, FontWeight.SemiBold, -0.5),
        headlineSmall = headlineSmall.titled(22, FontWeight.SemiBold, -0.4),
        titleLarge = titleLarge.titled(18, FontWeight.SemiBold, -0.2),
        titleMedium = titleMedium.titled(16, FontWeight.Medium),
        titleSmall = titleSmall.titled(14, FontWeight.Medium),
        labelLarge = labelLarge.titled(14, FontWeight.Medium),
        labelMedium = labelMedium.titled(12, FontWeight.Medium),
        bodyLarge = bodyLarge.titled(16, FontWeight.Normal).copy(lineHeight = 23.sp),
        bodyMedium = bodyMedium.titled(15, FontWeight.Normal).copy(lineHeight = 21.sp),
        bodySmall = bodySmall.titled(13, FontWeight.Normal).copy(lineHeight = 18.sp),
    )
}

private val latin = typography(Outfit)
private val cyrillic = typography(Montserrat)

private val shapes = Shapes(
    small = RoundedCornerShape(12.dp),
    medium = RoundedCornerShape(18.dp),
    large = RoundedCornerShape(22.dp),
)

@Composable
fun DirectEcTheme(theme: Theme, content: @Composable () -> Unit) {
    val isNight = when (theme) {
        Theme.System -> isSystemInDarkTheme()
        Theme.Night -> true
        Theme.Day -> false
    }
    CompositionLocalProvider(LocalLight provides if (isNight) NightLight else DayLight) {
        MaterialTheme(if (isNight) NightColors else DayColors, shapes, if (Texts.language == Language.Russian) cyrillic else latin, content)
    }
}
