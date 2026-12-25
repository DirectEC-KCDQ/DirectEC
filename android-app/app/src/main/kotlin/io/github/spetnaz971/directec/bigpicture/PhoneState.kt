// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.
package io.github.spetnaz971.directec.bigpicture

import android.content.BroadcastReceiver
import android.content.Context
import android.content.Intent
import android.content.IntentFilter
import android.content.pm.PackageManager
import android.net.ConnectivityManager
import android.net.Network
import android.net.NetworkCapabilities
import android.net.wifi.WifiManager
import android.os.BatteryManager
import androidx.core.content.ContextCompat
import io.github.spetnaz971.directec.core.BatteryNews
import io.github.spetnaz971.directec.core.NetworkNews
import io.github.spetnaz971.directec.core.tr
import kotlinx.coroutines.channels.awaitClose
import kotlinx.coroutines.flow.Flow
import kotlinx.coroutines.flow.callbackFlow
import kotlinx.coroutines.flow.distinctUntilChanged

private const val BARS = 4
private const val MS = 1000L

fun batteryOf(news: Intent, remaining: Long): BatteryNews {
    val level = news.getIntExtra(BatteryManager.EXTRA_LEVEL, -1)
    val scale = news.getIntExtra(BatteryManager.EXTRA_SCALE, -1)
    if (!news.getBooleanExtra(BatteryManager.EXTRA_PRESENT, true) || level < 0 || scale <= 0) return BatteryNews(isPlugged = true)
    val status = news.getIntExtra(BatteryManager.EXTRA_STATUS, BatteryManager.BATTERY_STATUS_UNKNOWN)
    val isCharging = status == BatteryManager.BATTERY_STATUS_CHARGING
    return BatteryNews(
        level = level * 100 / scale,
        isPlugged = news.getIntExtra(BatteryManager.EXTRA_PLUGGED, 0) != 0,
        isCharging = isCharging,
        isFull = status == BatteryManager.BATTERY_STATUS_FULL,
        seconds = (remaining / MS).takeIf { isCharging && it > 0 },
    )
}

fun batteryNews(context: Context): Flow<BatteryNews> = callbackFlow {
    val manager = context.getSystemService(BatteryManager::class.java)
    val receiver = object : BroadcastReceiver() {
        override fun onReceive(context: Context, intent: Intent) {
            trySend(batteryOf(intent, manager.computeChargeTimeRemaining()))
        }
    }
    ContextCompat.registerReceiver(context, receiver, IntentFilter(Intent.ACTION_BATTERY_CHANGED), ContextCompat.RECEIVER_NOT_EXPORTED)
    awaitClose { context.unregisterReceiver(receiver) }
}.distinctUntilChanged()

fun networkOf(network: NetworkCapabilities, hasWifi: Boolean, bars: (strength: Int) -> Int): NetworkNews {
    val has = network::hasTransport
    val (link, name) = when {
        has(NetworkCapabilities.TRANSPORT_ETHERNET) -> "cable" to tr("Câble")
        has(NetworkCapabilities.TRANSPORT_WIFI) -> "wifi" to "Wi-Fi"
        else -> "mobile" to tr("Réseau mobile")
    }
    val strength = network.signalStrength
    return NetworkNews(
        link = link,
        isOnline = network.hasCapability(NetworkCapabilities.NET_CAPABILITY_VALIDATED),
        strength = if (link == "cable" || strength == NetworkCapabilities.SIGNAL_STRENGTH_UNSPECIFIED) BARS else bars(strength),
        name = name,
        hasWifi = hasWifi,
    )
}

fun networkNews(context: Context): Flow<NetworkNews> = callbackFlow {
    val manager = context.getSystemService(ConnectivityManager::class.java)
    val wifi = context.getSystemService(WifiManager::class.java)
    val hasWifi = context.packageManager.hasSystemFeature(PackageManager.FEATURE_WIFI)
    val bars = { strength: Int -> wifi?.let { it.calculateSignalLevel(strength) * BARS / it.maxSignalLevel.coerceAtLeast(1) } ?: BARS }
    trySend(NetworkNews(hasWifi = hasWifi))
    val callback = object : ConnectivityManager.NetworkCallback() {
        override fun onCapabilitiesChanged(network: Network, capabilities: NetworkCapabilities) {
            trySend(networkOf(capabilities, hasWifi, bars))
        }

        override fun onLost(network: Network) {
            trySend(NetworkNews(hasWifi = hasWifi))
        }
    }
    manager.registerDefaultNetworkCallback(callback)
    awaitClose { manager.unregisterNetworkCallback(callback) }
}.distinctUntilChanged()
