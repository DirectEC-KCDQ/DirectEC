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
import io.github.spetnaz971.directec.ui.Under
import io.github.spetnaz971.directec.ui.nextTip
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

class TipsTest {
    @Test
    fun `lessons are short`() {
        assertEquals(3, Tip.entries.count { it.lesson == Lesson.Launch })
        assertEquals(6, Tip.entries.count { it.lesson == Lesson.Discover })
    }

    @Test
    fun `a tip waits for what it is about, and is told once`() {
        val present = setOf(Tip.AddGame, Tip.Navigate)
        assertEquals(Tip.Navigate, nextTip(present, emptySet()))
        assertEquals(Tip.AddGame, nextTip(present, setOf("Navigate")))
        assertNull(nextTip(present, setOf("Navigate", "AddGame")))
        assertNull(nextTip(emptySet(), emptySet()))
    }

    @Test
    fun `the way to the community is told after everything else`() {
        val others = Tip.entries.map { it.name }.toSet() - "Discord"
        assertEquals(Tip.Discord, Tip.entries.last())
        for (one in others) assertNull(one, nextTip(setOf(Tip.Discord), others - one))
        assertEquals(Tip.Discord, nextTip(setOf(Tip.Discord, Tip.Navigate), others))
        assertNull(nextTip(setOf(Tip.Discord), others + "Discord"))
        assertNull(nextTip(setOf(Tip.Navigate), others))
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
        val card = { place: IntRect? -> Under(place, 10).calculatePosition(IntRect.Zero, window, LayoutDirection.Ltr, bubble) }
        assertEquals(IntOffset(100, 70), card(IntRect(100, 10, 250, 60)))
        assertEquals(IntOffset(700, 300), card(IntRect(900, 400, 1000, 450)))
        assertEquals(IntOffset(350, 150), card(null))
        assertEquals(IntOffset(690, 290), position(IntRect(0, 0, 1000, 500)))
    }
}
