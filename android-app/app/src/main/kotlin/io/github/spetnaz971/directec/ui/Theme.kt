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

/** Orange on black. */
val NightColors: ColorScheme = darkColorScheme(
    primary = Color(0xFFFF7A1A),
    onPrimary = Color(0xFF1C0B00),
    primaryContainer = Color(0xFF4A2000),
    onPrimaryContainer = Color(0xFFFFD9BF),
    secondary = Color(0xFFFFB37A),
    onSecondary = Color(0xFF2B1400),
    secondaryContainer = Color(0xFF4B2A12),
    onSecondaryContainer = Color(0xFFFFDCC4),
    background = Color(0xFF0A0A0B),
    onBackground = Color(0xFFF6F3F0),
    surface = Color(0xFF0A0A0B),
    onSurface = Color(0xFFF6F3F0),
    surfaceVariant = Color(0xFF26262A),
    onSurfaceVariant = Color(0xFFB9B2AB),
    surfaceContainerLow = Color(0xFF141416),
    surfaceContainer = Color(0xFF17171A),
    surfaceContainerHigh = Color(0xFF26262A),
    surfaceContainerHighest = Color(0xFF323237),
    outline = Color(0xFF7A726B),
    outlineVariant = Color(0xFF34302D),
    error = Color(0xFFFF7B6E),
    onError = Color(0xFF2A0400),
    errorContainer = Color(0xFF54180F),
    onErrorContainer = Color(0xFFFFDAD5),
)

/** Orange on white. */
val DayColors: ColorScheme = lightColorScheme(
    primary = Color(0xFFC24A00),
    onPrimary = Color(0xFFFFFFFF),
    primaryContainer = Color(0xFFFFDCC4),
    onPrimaryContainer = Color(0xFF4A1D00),
    secondary = Color(0xFF8A4A1C),
    onSecondary = Color(0xFFFFFFFF),
    secondaryContainer = Color(0xFFFFE6D4),
    onSecondaryContainer = Color(0xFF4A1D00),
    background = Color(0xFFFFFBF8),
    onBackground = Color(0xFF1D1712),
    surface = Color(0xFFFFFBF8),
    onSurface = Color(0xFF1D1712),
    surfaceVariant = Color(0xFFFFE9DA),
    onSurfaceVariant = Color(0xFF5F5148),
    surfaceContainerLow = Color(0xFFFFF8F3),
    surfaceContainer = Color(0xFFFFFFFF),
    surfaceContainerHigh = Color(0xFFFFF1E7),
    surfaceContainerHighest = Color(0xFFF7DDCB),
    outline = Color(0xFF8C7A6E),
    outlineVariant = Color(0xFFE6D5C8),
    error = Color(0xFFB3261E),
    onError = Color(0xFFFFFFFF),
    errorContainer = Color(0xFFF9DEDC),
    onErrorContainer = Color(0xFF410E0B),
)

/** How things catch the light, which comes from above. */
@Immutable
data class Light(
    /** Of the main button, from top to bottom. */
    val mainTop: Color,
    val mainBottom: Color,
    val panelTop: Color,
    val panelBottom: Color,
    /** Thin edge of what is raised, from top to bottom. */
    val edgeTop: Color,
    val edgeBottom: Color,
    /** What shines behind the screens. */
    val glow: Color,
    /** Under what is raised: light at night, shade by day. */
    val halo: Color,
)

val NightLight = Light(
    mainTop = Color(0xFFFF9340),
    mainBottom = Color(0xFFFF6B0A),
    panelTop = Color(0xFF1F1E21),
    panelBottom = Color(0xFF141416),
    edgeTop = Color(0x2EFFFFFF),
    edgeBottom = Color(0x0AFFFFFF),
    glow = Color(0x36FF6B0A),
    halo = Color(0xFFFF6B0A),
)

val DayLight = Light(
    mainTop = Color(0xFFCB4E00),
    mainBottom = Color(0xFFB04200),
    panelTop = Color(0xFFFFFFFF),
    panelBottom = Color(0xFFFFFCFA),
    edgeTop = Color(0x14C24A00),
    edgeBottom = Color(0x33C24A00),
    glow = Color(0x38FF9340),
    halo = Color(0xFF8A3A08),
)

val LocalLight = staticCompositionLocalOf { NightLight }

@OptIn(ExperimentalTextApi::class)
private fun drawn(font: Int, weight: FontWeight) =
    Font(font, weight, variationSettings = FontVariation.Settings(FontVariation.weight(weight.weight)))

private fun family(font: Int) =
    FontFamily(listOf(FontWeight.Medium, FontWeight.SemiBold, FontWeight.Bold, FontWeight.Black).map { drawn(font, it) })

/** For titles and buttons; long texts keep the font of the phone. */
val Outfit = family(R.font.outfit)

/** The same for Russian, whose letters [Outfit] does not have. */
val Montserrat = family(R.font.montserrat)

private fun typography(family: FontFamily) = Typography().run {
    fun TextStyle.titled(size: Int, weight: FontWeight, spacing: Double = 0.0) =
        copy(fontFamily = family, fontWeight = weight, fontSize = size.sp, letterSpacing = spacing.sp)
    copy(
        headlineLarge = headlineLarge.titled(34, FontWeight.Bold, -0.5),
        headlineMedium = headlineMedium.titled(28, FontWeight.Bold, -0.4),
        headlineSmall = headlineSmall.titled(24, FontWeight.SemiBold, -0.2),
        titleLarge = titleLarge.titled(21, FontWeight.SemiBold, -0.1),
        titleMedium = titleMedium.titled(17, FontWeight.SemiBold),
        labelLarge = labelLarge.titled(15, FontWeight.Medium),
        labelMedium = labelMedium.titled(13, FontWeight.Medium, 0.1),
        bodyLarge = bodyLarge.copy(letterSpacing = 0.1.sp),
        bodyMedium = bodyMedium.copy(letterSpacing = 0.1.sp),
        bodySmall = bodySmall.copy(fontSize = 13.sp, lineHeight = 18.sp, letterSpacing = 0.1.sp),
    )
}

private val latin = typography(Outfit)
private val cyrillic = typography(Montserrat)

private val shapes = Shapes(
    small = RoundedCornerShape(10.dp),
    medium = RoundedCornerShape(16.dp),
    large = RoundedCornerShape(24.dp),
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
