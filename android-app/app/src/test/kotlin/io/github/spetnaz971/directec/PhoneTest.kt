// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.
package io.github.spetnaz971.directec

import android.content.ComponentName
import android.content.Context
import android.content.pm.ActivityInfo
import android.content.pm.ApplicationInfo
import android.net.ConnectivityManager
import android.net.LinkProperties
import androidx.test.core.app.ApplicationProvider
import io.github.spetnaz971.directec.data.KeyboardLayout
import io.github.spetnaz971.directec.data.coolingFor
import io.github.spetnaz971.directec.data.frameLimits
import io.github.spetnaz971.directec.data.heldRate
import io.github.spetnaz971.directec.data.refreshFor
import io.github.spetnaz971.directec.data.wholeRates
import io.github.spetnaz971.directec.session.Phone
import io.github.spetnaz971.directec.session.SessionActivity
import io.github.spetnaz971.directec.session.phoneForWindows
import java.net.InetAddress
import java.util.Locale
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.Shadows.shadowOf
import org.robolectric.annotation.Config

class RefreshTest {
    private val rates = listOf(60.000004f, 90f, 120.00001f, 144.00002f)

    @Test
    fun `the screen follows the limit of the game`() {
        val expected = mapOf(0 to 144, 30 to 120, 40 to 120, 60 to 120, 90 to 90, 120 to 120, 144 to 144)
        assertEquals(expected, expected.mapValues { (limit) -> refreshFor(rates, limit, savesPower = false)?.toInt() })
    }

    @Test
    fun `the coolest suitable rate is chosen to save power`() {
        val expected = mapOf(0 to 60, 30 to 60, 40 to 120, 60 to 60, 90 to 90, 120 to 120, 144 to 144)
        assertEquals(expected, expected.mapValues { (limit) -> refreshFor(rates, limit, savesPower = true)?.toInt() })
    }

    @Test
    fun `any screen has a rate for any limit`() {
        assertEquals(60f, refreshFor(listOf(60f), 40, savesPower = false))
        assertEquals(59.94f, refreshFor(listOf(59.94f, 119.88f), 60, savesPower = true))
        // Slower rates are for videos and the lock screen.
        assertEquals(60f, refreshFor(listOf(1f, 30f, 60f), 30, savesPower = true))
        assertEquals(50f, refreshFor(listOf(48f, 50f), 0, savesPower = false))
    }

    @Test
    fun `a hot phone shows 30 images of the game, never less`() {
        assertEquals(30 to 60.000004f, coolingFor(rates, 144.00002f, factor = 1))
        // Generated images are added to those 30.
        assertEquals(60 to 60.000004f, coolingFor(rates, 144.00002f, factor = 2))
        assertEquals(90 to 90f, coolingFor(rates, 144.00002f, factor = 3))
        assertEquals(120 to 120.00001f, coolingFor(rates, 144.00002f, factor = 4))
        // 28 would be under it.
        assertEquals(36 to 144f, coolingFor(listOf(144f), 144f, factor = 1))
        assertEquals(60 to 60f, coolingFor(listOf(60f), 60f, factor = 3))
    }

    @Test
    fun `the player is told when the phone holds its screen back`() {
        assertEquals(60, heldRate(asked = 144f, real = 60f, limit = 0))
        assertEquals(60, heldRate(asked = 90f, real = 60.000004f, limit = 90))
        // Nobody would see the difference.
        assertNull(heldRate(asked = 120f, real = 60f, limit = 30))
        assertNull(heldRate(asked = 60f, real = 59.94f, limit = 0))
        assertNull(heldRate(asked = 60f, real = 144f, limit = 0))
    }

    @Test
    fun `only true limits are offered during a game`() {
        // The screen changes its rate along with the limit.
        assertEquals(listOf(0, 30, 40, 60, 90, 120, 144), frameLimits(rates, 0).map { it.first })
        assertEquals(listOf(0 to "Sans limite", 30 to "30", 60 to "60"), frameLimits(listOf(60f), 0))
        // At 144 Hz only, 60 would become 48 without a word.
        assertEquals(listOf(0, 36, 48, 72, 144), frameLimits(listOf(144f), 0).map { it.first })
        assertEquals(listOf(0, 30, 40, 60, 90, 120, 165), frameLimits(rates.dropLast(1) + 165f, 0).map { it.first })
        // What was chosen on another screen stays visible.
        assertEquals(listOf(0, 30, 40, 60), frameLimits(listOf(60f), 40).map { it.first })
    }

    @Test
    fun `a screen that keeps its rate only has its own shares`() {
        assertEquals(listOf(144, 72, 48, 36), wholeRates(144))
        assertEquals(listOf(60, 30), wholeRates(60))
    }
}

@RunWith(RobolectricTestRunner::class)
@Config(sdk = [36])
class PhoneTest {
    private val context = ApplicationProvider.getApplicationContext<Context>()
    private val network = context.getSystemService(ConnectivityManager::class.java)

    @Test
    fun `a game is always shown in landscape`() {
        val screen = context.packageManager.getActivityInfo(ComponentName(context, SessionActivity::class.java), 0)
        // Even if the player locked the rotation of the phone.
        assertEquals(ActivityInfo.SCREEN_ORIENTATION_SENSOR_LANDSCAPE, screen.screenOrientation)
        // Android 16 ignores it on large screens, except for games.
        assertEquals(ApplicationInfo.CATEGORY_GAME, context.applicationInfo.category)
    }
    private val language = Locale.getDefault()

    @After
    fun restore() = Locale.setDefault(language)

    @Test
    fun `windows gets the language and the servers of names of the phone`() {
        // Android adds the preferences of a region to the language.
        Locale.setDefault(Locale.forLanguageTag("fr-FR-u-mu-celsius"))
        val properties = LinkProperties()
        properties.setDnsServers(listOf("192.168.1.1", "2001:db8:1:2:3:4:5:6").map(InetAddress::getByName))
        shadowOf(network).setLinkProperties(network.activeNetwork, properties)
        assertEquals(
            Phone("fr", "fr-FR", listOf("192.168.1.1", "2001:db8:1:2:3:4:5:6")),
            phoneForWindows(context, KeyboardLayout.French),
        )
    }

    @Test
    fun `a phone without network has no server`() {
        shadowOf(network).setLinkProperties(network.activeNetwork, null)
        assertEquals(emptyList<String>(), phoneForWindows(context, KeyboardLayout.French).dns)
    }
}
