// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.
package io.github.spetnaz971.directec.session

import android.content.Context
import android.content.Intent
import android.content.IntentFilter
import android.net.ConnectivityManager
import android.os.BatteryManager
import android.os.PowerManager
import io.github.spetnaz971.directec.core.Texts
import io.github.spetnaz971.directec.core.tr
import io.github.spetnaz971.directec.data.KeyboardLayout
import java.time.LocalTime
import java.time.format.DateTimeFormatter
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

private val clock get() = DateTimeFormatter.ofPattern("HH:mm", Texts.locale)

/** Time and battery, which the game hides: "21:45  ·  Batterie 78 %". */
fun phoneState(context: Context): String {
    val battery = context.registerReceiver(null, IntentFilter(Intent.ACTION_BATTERY_CHANGED))
    val level = battery?.getIntExtra(BatteryManager.EXTRA_LEVEL, -1) ?: -1
    val scale = battery?.getIntExtra(BatteryManager.EXTRA_SCALE, -1) ?: -1
    val time = clock.format(LocalTime.now())
    return if (level < 0 || scale <= 0) time else tr("{0}  ·  Batterie {1} %", time, level * 100 / scale)
}

/** Whether Android already slows the phone down, or is about to. */
fun isHot(context: Context): Boolean =
    context.getSystemService(PowerManager::class.java).currentThermalStatus >= PowerManager.THERMAL_STATUS_MODERATE
