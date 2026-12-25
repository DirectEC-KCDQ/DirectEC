// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.
package io.github.spetnaz971.directec

import android.app.Notification
import android.content.Context
import android.content.Intent
import android.os.Looper
import androidx.test.core.app.ApplicationProvider
import androidx.test.ext.junit.runners.AndroidJUnit4
import io.github.spetnaz971.directec.session.Preparation
import io.github.spetnaz971.directec.session.PreparationService
import io.github.spetnaz971.directec.session.Preparer
import java.util.concurrent.CopyOnWriteArrayList
import java.util.concurrent.Semaphore
import java.util.concurrent.atomic.AtomicBoolean
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.Robolectric
import org.robolectric.Shadows.shadowOf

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

    private class Slow : Preparer {
        val prepared = CopyOnWriteArrayList<String>()
        private val stops = Semaphore(0)
        private val isBusy = AtomicBoolean(false)

        override fun prepare(request: String, phone: String) {
            isBusy.set(true)
            prepared += request
            stops.acquire()
            isBusy.set(false)
        }

        override fun progress() = """{"is_code":true,"done":0,"total":0}"""

        override fun stop() {
            if (!isBusy.get()) return
            stops.release()
            while (isBusy.get()) Thread.sleep(1)
        }
    }

    private fun waitUntil(isDone: () -> Boolean) {
        val end = System.nanoTime() + 20_000_000_000
        while (!isDone()) {
            check(System.nanoTime() < end) { "it takes too long" }
            Thread.sleep(5)
            shadowOf(Looper.getMainLooper()).idle()
        }
    }

    @Test
    fun `the notification goes away when the player stops it, not when another game follows`() {
        val former = PreparationService.preparer
        val slow = Slow()
        PreparationService.preparer = slow
        try {
            fun order(name: String) = PreparationService.orderFor(context, name, name, "{}")
            val service = Robolectric.buildService(PreparationService::class.java, order("one")).create().startCommand(0, 1)
            val shadow = shadowOf(service.get())
            waitUntil { slow.prepared.size == 1 }
            service.get().onStartCommand(order("two"), 0, 2)
            waitUntil { slow.prepared.size == 2 }
            shadowOf(Looper.getMainLooper()).idle()
            assertFalse(shadow.isStoppedBySelf)

            service.get().onStartCommand(Intent(context, PreparationService::class.java), 0, 3)
            waitUntil { shadow.isStoppedBySelf }
            assertEquals(3, shadow.stopSelfId)
            assertEquals(listOf("one", "two"), slow.prepared.toList())
            service.destroy()

            val late = Robolectric.buildService(PreparationService::class.java, Intent()).create().startCommand(0, 1)
            assertTrue(shadowOf(late.get()).isStoppedBySelf)
            late.destroy()
        } finally {
            PreparationService.preparer = former
        }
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
