// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.
package io.github.spetnaz971.directec

import android.app.Application
import android.media.AudioManager
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.ui.Modifier
import androidx.compose.ui.input.key.Key
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.test.ExperimentalTestApi
import androidx.compose.ui.test.getUnclippedBoundsInRoot
import androidx.compose.ui.test.junit4.v2.createComposeRule
import androidx.compose.ui.test.onNodeWithTag
import androidx.compose.ui.test.performKeyInput
import androidx.compose.ui.test.performTouchInput
import androidx.compose.ui.test.pressKey
import androidx.compose.ui.unit.height
import androidx.compose.ui.unit.width
import androidx.test.core.app.ApplicationProvider
import io.github.spetnaz971.directec.ui.Opening
import io.github.spetnaz971.directec.ui.mayBeHeard
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.Shadows.shadowOf
import org.robolectric.annotation.Config

@OptIn(ExperimentalTestApi::class)
@RunWith(RobolectricTestRunner::class)
@Config(sdk = [36], qualifiers = "w896dp-h405dp-land-xxhdpi")
class OpeningTest {
    @get:Rule
    val compose = createComposeRule()

    private var ends = 0
    private var isPortrait: Boolean? = null
    private lateinit var start: () -> Unit
    private lateinit var finish: () -> Unit

    /** With a video the test plays itself, the decoders of Android being unknown to Robolectric. */
    private fun open() {
        compose.mainClock.autoAdvance = false
        compose.setContent {
            Opening({ ends++ }) { portrait, modifier, onStart, onEnd ->
                isPortrait = portrait
                start = { compose.runOnIdle(onStart) }
                finish = { compose.runOnIdle(onEnd) }
                Box(modifier.testTag("video"))
            }
        }
        compose.mainClock.advanceTimeByFrame()
    }

    private fun pass(milliseconds: Long) {
        // What was just said is heard before the time passes.
        compose.waitForIdle()
        compose.mainClock.advanceTimeBy(milliseconds)
    }

    @Test
    fun `the application comes after the animation`() {
        open()
        start()
        pass(2_250)
        assertEquals(0, ends)
        finish()
        pass(100)
        assertEquals("it leaves softly", 0, ends)
        pass(400)
        assertEquals(1, ends)
    }

    @Test
    fun `a touch skips it`() {
        open()
        start()
        compose.onNodeWithTag("opening").performTouchInput { down(center) }
        pass(500)
        assertEquals(1, ends)
    }

    @Test
    fun `a button skips it`() {
        open()
        start()
        compose.onNodeWithTag("opening").performKeyInput { pressKey(Key.ButtonA) }
        pass(500)
        assertEquals(1, ends)
    }

    @Test
    fun `a video that does not start is not waited for`() {
        open()
        pass(1_300)
        assertEquals(0, ends)
        pass(700)
        assertEquals(1, ends)
    }

    @Test
    fun `a video that does not end is left`() {
        open()
        pass(1_000)
        start()
        pass(3_000)
        assertEquals(0, ends)
        pass(1_000)
        assertEquals(1, ends)
    }

    @Test
    fun `the video fills a wide screen without being stretched`() {
        open()
        assertEquals(false, isPortrait)
        fills()
    }

    @Test
    @Config(qualifiers = "w405dp-h896dp-port-xxhdpi")
    fun `the video fills a tall screen without being stretched`() {
        open()
        assertEquals(true, isPortrait)
        fills()
    }

    @Test
    @Config(qualifiers = "w1000dp-h800dp-land-xhdpi")
    fun `the video fills a tablet without being stretched`() {
        open()
        fills()
    }

    private fun fills() {
        val screen = compose.onNodeWithTag("opening").getUnclippedBoundsInRoot()
        val video = compose.onNodeWithTag("video").getUnclippedBoundsInRoot()
        assertTrue("$video in $screen", video.width.value >= screen.width.value - 1 && video.height.value >= screen.height.value - 1)
        val (long, short) = listOf(video.width.value, video.height.value).sortedDescending()
        assertEquals(2400f / 1080f, long / short, 0.01f)
    }

    @Test
    fun `it is silent when the phone is, and over music`() {
        val application = ApplicationProvider.getApplicationContext<Application>()
        val audio = application.getSystemService(AudioManager::class.java)
        assertTrue(mayBeHeard(application))
        shadowOf(audio).setIsMusicActive(true)
        assertFalse(mayBeHeard(application))
        shadowOf(audio).setIsMusicActive(false)
        audio.ringerMode = AudioManager.RINGER_MODE_VIBRATE
        assertFalse(mayBeHeard(application))
    }
}
