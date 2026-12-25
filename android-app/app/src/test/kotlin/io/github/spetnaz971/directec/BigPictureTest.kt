// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.
package io.github.spetnaz971.directec

import android.content.Intent
import android.net.NetworkCapabilities
import android.os.BatteryManager
import io.github.spetnaz971.directec.bigpicture.agentOf
import io.github.spetnaz971.directec.bigpicture.avatarOf
import io.github.spetnaz971.directec.bigpicture.batteryOf
import io.github.spetnaz971.directec.bigpicture.networkOf
import io.github.spetnaz971.directec.bigpicture.newsOf
import io.github.spetnaz971.directec.bigpicture.pageGames
import io.github.spetnaz971.directec.core.BatteryNews
import io.github.spetnaz971.directec.core.GameStep
import io.github.spetnaz971.directec.core.PhoneNews
import io.github.spetnaz971.directec.core.SteamApp
import io.github.spetnaz971.directec.core.SteamEntry
import io.github.spetnaz971.directec.core.SteamGame
import io.github.spetnaz971.directec.data.Advance
import io.github.spetnaz971.directec.data.Download
import io.github.spetnaz971.directec.data.DownloadState
import io.github.spetnaz971.directec.data.Order
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.shadows.ShadowNetworkCapabilities
import org.robolectric.Shadows.shadowOf

@RunWith(RobolectricTestRunner::class)
class BigPictureTest {
    private fun battery(status: Int, plugged: Int, isPresent: Boolean = true) = Intent()
        .putExtra(BatteryManager.EXTRA_LEVEL, 32).putExtra(BatteryManager.EXTRA_SCALE, 50)
        .putExtra(BatteryManager.EXTRA_STATUS, status).putExtra(BatteryManager.EXTRA_PLUGGED, plugged)
        .putExtra(BatteryManager.EXTRA_PRESENT, isPresent)

    @Test
    fun `the battery is told as Android sees it`() {
        assertEquals(BatteryNews(64), batteryOf(battery(BatteryManager.BATTERY_STATUS_DISCHARGING, 0), 90_000))
        val charging = battery(BatteryManager.BATTERY_STATUS_CHARGING, BatteryManager.BATTERY_PLUGGED_USB)
        assertEquals(BatteryNews(64, isPlugged = true, isCharging = true, seconds = 90), batteryOf(charging, 90_000))
        assertNull(batteryOf(charging, -1).seconds)
        assertTrue(batteryOf(battery(BatteryManager.BATTERY_STATUS_FULL, BatteryManager.BATTERY_PLUGGED_AC), -1).isFull)
        assertNull(batteryOf(battery(BatteryManager.BATTERY_STATUS_UNKNOWN, 0, isPresent = false), -1).level)
    }

    @Test
    fun `each network has its name`() {
        val network = { transport: Int, isOnline: Boolean ->
            val capabilities = ShadowNetworkCapabilities.newInstance()
            shadowOf(capabilities).addTransportType(transport)
            if (isOnline) shadowOf(capabilities).addCapability(NetworkCapabilities.NET_CAPABILITY_VALIDATED)
            networkOf(capabilities, hasWifi = true) { 2 }
        }
        val wifi = network(NetworkCapabilities.TRANSPORT_WIFI, true)
        assertEquals("wifi" to true, wifi.link to wifi.isOnline)
        assertEquals("cable" to 4, network(NetworkCapabilities.TRANSPORT_ETHERNET, true).let { it.link to it.strength })
        val mobile = network(NetworkCapabilities.TRANSPORT_CELLULAR, false)
        assertEquals("mobile", mobile.link)
        assertFalse(mobile.isOnline)
    }

    private val owned = listOf(SteamGame(70, "Otter"), SteamGame(220, "Kestrel"), SteamGame(400, "Heron"))
    private fun entry(id: Int, name: String) = SteamEntry(SteamApp(id, name, "/games/$name", isInstalled = true, bytes = 5))

    @Test
    fun `each game is where the phone left it`() {
        val half = Download(Order.SteamFiles(owned[1]), DownloadState.Running(3), Advance(written = 50, toWrite = 100))
        val games = pageGames(owned, listOf(entry(70, "Otter"), entry(9, "Lent")), listOf(half), running = null)
        assertEquals(listOf(70 to "ready", 220 to "downloading", 400 to "absent", 9 to "ready"), games.map { it.id to it.state })
        assertEquals(50, games[1].progress)
        val playing = pageGames(owned, listOf(entry(70, "Otter")), emptyList(), running = 70)
        assertEquals("running", playing.first().state)
        val stopped = half.copy(state = DownloadState.Failed("full"))
        assertEquals("paused", pageGames(owned, emptyList(), listOf(stopped), null)[1].state)
    }

    @Test
    fun `whole libraries are only told once`() {
        val before = pageGames(owned, emptyList(), emptyList(), null)
        assertEquals(PhoneNews(games = before), newsOf(null, before, 0, 0))
        assertNull(newsOf(before, before, 0, 0))
        val moved = before.map { if (it.id == 220) it.copy(state = "downloading", progress = 3) else it }
        assertEquals(PhoneNews(steps = listOf(GameStep(220, "downloading", 3)), speed = 9), newsOf(before, moved, 9, 0))
        assertEquals(PhoneNews(steps = listOf(GameStep(220, "downloading", 3)), speed = 8), newsOf(moved, moved, 8, 9))
        assertNull(newsOf(moved, moved, 9, 9))
        assertEquals(before.drop(1), newsOf(before, before.drop(1), 0, 0)?.games)
    }

    @Test
    fun `the sites of Valve recognize a controller`() {
        val usual = "Mozilla/5.0 (Linux; Android 16; NX809J Build/X; wv) AppleWebKit/537.36 (KHTML, like Gecko) Version/4.0 Chrome/159.0.0.0 Mobile Safari/537.36"
        val agent = agentOf(usual, "Valve Steam Gamepad", 12)
        assertTrue(agent, agent.matches(Regex("""Mozilla/5\.0 \(Linux; Android [\d.]+; Valve Steam Gamepad/12; \) .*Chrome/159\.0\.0\.0 Safari/537\.36""")))
        assertFalse(agent.contains("NX809J") || agent.contains("Version/4.0"))
    }

    @Test
    fun `only the picture of a player is asked of Valve`() {
        val hash = "fef49e7fa7e1997310d705b2a6158ff8dc1cdfeb"
        for (name in listOf("$hash.jpg", "${hash}_medium.jpg", "${hash}_full.jpg")) assertEquals(name, avatarOf("/clientassets/avatars/$name"))
        for (path in listOf("/clientassets/avatars/../$hash.jpg", "/clientassets/avatars/$hash.js", "/clientassets/avatars/otter.jpg", "/library.js", null)) assertNull(avatarOf(path))
    }
}
