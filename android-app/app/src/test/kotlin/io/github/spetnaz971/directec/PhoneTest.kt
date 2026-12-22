// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.
package io.github.spetnaz971.directec

import android.content.Context
import android.net.ConnectivityManager
import android.net.LinkProperties
import androidx.test.core.app.ApplicationProvider
import io.github.spetnaz971.directec.data.KeyboardLayout
import io.github.spetnaz971.directec.session.Phone
import io.github.spetnaz971.directec.session.describePhone
import java.net.InetAddress
import java.util.Locale
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.Shadows.shadowOf
import org.robolectric.annotation.Config

@RunWith(RobolectricTestRunner::class)
@Config(sdk = [36])
class PhoneTest {
    private val context = ApplicationProvider.getApplicationContext<Context>()
    private val network = context.getSystemService(ConnectivityManager::class.java)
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
            describePhone(context, KeyboardLayout.French),
        )
    }

    @Test
    fun `a phone without network has no server`() {
        shadowOf(network).setLinkProperties(network.activeNetwork, null)
        assertEquals(emptyList<String>(), describePhone(context, KeyboardLayout.French).dns)
    }
}
