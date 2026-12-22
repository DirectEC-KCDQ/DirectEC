// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.
package io.github.spetnaz971.directec

import io.github.spetnaz971.directec.data.SteamStore
import io.github.spetnaz971.directec.data.comparable
import java.io.IOException
import java.net.URLDecoder
import kotlinx.coroutines.runBlocking
import org.junit.Assert.assertArrayEquals
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNotEquals
import org.junit.Assert.assertNull
import org.junit.Assert.assertThrows
import org.junit.Assert.assertTrue
import org.junit.Test

/** Answers have the shape of real ones, seen in December 2026. */
class SteamStoreTest {
    private val asked = mutableListOf<String>()
    private var assets = """"asset_url_format":"steam/apps/329050/${'$'}{FILENAME}?t=17","library_capsule":"library_600x900.jpg",
        "header":"header.jpg""""
    private val store = SteamStore { url ->
        asked += URLDecoder.decode(url, "UTF-8")
        when {
            "storesearch" in url -> """{"total":3,"items":[
                {"type":"sub","name":"Devil May Cry 4 Special Edition","id":1},
                {"type":"app","name":"Devil May Cry® 4 Special Edition","id":329050,"tiny_image":"https://x/y.jpg"},
                {"type":"app","name":"Devil May Cry 5","id":601150}]}"""
            "GetItems" in url -> """{"response":{"store_items":[{"appid":329050,"success":1,"assets":{$assets}}]}}"""
            else -> "picture"
        }.toByteArray()
    }

    @Test
    fun `only the game of that name is accepted`() = runBlocking {
        assertEquals(329050, store.find("Devil May Cry 4 : special edition")?.id)
        assertTrue(asked.single(), "term=Devil May Cry 4 : special edition&" in asked.single())
        assertNull(store.find("Devil May Cry"))
        assertEquals(listOf(329050, 601150), store.search("Devil May Cry").map { it.id })
        asked.clear()
        assertNull(store.find("™"))
        assertEquals(emptyList<String>(), asked)
    }

    @Test
    fun `the best picture is taken`() = runBlocking {
        val pictures = "https://shared.akamai.steamstatic.com/store_item_assets/steam/apps/329050"
        assertArrayEquals("picture".toByteArray(), store.cover(329050))
        assertEquals("$pictures/library_600x900.jpg?t=17", asked.last())
        assertTrue("\"appid\":329050" in asked.first())
        assets = """"asset_url_format":"steam/apps/329050/${'$'}{FILENAME}","header":"header.jpg""""
        store.cover(329050)
        assertEquals("$pictures/header.jpg", asked.last())
        assets = ""
        assertNull(store.cover(329050))
    }

    @Test
    fun `an answer cannot lead elsewhere`() = runBlocking {
        for (format in listOf("https://evil.example/${'$'}{FILENAME}", "steam/apps/../../x/${'$'}{FILENAME}", "")) {
            assets = """"asset_url_format":"$format","header":"header.jpg""""
            assertNull(format, store.cover(1))
        }
        assertTrue(asked.none { "header.jpg" in it })
    }

    @Test
    fun `nonsense is a failure of the network`() {
        val broken = SteamStore { "<html>".toByteArray() }
        assertThrows(IOException::class.java) { runBlocking { broken.find("game") } }
    }

    @Test
    fun `names are compared without what editors decorate them with`() {
        assertEquals(comparable("Pokémon™ & Friends"), comparable("pokemon and friends"))
        assertNotEquals(comparable("Portal"), comparable("Portal 2"))
    }
}
