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
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import io.github.spetnaz971.directec.data.Theme

/** Orange on black. */
val NightColors: ColorScheme = darkColorScheme(
    primary = Color(0xFFFF7A1A),
    onPrimary = Color(0xFF1C0B00),
    primaryContainer = Color(0xFF4A2000),
    onPrimaryContainer = Color(0xFFFFD9BF),
    secondary = Color(0xFFFFB37A),
    onSecondary = Color(0xFF2B1400),
    secondaryContainer = Color(0xFF3A2414),
    onSecondaryContainer = Color(0xFFFFDCC4),
    background = Color(0xFF0A0A0B),
    onBackground = Color(0xFFF6F3F0),
    surface = Color(0xFF0A0A0B),
    onSurface = Color(0xFFF6F3F0),
    surfaceVariant = Color(0xFF26262A),
    onSurfaceVariant = Color(0xFFB9B2AB),
    surfaceContainerLow = Color(0xFF141416),
    surfaceContainer = Color(0xFF1A1A1D),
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
    background = Color(0xFFFFFFFF),
    onBackground = Color(0xFF1D1712),
    surface = Color(0xFFFFFFFF),
    onSurface = Color(0xFF1D1712),
    surfaceVariant = Color(0xFFFFE9DA),
    onSurfaceVariant = Color(0xFF5F5148),
    surfaceContainerLow = Color(0xFFFFF8F3),
    surfaceContainer = Color(0xFFFFF3EA),
    surfaceContainerHigh = Color(0xFFFFE9DA),
    surfaceContainerHighest = Color(0xFFF7DDCB),
    outline = Color(0xFF8C7A6E),
    outlineVariant = Color(0xFFE6D5C8),
    error = Color(0xFFB3261E),
    onError = Color(0xFFFFFFFF),
    errorContainer = Color(0xFFF9DEDC),
    onErrorContainer = Color(0xFF410E0B),
)

private val typography = Typography().run {
    fun TextStyle.strong(size: Int) = copy(fontWeight = FontWeight.Bold, fontSize = size.sp, letterSpacing = 0.sp)
    copy(
        headlineLarge = headlineLarge.strong(32),
        headlineMedium = headlineMedium.strong(26),
        titleLarge = titleLarge.strong(20),
        titleMedium = titleMedium.strong(16),
    )
}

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
    MaterialTheme(if (isNight) NightColors else DayColors, shapes, typography, content)
}
