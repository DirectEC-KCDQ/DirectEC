// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.
package io.github.spetnaz971.directec

import android.app.Application
import android.view.Surface
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.unit.IntSize
import androidx.test.core.app.ApplicationProvider
import io.github.spetnaz971.directec.data.Preferences
import io.github.spetnaz971.directec.data.Wallpaper
import io.github.spetnaz971.directec.ui.Screen
import io.github.spetnaz971.directec.ui.Tab
import io.github.spetnaz971.directec.ui.WallpaperMotion
import io.github.spetnaz971.directec.ui.isMenuInFront
import io.github.spetnaz971.directec.ui.programOf
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config
import org.robolectric.annotation.GraphicsMode

@RunWith(RobolectricTestRunner::class)
@GraphicsMode(GraphicsMode.Mode.NATIVE)
@Config(sdk = [36])
class WallpapersTest {
    private val application = ApplicationProvider.getApplicationContext<Application>()

    private fun WallpaperMotion.run(seconds: Float) = repeat((seconds * 30).toInt()) { advance(1 / 30f) }

    @Test
    fun `android accepts the program of every wallpaper`() {
        for (wallpaper in Wallpaper.entries - Wallpaper.Plain) {
            val program = programOf(application.assets, wallpaper)
            program.setFloatUniform("R", 1344f, 608f)
            program.setFloatUniform("M", 0f, 0f)
            program.setFloatUniform("P", 0f, 0f, 0f)
            program.setFloatUniform("T", 12f)
            program.setFloatUniform("D", 0f)
        }
    }

    @Test
    fun `the choice of the player is kept`() {
        assertEquals(Wallpaper.Panes, Preferences(application).options.value.wallpaper)
        Preferences(application).change { it.copy(wallpaper = Wallpaper.Veil, movesWallpaper = false) }
        val options = Preferences(application).options.value
        assertEquals(Wallpaper.Veil, options.wallpaper)
        assertFalse(options.movesWallpaper)
    }

    @Test
    fun `only the list of the games shows the wallpaper sharp`() {
        assertFalse(isMenuInFront(Screen.Main(Tab.Games)))
        for (screen in Tab.entries.minus(Tab.Games).map { Screen.Main(it) } + Screen.Personalize + Screen.GamePage("dmc")) {
            assertTrue(screen.toString(), isMenuInFront(screen))
        }
    }

    @Test
    fun `the finger is found where the program draws`() {
        val motion = WallpaperMotion()
        motion.press(Offset(2688f, 0f), IntSize(2688, 1216))
        assertEquals(2688f / 1216 / 2, motion.finger.x, 0.001f)
        assertEquals(0.5f, motion.finger.y, 0.001f)
        motion.press(Offset(608f, 1344f), IntSize(1216, 2688))
        assertEquals(Offset(0.60f, 0.30f), motion.finger)
    }

    @Test
    fun `the light follows the finger, then fades`() {
        val motion = WallpaperMotion()
        motion.press(Offset(100f, 100f), IntSize(2688, 1216))
        motion.run(1f)
        assertTrue(motion.force > 0.99f)
        motion.lift()
        motion.run(3f)
        assertTrue(motion.force < 0.01f)
        assertEquals(16f, motion.clock, 0.01f)
    }

    @Test
    fun `the usual posture of the player is the centre`() {
        val motion = WallpaperMotion()
        motion.lean(0f, 6f, Surface.ROTATION_0)
        motion.run(1f)
        assertEquals(Offset.Zero, motion.tilt)
        motion.lean(-3.5f, 6f, Surface.ROTATION_0)
        motion.run(1f)
        assertTrue(motion.tilt.x > 0.9f)
        assertEquals(0f, motion.tilt.y, 0.001f)
        repeat(600) {
            motion.lean(-3.5f, 6f, Surface.ROTATION_0)
            motion.advance(1 / 30f)
        }
        assertEquals(0f, motion.tilt.x, 0.02f)
    }

    @Test
    fun `the right side of a phone held sideways is its right side`() {
        for ((rotation, x, y) in listOf(Triple(Surface.ROTATION_90, 6f, 3f), Triple(Surface.ROTATION_270, -6f, -3f))) {
            val motion = WallpaperMotion()
            motion.lean(x, 0f, rotation)
            motion.lean(x, y, rotation)
            motion.run(2f)
            assertTrue("$rotation", motion.tilt.x > 0.5f)
            assertEquals(0f, motion.tilt.y, 0.001f)
        }
    }
}
