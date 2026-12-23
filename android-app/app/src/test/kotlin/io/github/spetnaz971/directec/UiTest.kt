// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.
package io.github.spetnaz971.directec

import androidx.compose.material3.ColorScheme
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.luminance
import io.github.spetnaz971.directec.core.ShaderScore
import io.github.spetnaz971.directec.core.ShaderSummary
import io.github.spetnaz971.directec.core.tr
import io.github.spetnaz971.directec.session.SessionState
import io.github.spetnaz971.directec.session.messageOf
import io.github.spetnaz971.directec.ui.DayColors
import io.github.spetnaz971.directec.ui.DayLight
import io.github.spetnaz971.directec.ui.Light
import io.github.spetnaz971.directec.ui.NightColors
import io.github.spetnaz971.directec.ui.NightLight
import io.github.spetnaz971.directec.ui.describe
import io.github.spetnaz971.directec.ui.initials
import io.github.spetnaz971.directec.ui.readableDate
import io.github.spetnaz971.directec.ui.readableDuration
import io.github.spetnaz971.directec.ui.readableSize
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

class UiTest {
    /** Text must stay readable for everyone: 4.5 is the AA level of WCAG. */
    @Test
    fun `texts stand out in both modes`() {
        for ((colors, light) in listOf(NightColors to NightLight, DayColors to DayLight)) {
            for ((name, text, background) in pairs(colors) + pairs(colors, light)) {
                val ratio = contrast(text, background)
                assertTrue("$name: $ratio", ratio >= 4.5f)
            }
        }
    }

    private fun pairs(colors: ColorScheme): List<Triple<String, Color, Color>> = with(colors) {
        listOf(
            Triple("primary button", onPrimary, primary),
            Triple("text", onBackground, background),
            Triple("panel", onSurface, surfaceContainer),
            Triple("chip", onSurface, surfaceContainerHigh),
            Triple("help", onSurfaceVariant, surfaceContainer),
            Triple("help on background", onSurfaceVariant, background),
            Triple("badge", onSecondaryContainer, secondaryContainer),
            Triple("warning", onErrorContainer, errorContainer),
            Triple("error", error, surfaceContainer),
        )
    }

    private fun pairs(colors: ColorScheme, light: Light): List<Triple<String, Color, Color>> = listOf(
        Triple("top of the main button", colors.onPrimary, light.mainTop),
        Triple("bottom of the main button", colors.onPrimary, light.mainBottom),
        Triple("help at the top of a panel", colors.onSurfaceVariant, light.panelTop),
        Triple("help at the bottom of a panel", colors.onSurfaceVariant, light.panelBottom),
    )

    private fun contrast(a: Color, b: Color): Float {
        val (dark, light) = listOf(a.luminance(), b.luminance()).sorted()
        return (light + 0.05f) / (dark + 0.05f)
    }

    @Test
    fun `quantities are written in French`() {
        assertEquals("0 o", readableSize(0))
        assertEquals("1,5 Mo", readableSize(1_536_000))
        assertEquals("131 Mo", readableSize(130_517_357))
        assertEquals("moins d'une minute", readableDuration(59))
        assertEquals("45 min", readableDuration(2_700))
        assertEquals("1 h 05", readableDuration(3_900))
        assertEquals("24 décembre 2026", readableDate("2026-12-24"))
        assertEquals("bientôt", readableDate("bientôt"))
        assertEquals("DMC", initials("Devil May Cry 4"))
        assertEquals("1 composant", tr(1, "{0} composant|{0} composants"))
        assertEquals("5 composants", tr(5, "{0} composant|{0} composants"))
        assertEquals("1\u202f240 shaders", tr(1_240, "{0} shader|{0} shaders"))
    }

    @Test
    fun `the state of the shaders is one sentence`() {
        assertTrue(describe(ShaderSummary()).startsWith("Aucun shader."))
        assertNull(ShaderScore().percent)
        assertEquals(99, ShaderScore(used = 1000, ready = 999).percent)
        assertEquals(
            "10 prêts sur 25 shaders. Le reste sera préparé au prochain lancement.",
            describe(ShaderSummary(recorded = 20, shared = 5, compiled = 10)),
        )
        // Those the driver refused are not to be waited for.
        assertTrue("Aucune compilation" in describe(ShaderSummary(recorded = 20, compiled = 19, refused = 1)))
    }

    @Test
    fun `the player knows why the game is not shown`() {
        assertNull(messageOf(SessionState.Active("running")))
        assertEquals("Fermeture du jeu…", messageOf(SessionState.Active("running", isClosing = true)))
        assertTrue(messageOf(SessionState.Active("shaders"))!!.startsWith("Préparation des shaders"))
        // The saves being sent matter more than the game being closed.
        assertTrue(messageOf(SessionState.Active("closing", isClosing = true))!!.startsWith("Synchronisation des sauvegardes"))
    }
}
