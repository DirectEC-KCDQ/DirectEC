// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.
package io.github.spetnaz971.directec

import android.app.Notification
import android.content.Context
import androidx.test.core.app.ApplicationProvider
import androidx.test.ext.junit.runners.AndroidJUnit4
import io.github.spetnaz971.directec.session.Preparation
import io.github.spetnaz971.directec.session.PreparationService
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith

@RunWith(AndroidJUnit4::class)
class PreparationTest {
    private val context = ApplicationProvider.getApplicationContext<Context>()

    private fun shown(progress: Preparation?) =
        PreparationService.notificationOf(context, "Black Myth: Wukong", progress)

    @Test
    fun `the player sees which game is prepared and can stop it`() {
        val shown = shown(null)
        assertEquals("Black Myth: Wukong se prépare", shown.extras.getString(Notification.EXTRA_TITLE))
        assertEquals(listOf("Arrêter"), shown.actions.map { it.title.toString() })
        assertTrue(shown.flags and Notification.FLAG_ONGOING_EVENT != 0)
    }

    @Test
    fun `it tells how far it is when that is known`() {
        fun bar(progress: Preparation?) = shown(progress).extras.let {
            Triple(it.getInt(Notification.EXTRA_PROGRESS), it.getInt(Notification.EXTRA_PROGRESS_MAX), it.getBoolean(Notification.EXTRA_PROGRESS_INDETERMINATE))
        }
        assertEquals(Triple(0, 0, true), bar(Preparation(isCode = true, done = 0, total = 0)))
        assertEquals(Triple(620, 1000, false), bar(Preparation(isCode = false, done = 620, total = 1000)))
    }
}
