// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.
package io.github.spetnaz971.directec.session

import android.content.Context
import android.net.ConnectivityManager
import io.github.spetnaz971.directec.data.KeyboardLayout
import java.util.Locale
import kotlinx.serialization.Serializable

/** What Windows needs to know about the phone. */
@Serializable
data class Phone(val keyboard: String, val language: String, val dns: List<String>)

/** Android never tells a program the servers of names: some games ask Windows for them. */
fun phoneForWindows(context: Context, keyboard: KeyboardLayout): Phone {
    val network = context.getSystemService(ConnectivityManager::class.java)
    val servers = network.getLinkProperties(network.activeNetwork)?.dnsServers.orEmpty()
    return Phone(
        keyboard = keyboard.code,
        language = Locale.getDefault().stripExtensions().toLanguageTag(),
        dns = servers.mapNotNull { it.hostAddress },
    )
}
