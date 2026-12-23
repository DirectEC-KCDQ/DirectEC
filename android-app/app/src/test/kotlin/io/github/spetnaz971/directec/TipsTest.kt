// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.
package io.github.spetnaz971.directec

import androidx.compose.ui.unit.IntOffset
import androidx.compose.ui.unit.IntRect
import androidx.compose.ui.unit.IntSize
import androidx.compose.ui.unit.LayoutDirection
import io.github.spetnaz971.directec.ui.Beside
import io.github.spetnaz971.directec.ui.Lesson
import io.github.spetnaz971.directec.ui.Tip
import io.github.spetnaz971.directec.ui.nextTip
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

class TipsTest {
    @Test
    fun `lessons are short`() {
        assertEquals(3, Tip.entries.count { it.lesson == Lesson.Launch })
        assertEquals(5, Tip.entries.count { it.lesson == Lesson.Discover })
    }

    @Test
    fun `a tip waits for what it is about, and is told once`() {
        val present = setOf(Tip.AddGame, Tip.Navigate)
        assertEquals(Tip.Navigate, nextTip(present, emptySet()))
        assertEquals(Tip.AddGame, nextTip(present, setOf("Navigate")))
        assertNull(nextTip(present, setOf("Navigate", "AddGame")))
        assertNull(nextTip(emptySet(), emptySet()))
    }

    private val window = IntSize(1000, 500)
    private val bubble = IntSize(300, 200)

    private fun position(place: IntRect): IntOffset =
        Beside(place, 10).calculatePosition(IntRect.Zero, window, LayoutDirection.Ltr, bubble)

    @Test
    fun `the bubble is whole and hides nothing`() {
        val places = mapOf(
            "top right" to IntRect(850, 10, 990, 60),
            "bottom" to IntRect(0, 440, 1000, 500),
            "left side" to IntRect(0, 0, 80, 500),
            "right side" to IntRect(900, 0, 1000, 500),
        )
        for ((name, place) in places) {
            val corner = position(place)
            val shown = IntRect(corner, bubble)
            assertTrue("$name: $shown", shown.left >= 0 && shown.top >= 0 && shown.right <= 1000 && shown.bottom <= 500)
            assertTrue("$name: $shown", !shown.overlaps(place))
        }
        // Nowhere to go: over a corner, still whole.
        assertEquals(IntOffset(690, 290), position(IntRect(0, 0, 1000, 500)))
    }
}
